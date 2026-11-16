use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use anyhow::{anyhow, Context, Result};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ExtendedColorType, GenericImageView, ImageEncoder};

use crate::http::Http;
use crate::model::{ImageSource, SavedImage};
use crate::util::{cache_key, json_u32};

pub fn ensure(http: &mut Http, id: &str, source: &ImageSource, images_root: &Path) -> Result<Vec<SavedImage>> {
    let dir = images_root.join(id);
    if let Some(existing) = load_existing(&dir, id) {
        return Ok(existing);
    }
    let (bytes, museum_long) = download(http, source)?;
    materialize(&bytes, museum_long, &dir, id)
}

fn download(http: &mut Http, source: &ImageSource) -> Result<(Vec<u8>, u32)> {
    match source {
        ImageSource::Met { primary, small } => {
            if !primary.is_empty() {
                match http.get_bytes("img-met", 120, primary, 28_000_000) {
                    Ok(bytes) => return Ok((bytes, 0)),
                    Err(err) => eprintln!("met primary image failed ({err}); trying smaller file"),
                }
            }
            if small.is_empty() {
                return Err(anyhow!("met image url missing"));
            }
            let bytes = http.get_bytes("img-met", 120, small, 12_000_000)?;
            Ok((bytes, 0))
        }
        ImageSource::Aic {
            iiif_base,
            image_id,
            master_w,
            master_h,
        } => {
            let mw = *master_w;
            let mh = *master_h;
            let mut museum_long = mw.max(mh);
            if museum_long < 1000 {
                museum_long = aic_info_long(http, iiif_base, image_id).unwrap_or(museum_long);
            }
            // Cloudflare challenges non-standard IIIF sizes. The artwork pages publish 1686 and 843.
            let mut last_err = None;
            for url in aic_jpeg_urls(iiif_base, image_id) {
                match http.get_bytes("img-aic", 400, &url, 25_000_000) {
                    Ok(bytes) => return Ok((bytes, museum_long)),
                    Err(err) => last_err = Some(err),
                }
            }
            Err(last_err.unwrap_or_else(|| anyhow!("aic image url missing")))
        }
        ImageSource::Direct { url, width, height } => {
            let bytes = http.get_bytes("img-cma", 120, url, 30_000_000)?;
            Ok((bytes, (*width).max(*height)))
        }
    }
}

fn aic_jpeg_urls(base: &str, image_id: &str) -> Vec<String> {
    let base = base.trim_end_matches('/');
    ["1686,", "843,"]
        .into_iter()
        .map(|size| format!("{base}/{image_id}/full/{size}/0/default.jpg"))
        .collect()
}

fn aic_info_long(http: &mut Http, iiif_base: &str, image_id: &str) -> Option<u32> {
    let url = format!("{iiif_base}/{image_id}/info.json");
    let cache = format!("aic/iiif/{}.json", cache_key(image_id));
    let v = http.get_json("aic", 200, &cache, &url).ok()?;
    let w = json_u32(v.get("width")?).unwrap_or(0);
    let h = json_u32(v.get("height")?).unwrap_or(0);
    Some(w.max(h)).filter(|n| *n > 0)
}

fn materialize(bytes: &[u8], museum_long: u32, dir: &Path, id: &str) -> Result<Vec<SavedImage>> {
    let img = image::load_from_memory(bytes).context("decode image")?;
    let (w, h) = img.dimensions();
    let decoded_long = w.max(h);
    if decoded_long < 400 {
        return Err(anyhow!("image long edge {decoded_long} is below 400"));
    }
    let source_long = museum_long.max(decoded_long);
    fs::create_dir_all(dir)?;
    let mut saved = vec![
        write_fitted(&img, dir, id, "thumb", 400, 78)?,
        write_fitted(&img, dir, id, "medium", 1200, 84)?,
    ];
    if source_long >= 2000 {
        saved.push(write_fitted(&img, dir, id, "large", 2400, 88)?);
    }
    Ok(saved)
}

fn write_fitted(
    img: &DynamicImage,
    dir: &Path,
    id: &str,
    role: &str,
    max_edge: u32,
    quality: u8,
) -> Result<SavedImage> {
    let (w, h) = img.dimensions();
    let fitted = if w.max(h) <= max_edge {
        img.clone()
    } else {
        img.resize(max_edge, max_edge, image::imageops::FilterType::Triangle)
    };
    let (fw, fh) = fitted.dimensions();
    let rgb = fitted.to_rgb8();
    let path = dir.join(format!("{role}.jpg"));
    let mut file = File::create(&path)?;
    let encoder = JpegEncoder::new_with_quality(&mut file, quality);
    encoder
        .write_image(rgb.as_raw(), fw, fh, ExtendedColorType::Rgb8)
        .with_context(|| format!("encode {role}"))?;
    file.flush()?;
    Ok(SavedImage {
        role: role.to_string(),
        rel_path: format!("images/{id}/{role}.jpg"),
        width: fw,
        height: fh,
    })
}

fn load_existing(dir: &Path, id: &str) -> Option<Vec<SavedImage>> {
    let thumb = read_role(dir, id, "thumb")?;
    let medium = read_role(dir, id, "medium")?;
    let mut out = vec![thumb, medium];
    if let Some(large) = read_role(dir, id, "large") {
        out.push(large);
    }
    Some(out)
}

fn read_role(dir: &Path, id: &str, role: &str) -> Option<SavedImage> {
    let path = dir.join(format!("{role}.jpg"));
    let (w, h) = image::image_dimensions(&path).ok()?;
    if w == 0 || h == 0 {
        return None;
    }
    Some(SavedImage {
        role: role.to_string(),
        rel_path: format!("images/{id}/{role}.jpg"),
        width: w,
        height: h,
    })
}
