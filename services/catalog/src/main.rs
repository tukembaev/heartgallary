mod artists;
mod content;
mod curate;
mod http;
mod images;
mod model;
mod museums;
mod sqlgen;
mod util;
mod wikidata;

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use serde_json::json;

use crate::artists::genre_order;
use crate::content::{build_trails, daily_challenges};
use crate::curate::{
    assign_rarity, compose_aliases, description_ru, museum_ru, select, tag_slugs, take_backup,
};
use crate::http::Http;
use crate::model::{Artist, Artwork, Candidate, SavedImage, SourceReport};
use crate::sqlgen::{artist_id, render};
use crate::util::{dir_size, human_bytes, medium_ru, uuid_str, CATALOG_VERSION};
use crate::wikidata::{fame_for, resolve_artist_qids, WikiState};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "fetch".to_string());
    let root = workspace_root();
    let result = match cmd.as_str() {
        "fetch" => fetch(&root),
        "load" => load(&root),
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        other => {
            eprintln!("unknown command: {other}");
            print_help();
            Err(anyhow::anyhow!("unknown command"))
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(1)
        }
    }
}

fn print_help() {
    eprintln!(
        "Heart Gallery catalog\n\nUsage:\n  heartgallery-catalog fetch\n  heartgallery-catalog load\n\nfetch calls museum APIs and writes services/catalog/seed/catalog.sql plus data/images.\nload applies that SQL when DATABASE_URL is set."
    );
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

fn fetch(root: &Path) -> Result<()> {
    let data = root.join("data");
    let raw = data.join("raw");
    let images_root = data.join("images");
    let seed_path = root.join("services/catalog/seed/catalog.sql");
    fs::create_dir_all(&raw)?;
    fs::create_dir_all(&images_root)?;
    fs::create_dir_all(seed_path.parent().context("seed parent")?)?;

    let mut http = Http::new(raw)?;
    let mut artists: Vec<Artist> = artists::all().iter().map(Artist::from).collect();
    let mut wiki = WikiState::default();
    eprintln!("resolving artist Wikidata ids");
    resolve_artist_qids(&mut http, &mut artists, &mut wiki);
    let mut seen_qids = HashSet::new();
    for artist in &mut artists {
        if let Some(qid) = artist.qid.clone() {
            if !seen_qids.insert(qid.clone()) {
                eprintln!("duplicate wikidata {qid} on {}; stored without qid", artist.name_en);
                artist.qid = None;
            }
        }
    }

    let mut aic_report = SourceReport::new("aic");
    let mut cma_report = SourceReport::new("cleveland");
    let mut met_report = SourceReport::new("met");

    eprintln!("fetching Art Institute of Chicago");
    let aic = museums::fetch_aic(&mut http, &artists, &mut aic_report);
    eprintln!("fetching Cleveland Museum of Art");
    let cleveland = museums::fetch_cleveland(&mut http, &artists, &mut cma_report);
    let mut candidates = Vec::new();
    candidates.extend(aic);
    candidates.extend(cleveland);
    candidates = dedupe(candidates);
    eprintln!("fetching The Met");
    let met = museums::fetch_met(&mut http, &artists, &candidates, &mut met_report);
    candidates.extend(met);
    candidates = dedupe(candidates);
    eprintln!("metadata candidates: {}", candidates.len());
    for genre in genre_order() {
        let n = candidates
            .iter()
            .filter(|c| artists[c.artist_index].genre == *genre)
            .count();
        eprintln!("  candidates {genre}: {n}");
    }

    let mut selection = select(&candidates, &artists);
    eprintln!("selected for download: {}", selection.chosen.len());
    let mut prepared: Vec<(Candidate, Vec<SavedImage>)> = Vec::new();
    let mut seen = HashSet::new();
    for candidate in selection.chosen.drain(..) {
        if !push_downloaded(
            &mut http,
            &images_root,
            candidate,
            &artists,
            &mut selection.backups,
            &mut prepared,
            &mut seen,
        ) {
            eprintln!("no replacement image for a dropped work");
        }
    }

    eprintln!("downloaded works: {}", prepared.len());
    let mut artworks = Vec::new();
    for (i, (candidate, images)) in prepared.into_iter().enumerate() {
        if i % 10 == 0 {
            eprintln!("wikidata fame {}/…", i + 1);
        }
        let artist = &artists[candidate.artist_index];
        let fame = fame_for(&mut http, &candidate, artist, &mut wiki);
        let title_ru = fame
            .title_ru
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| candidate.title_en.clone());
        let id = uuid_str(&format!("{}:{}", candidate.museum, candidate.object_id));
        let description = description_ru(&artist.name_ru, &candidate, museum_ru(&candidate.museum));
        let aliases = compose_aliases(artist, &candidate, &title_ru, &fame.aliases);
        let tags = tag_slugs(&candidate, artist);
        artworks.push(Artwork {
            artist_id: artist_id(artist),
            id,
            title_ru,
            medium_ru: medium_ru(&candidate.medium_en),
            description_ru: description,
            fame_score: fame.score,
            rarity: "common".into(),
            tag_slugs: tags,
            aliases,
            images,
            candidate,
        });
    }
    assign_rarity(&mut artworks, &artists);
    artworks.sort_by(|a, b| a.id.cmp(&b.id));

    let dailies = daily_challenges(&artworks, &artists);
    let trails = build_trails(&artworks, &artists);
    let sql = render(&artists, &artworks, &dailies, &trails);
    fs::write(&seed_path, sql)?;

    let mut notes = verify(root, &artworks, &artists)?;
    if trails.len() < 2 {
        notes.push(
            "a trail was omitted because fewer than three catalog works were available for its pool"
                .into(),
        );
    }
    let manifest = manifest_json(
        &artworks,
        &artists,
        &aic_report,
        &cma_report,
        &met_report,
        &wiki,
        &dailies,
        &trails,
        &notes,
        &seed_path,
        &images_root,
    );
    fs::write(data.join("manifest.json"), serde_json::to_vec_pretty(&manifest)?)?;
    print_summary(
        &artworks,
        &artists,
        &aic_report,
        &cma_report,
        &met_report,
        &wiki,
        &notes,
        &seed_path,
        &images_root,
        dailies.len(),
        trails.len(),
    );
    if artworks.is_empty() {
        anyhow::bail!("no artworks with downloaded images");
    }
    Ok(())
}

fn push_downloaded(
    http: &mut Http,
    images_root: &Path,
    candidate: Candidate,
    artists: &[Artist],
    backups: &mut Vec<Candidate>,
    prepared: &mut Vec<(Candidate, Vec<SavedImage>)>,
    seen: &mut HashSet<String>,
) -> bool {
    let mut current = Some(candidate);
    let mut prefer_from_original = true;
    while let Some(candidate) = current.take() {
        let id = uuid_str(&format!("{}:{}", candidate.museum, candidate.object_id));
        if !seen.insert(id.clone()) {
            current = take_backup(
                backups,
                artists[candidate.artist_index].genre,
                artists,
                Some(candidate.artist_index),
            );
            continue;
        }
        match images::ensure(http, &id, &candidate.image, images_root) {
            Ok(saved) => {
                eprintln!(
                    "image {} {} — {}",
                    candidate.museum, candidate.object_id, candidate.title_en
                );
                prepared.push((candidate, saved));
                return true;
            }
            Err(err) => {
                eprintln!(
                    "drop {} {} ({}): {err}",
                    candidate.museum, candidate.object_id, candidate.title_en
                );
                let prefer = if prefer_from_original {
                    Some(candidate.artist_index)
                } else {
                    None
                };
                prefer_from_original = false;
                current = take_backup(
                    backups,
                    artists[candidate.artist_index].genre,
                    artists,
                    prefer,
                );
            }
        }
    }
    false
}

fn dedupe(candidates: Vec<Candidate>) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for candidate in candidates {
        let key = format!("{}:{}", candidate.museum, candidate.object_id);
        if seen.insert(key) {
            out.push(candidate);
        }
    }
    out
}

fn verify(root: &Path, artworks: &[Artwork], artists: &[Artist]) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    let mut present = HashSet::new();
    for work in artworks {
        if work.candidate.license.trim().is_empty() {
            anyhow::bail!("{} missing license", work.id);
        }
        if !work.candidate.source_url.starts_with("http") {
            anyhow::bail!("{} missing source url", work.id);
        }
        if work.rarity.is_empty() {
            anyhow::bail!("{} missing rarity", work.id);
        }
        let genre = artists[work.candidate.artist_index].genre;
        if genre.is_empty() {
            anyhow::bail!("{} missing genre", work.id);
        }
        present.insert(genre);
        let thumb = work
            .images
            .iter()
            .find(|img| img.role == "thumb")
            .context("artwork without a thumb record")?;
        let path = root.join("data").join(&thumb.rel_path);
        if !path.is_file() {
            anyhow::bail!("missing thumb file {}", path.display());
        }
    }
    if artworks.len() < 100 {
        notes.push(format!(
            "shortfall: {} artworks after license filters and image downloads; the three museum APIs did not yield 100 usable public-domain paintings for this artist list",
            artworks.len()
        ));
    }
    if present.len() < 8 {
        notes.push(format!("genres represented: {}", present.len()));
    }
    for genre in genre_order() {
        let n = artworks
            .iter()
            .filter(|w| artists[w.candidate.artist_index].genre == *genre)
            .count();
        if n < 10 {
            notes.push(format!(
                "{genre}: {n} works with a downloaded image and an explicit PD/CC0 license"
            ));
        }
    }
    Ok(notes)
}

fn manifest_json(
    artworks: &[Artwork],
    artists: &[Artist],
    aic: &SourceReport,
    cleveland: &SourceReport,
    met: &SourceReport,
    wiki: &WikiState,
    dailies: &[(String, String)],
    trails: &[content::TrailOut],
    notes: &[String],
    seed_path: &Path,
    images_root: &Path,
) -> serde_json::Value {
    let rows: Vec<_> = artworks
        .iter()
        .map(|work| {
            let artist = &artists[work.candidate.artist_index];
            json!({
                "id": work.id,
                "title_en": work.candidate.title_en,
                "title_ru": work.title_ru,
                "artist_en": artist.name_en,
                "artist_ru": artist.name_ru,
                "genre": artist.genre,
                "year_start": work.candidate.year_start,
                "year_end": work.candidate.year_end,
                "license": work.candidate.license,
                "source_url": work.candidate.source_url,
                "museum": work.candidate.museum,
                "object_id": work.candidate.object_id,
                "fame_score": work.fame_score,
                "rarity": work.rarity,
                "images": work.images.iter().map(|img| json!({
                    "role": img.role,
                    "path": img.rel_path,
                    "width": img.width,
                    "height": img.height,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "catalog_version": CATALOG_VERSION,
        "sql": seed_path,
        "artworks": artworks.len(),
        "by_genre": counts_by_genre(artworks, artists),
        "by_rarity": counts_by_rarity(artworks),
        "large_images": artworks.iter().filter(|w| w.images.iter().any(|i| i.role == "large")).count(),
        "image_bytes": dir_size(images_root),
        "daily_challenges": dailies.len(),
        "trails": trails.iter().map(|t| t.slug.clone()).collect::<Vec<_>>(),
        "wikidata_errors": wiki.errors,
        "wikidata_disabled": wiki.disabled,
        "museums": [
            report_json(aic),
            report_json(cleveland),
            report_json(met),
        ],
        "notes": notes,
        "rows": rows,
    })
}

fn report_json(report: &SourceReport) -> serde_json::Value {
    json!({
        "slug": report.slug,
        "ok": report.ok,
        "err": report.err,
        "candidates": report.candidates,
        "fatal": report.fatal_message(),
        "notes": report.notes,
    })
}

fn counts_by_genre(artworks: &[Artwork], artists: &[Artist]) -> serde_json::Value {
    let mut map = BTreeMap::new();
    for genre in genre_order() {
        map.insert((*genre).to_string(), 0);
    }
    for work in artworks {
        let genre = artists[work.candidate.artist_index].genre;
        *map.entry(genre.to_string()).or_insert(0) += 1;
    }
    json!(map)
}

fn counts_by_rarity(artworks: &[Artwork]) -> serde_json::Value {
    let mut map = BTreeMap::new();
    for name in ["common", "rare", "epic", "legendary"] {
        map.insert(name.to_string(), 0);
    }
    for work in artworks {
        *map.entry(work.rarity.clone()).or_insert(0) += 1;
    }
    json!(map)
}

fn print_summary(
    artworks: &[Artwork],
    artists: &[Artist],
    aic: &SourceReport,
    cleveland: &SourceReport,
    met: &SourceReport,
    wiki: &WikiState,
    notes: &[String],
    seed_path: &Path,
    images_root: &Path,
    dailies: usize,
    trails: usize,
) {
    println!("--- catalog summary ---");
    println!("artworks: {}", artworks.len());
    println!("genres:");
    let by_genre = counts_by_genre(artworks, artists);
    if let Some(obj) = by_genre.as_object() {
        for (k, v) in obj {
            println!("  {k}: {v}");
        }
    }
    println!("rarities:");
    let by_rarity = counts_by_rarity(artworks);
    if let Some(obj) = by_rarity.as_object() {
        for (k, v) in obj {
            println!("  {k}: {v}");
        }
    }
    let large = artworks
        .iter()
        .filter(|w| w.images.iter().any(|i| i.role == "large"))
        .count();
    println!("large_images: {large}");
    println!("image_dir: {} ({})", images_root.display(), human_bytes(dir_size(images_root)));
    println!("sql: {}", seed_path.display());
    println!("daily_challenges: {dailies}");
    println!("trails: {trails}");
    for report in [aic, cleveland, met] {
        let fatal = report.fatal_message().unwrap_or_else(|| "none".into());
        println!(
            "museum {}: ok {} err {} candidates {} fatal {}",
            report.slug, report.ok, report.err, report.candidates, fatal
        );
    }
    println!("wikidata_errors: {}", wiki.errors);
    println!("note: Met /public/collection/v1/search was retired on 2026-10-01; used v1.1 search.");
    for note in notes {
        println!("note: {note}");
    }
    println!("--- end summary ---");
}

fn load(root: &Path) -> Result<()> {
    let url = env::var("DATABASE_URL").context("DATABASE_URL is not set")?;
    let path = root.join("services/catalog/seed/catalog.sql");
    let sql = fs::read_to_string(&path)
        .with_context(|| format!("read {}", path.display()))?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .build()
        .context("tokio runtime")?;
    rt.block_on(async {
        let (client, connection) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
            .await
            .context("connect postgres")?;
        tokio::spawn(async move {
            if let Err(err) = connection.await {
                eprintln!("postgres connection closed: {err}");
            }
        });
        client.batch_execute(&sql).await.context("apply seed")?;
        Ok::<(), anyhow::Error>(())
    })?;
    println!("applied {}", path.display());
    Ok(())
}
