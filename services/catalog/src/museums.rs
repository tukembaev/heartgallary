use serde_json::Value;

use crate::artists::genre_target;
use crate::http::Http;
use crate::model::{Artist, Candidate, ImageSource, SourceReport};
use crate::util::{
    artwork_years, bad_medium, bad_title, clean_ws, find_years, fold, json_i32, json_id,
    json_u32, pd_phrase, percent_encode, qid_from_url, uncertain_attribution, cache_key,
};

const AIC_SEARCH: &str = "https://api.artic.edu/api/v1/artworks/search";
const CMA_SEARCH: &str = "https://openaccess-api.clevelandart.org/api/artworks/";

pub fn fetch_aic(http: &mut Http, artists: &[Artist], report: &mut SourceReport) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (idx, artist) in artists.iter().enumerate() {
        let found = fetch_artist_queries(artist, |q_i, query| {
            let cache = format!(
                "aic/search/{}-{q_i}.json",
                cache_key(&format!("{}|{query}", artist.name_en))
            );
            let body = aic_body(query);
            match http.post_json("aic", 250, &cache, AIC_SEARCH, &body) {
                Ok(v) => {
                    report.ok += 1;
                    let iiif = v
                        .pointer("/config/iiif_url")
                        .and_then(|s| s.as_str())
                        .unwrap_or("https://www.artic.edu/iiif/2")
                        .to_string();
                    let mut kept = Vec::new();
                    if let Some(rows) = v.get("data").and_then(|d| d.as_array()) {
                        for item in rows {
                            if kept.len() >= 8 {
                                break;
                            }
                            if let Some(c) = parse_aic(item, idx, artist, &iiif) {
                                kept.push(c);
                            }
                        }
                    }
                    Ok(kept)
                }
                Err(err) => {
                    report.err += 1;
                    note(report, format!("aic {}: {err}", artist.name_en));
                    Err(())
                }
            }
        });
        if !found.is_empty() {
            eprintln!("aic {}: {}", artist.name_en, found.len());
        }
        out.extend(found);
    }
    report.candidates = out.len() as u32;
    out
}

pub fn fetch_cleveland(http: &mut Http, artists: &[Artist], report: &mut SourceReport) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (idx, artist) in artists.iter().enumerate() {
        let found = fetch_artist_queries(artist, |q_i, query| {
            let cache = format!(
                "cleveland/search/{}-{q_i}.json",
                cache_key(&format!("{}|{query}", artist.name_en))
            );
            let url = format!(
                "{CMA_SEARCH}?artists={}&type=Painting&has_image=1&cc0=1&limit=15",
                percent_encode(query)
            );
            match http.get_json("cleveland", 250, &cache, &url) {
                Ok(v) => {
                    report.ok += 1;
                    let mut kept = Vec::new();
                    if let Some(rows) = v.get("data").and_then(|d| d.as_array()) {
                        for item in rows {
                            if kept.len() >= 8 {
                                break;
                            }
                            if let Some(c) = parse_cleveland(item, idx, artist) {
                                kept.push(c);
                            }
                        }
                    }
                    Ok(kept)
                }
                Err(err) => {
                    report.err += 1;
                    note(report, format!("cleveland {}: {err}", artist.name_en));
                    Err(())
                }
            }
        });
        if !found.is_empty() {
            eprintln!("cleveland {}: {}", artist.name_en, found.len());
        }
        out.extend(found);
    }
    report.candidates = out.len() as u32;
    out
}

pub fn fetch_met(
    http: &mut Http,
    artists: &[Artist],
    already: &[Candidate],
    report: &mut SourceReport,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (idx, artist) in artists.iter().enumerate() {
        let have = count_genre(artist.genre, already, artists) + count_genre(artist.genre, &out, artists);
        let short = have < genre_target(artist.genre) + 6;
        if !short && !artist.priority_met {
            continue;
        }
        let max_keep = if short {
            (artist.min_works as usize).max(4)
        } else {
            2
        };
        let max_scan = if short { 18 } else { 8 };
        let mut found = Vec::new();
        for (q_i, query) in artist.queries.iter().enumerate() {
            if found.len() >= max_keep {
                break;
            }
            let cache = format!(
                "met/search/{}-{q_i}.json",
                cache_key(&format!("{}|{query}", artist.name_en))
            );
            let url = format!(
                "https://collectionapi.metmuseum.org/public/collection/v1.1/search?q={}&hasImages=true&isPublicDomain=true&medium=Paintings&limit=30",
                percent_encode(query)
            );
            let search = match http.get_json("met", 300, &cache, &url) {
                Ok(v) => {
                    report.ok += 1;
                    v
                }
                Err(err) => {
                    report.err += 1;
                    note(report, format!("met search {}: {err}", artist.name_en));
                    continue;
                }
            };
            if search.get("objectIDs").is_none() && search.get("total").is_none() {
                report.err += 1;
                note(
                    report,
                    format!(
                        "met search {}: {}",
                        artist.name_en,
                        search
                            .get("message")
                            .and_then(|m| m.as_str())
                            .unwrap_or("unexpected payload")
                    ),
                );
                continue;
            }
            let ids: Vec<u64> = search
                .get("objectIDs")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|n| n.as_u64()).collect())
                .unwrap_or_default();
            let mut scanned = 0usize;
            for id in ids {
                if scanned >= max_scan || found.len() >= max_keep + 2 {
                    break;
                }
                scanned += 1;
                let cache = format!("met/object/{id}.json");
                let url = format!("https://collectionapi.metmuseum.org/public/collection/v1/objects/{id}");
                match http.get_json("met", 280, &cache, &url) {
                    Ok(obj) => {
                        report.ok += 1;
                        if let Some(c) = parse_met(&obj, idx, artist) {
                            found.push(c);
                        }
                    }
                    Err(err) => {
                        report.err += 1;
                        note(report, format!("met object {id}: {err}"));
                    }
                }
            }
            if !found.is_empty() {
                break;
            }
        }
        found.sort_by(|a, b| {
            b.highlight
                .cmp(&a.highlight)
                .then(a.object_id.cmp(&b.object_id))
        });
        let keep = max_keep.max(artist.min_works as usize);
        found.truncate(keep);
        if !found.is_empty() {
            eprintln!("met {}: {}", artist.name_en, found.len());
        }
        out.extend(found);
    }
    report.candidates = out.len() as u32;
    out
}

fn fetch_artist_queries(
    artist: &Artist,
    mut run: impl FnMut(usize, &str) -> Result<Vec<Candidate>, ()>,
) -> Vec<Candidate> {
    for (i, query) in artist.queries.iter().enumerate() {
        if let Ok(found) = run(i, query) {
            if !found.is_empty() {
                return found;
            }
        }
    }
    Vec::new()
}

fn note(report: &mut SourceReport, msg: String) {
    eprintln!("{msg}");
    if report.notes.len() < 12 {
        report.notes.push(msg);
    }
}

fn count_genre(genre: &str, items: &[Candidate], artists: &[Artist]) -> usize {
    items
        .iter()
        .filter(|c| artists.get(c.artist_index).map(|a| a.genre) == Some(genre))
        .count()
}

fn aic_body(query: &str) -> Value {
    serde_json::json!({
        "query": {
            "bool": {
                "must": [
                    {"match": {"artist_title": {"query": query, "operator": "and"}}},
                    {"term": {"is_public_domain": true}},
                    {"term": {"artwork_type_title.keyword": "Painting"}}
                ]
            }
        },
        "fields": [
            "id", "title", "image_id", "artist_display", "artist_title",
            "date_display", "date_start", "date_end", "medium_display", "dimensions",
            "is_public_domain", "copyright_notice", "thumbnail", "artwork_type_title",
            "subject_titles"
        ],
        "limit": 15
    })
}

fn parse_aic(item: &Value, artist_index: usize, artist: &Artist, iiif: &str) -> Option<Candidate> {
    let kind = item.get("artwork_type_title").and_then(|v| v.as_str()).unwrap_or("");
    if !fold(kind).contains("painting") {
        return None;
    }
    let display = item.get("artist_display").and_then(|v| v.as_str()).unwrap_or("");
    let title_name = item.get("artist_title").and_then(|v| v.as_str()).unwrap_or("");
    let life = find_years(&format!("{display} {title_name}"));
    let birth = life.first().copied();
    let death = if life.len() >= 2 { life.last().copied() } else { None };
    if !accept_named(&format!("{display} {title_name}"), birth, death, artist) {
        return None;
    }
    let license = aic_license(item)?;
    let image_id = item.get("image_id").and_then(|v| v.as_str()).unwrap_or("").trim();
    if image_id.is_empty() {
        return None;
    }
    let medium = clean_ws(item.get("medium_display").and_then(|v| v.as_str()).unwrap_or(""));
    if bad_medium(&medium) {
        return None;
    }
    let title = clean_ws(item.get("title").and_then(|v| v.as_str()).unwrap_or(""));
    if title.chars().count() < 2 || bad_title(&title) {
        return None;
    }
    let object_id = json_id(item.get("id")?)?;
    let source_url = format!("https://www.artic.edu/artworks/{object_id}");
    let (year_start, year_end, circa) = artwork_years(
        item.get("date_display").and_then(|v| v.as_str()).unwrap_or(""),
        json_i32(item.get("date_start").unwrap_or(&Value::Null)),
        json_i32(item.get("date_end").unwrap_or(&Value::Null)),
        Some(artist.birth),
        Some(artist.death),
    );
    if !years_fit(year_start, year_end, artist) {
        return None;
    }
    let thumb = item.get("thumbnail").cloned().unwrap_or(Value::Null);
    let master_w = json_u32(thumb.get("width").unwrap_or(&Value::Null)).unwrap_or(0);
    let master_h = json_u32(thumb.get("height").unwrap_or(&Value::Null)).unwrap_or(0);
    let mut hints = string_list(item.get("subject_titles").unwrap_or(&Value::Null));
    hints.truncate(12);
    Some(Candidate {
        museum: "aic".into(),
        object_id,
        title_en: title,
        title_original: None,
        extra_titles: Vec::new(),
        artist_index,
        year_start,
        year_end,
        circa,
        medium_en: medium,
        dimensions: clip(item.get("dimensions").and_then(|v| v.as_str()).unwrap_or(""), 400),
        license,
        source_url,
        highlight: false,
        artwork_qid: None,
        subject_hints: hints,
        image: ImageSource::Aic {
            iiif_base: iiif.trim_end_matches('/').to_string(),
            image_id: image_id.to_string(),
            master_w,
            master_h,
        },
    })
}

fn aic_license(item: &Value) -> Option<String> {
    if !json_bool(item.get("is_public_domain").unwrap_or(&Value::Null)) {
        return None;
    }
    match item.get("copyright_notice").and_then(|v| v.as_str()).map(str::trim) {
        Some(s) if !s.is_empty() => {
            if pd_phrase(s) {
                Some(s.to_string())
            } else {
                None
            }
        }
        _ => Some("CC0".to_string()),
    }
}

fn parse_cleveland(item: &Value, artist_index: usize, artist: &Artist) -> Option<Candidate> {
    let kind = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if !fold(kind).contains("painting") {
        return None;
    }
    let _creator = matching_creator(item.get("creators")?, artist)?;
    let license = item
        .get("share_license_status")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && pd_phrase(s))?
        .to_string();
    let medium = clean_ws(
        item.get("technique")
            .and_then(|v| v.as_str())
            .or_else(|| item.get("medium").and_then(|v| v.as_str()))
            .unwrap_or(""),
    );
    if bad_medium(&medium) {
        return None;
    }
    let title = clean_ws(item.get("title").and_then(|v| v.as_str()).unwrap_or(""));
    if title.chars().count() < 2 || bad_title(&title) {
        return None;
    }
    let object_id = json_id(item.get("id")?)?;
    let source_url = item.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if !source_url.starts_with("http") {
        return None;
    }
    let (url, w, h) = best_jpeg(item.get("images")?)?;
    let date_display = item.get("creation_date").and_then(|v| v.as_str()).unwrap_or("");
    let (year_start, year_end, circa) = artwork_years(
        date_display,
        json_i32(item.get("creation_date_earliest").unwrap_or(&Value::Null)),
        json_i32(item.get("creation_date_latest").unwrap_or(&Value::Null)),
        Some(artist.birth),
        Some(artist.death),
    );
    if !years_fit(year_start, year_end, artist) {
        return None;
    }
    let mut extra = string_list(item.get("alternate_titles").unwrap_or(&Value::Null));
    if let Some(orig) = item.get("title_in_original_language").and_then(|v| v.as_str()) {
        let orig = clean_ws(orig);
        if !orig.is_empty() {
            extra.push(orig);
        }
    }
    extra.retain(|t| fold(t) != fold(&title) && t.chars().count() <= 180);
    let dims = item
        .get("measurements")
        .and_then(|v| v.as_str())
        .or_else(|| item.get("dimensions").and_then(|v| v.as_str()))
        .unwrap_or("");
    Some(Candidate {
        museum: "cleveland".into(),
        object_id,
        title_en: title,
        title_original: None,
        extra_titles: extra,
        artist_index,
        year_start,
        year_end,
        circa,
        medium_en: medium,
        dimensions: clip(dims, 400),
        license,
        source_url,
        highlight: json_bool(item.get("is_highlight").unwrap_or(&Value::Null)),
        artwork_qid: None,
        subject_hints: Vec::new(),
        image: ImageSource::Direct { url, width: w, height: h },
    })
}

fn matching_creator(creators: &Value, artist: &Artist) -> Option<String> {
    let arr = creators.as_array()?;
    for c in arr {
        let desc = c.get("description").and_then(|v| v.as_str()).unwrap_or("");
        let role = c.get("role").and_then(|v| v.as_str()).unwrap_or("");
        let qual = c.get("qualifier").and_then(|v| v.as_str()).unwrap_or("");
        if uncertain_attribution(&format!("{desc} {role} {qual}")) {
            continue;
        }
        let role_f = fold(role);
        if !role_f.is_empty() && !role_f.contains("artist") && !role_f.contains("painter") {
            continue;
        }
        let years = find_years(desc);
        let birth = years.first().copied();
        let death = if years.len() >= 2 { years.last().copied() } else { None };
        if accept_named(desc, birth, death, artist) {
            return Some(desc.to_string());
        }
    }
    None
}

fn best_jpeg(images: &Value) -> Option<(String, u32, u32)> {
    let mut best: Option<(String, u32, u32, i32)> = None;
    for key in ["print", "web", "full"] {
        let Some(block) = images.get(key) else {
            continue;
        };
        let url = block.get("url").and_then(|v| v.as_str()).unwrap_or("").trim();
        let lower = url.to_ascii_lowercase();
        if url.is_empty()
            || lower.ends_with(".tif")
            || lower.ends_with(".tiff")
            || !(lower.contains(".jpg") || lower.contains(".jpeg") || lower.contains(".png"))
        {
            continue;
        }
        let w = json_u32(block.get("width").unwrap_or(&Value::Null)).unwrap_or(0);
        let h = json_u32(block.get("height").unwrap_or(&Value::Null)).unwrap_or(0);
        let long = w.max(h);
        if long < 400 {
            continue;
        }
        let score = -((long as i32) - 3000).abs();
        let replace = best.as_ref().map(|b| score > b.3).unwrap_or(true);
        if replace {
            best = Some((url.to_string(), w, h, score));
        }
    }
    best.map(|(u, w, h, _)| (u, w, h))
}

fn parse_met(v: &Value, artist_index: usize, artist: &Artist) -> Option<Candidate> {
    if !json_bool(v.get("isPublicDomain").unwrap_or(&Value::Null)) {
        return None;
    }
    if !is_met_painting(v) {
        return None;
    }
    let name = met_artist_name(v);
    let prefix = v.get("artistPrefix").and_then(|x| x.as_str()).unwrap_or("");
    let suffix = v.get("artistSuffix").and_then(|x| x.as_str()).unwrap_or("");
    let role = v.get("artistRole").and_then(|x| x.as_str()).unwrap_or("");
    if uncertain_attribution(&format!("{prefix} {name} {suffix} {role}")) {
        return None;
    }
    let role_f = fold(role);
    if !role_f.is_empty() && !role_f.contains("artist") {
        return None;
    }
    let birth = sane_year(json_i32(v.get("artistBeginDate").unwrap_or(&Value::Null)));
    let death = sane_year(json_i32(v.get("artistEndDate").unwrap_or(&Value::Null)));
    if !accept_named(&name, birth, death, artist) {
        return None;
    }
    let medium = clean_ws(v.get("medium").and_then(|x| x.as_str()).unwrap_or(""));
    if bad_medium(&medium) {
        return None;
    }
    let title = clean_ws(v.get("title").and_then(|x| x.as_str()).unwrap_or(""));
    if title.chars().count() < 2 || bad_title(&title) {
        return None;
    }
    let primary = v.get("primaryImage").and_then(|x| x.as_str()).unwrap_or("").trim();
    let small = v.get("primaryImageSmall").and_then(|x| x.as_str()).unwrap_or("").trim();
    if primary.is_empty() && small.is_empty() {
        return None;
    }
    let object_id = json_id(v.get("objectID").or_else(|| v.get("objectId"))?)?;
    let source_url = v.get("objectURL").and_then(|x| x.as_str()).unwrap_or("").trim();
    let source_url = if source_url.starts_with("http") {
        source_url.to_string()
    } else {
        format!("https://www.metmuseum.org/art/collection/search/{object_id}")
    };
    let rights = v.get("rightsAndReproduction").and_then(|x| x.as_str()).unwrap_or("").trim();
    if !rights.is_empty() && !pd_phrase(rights) {
        return None;
    }
    let license = if !rights.is_empty() && pd_phrase(rights) {
        rights.to_string()
    } else {
        "CC0".to_string()
    };
    let date_display = v.get("objectDate").and_then(|x| x.as_str()).unwrap_or("");
    let (year_start, year_end, circa) = artwork_years(
        date_display,
        sane_year(json_i32(v.get("objectBeginDate").unwrap_or(&Value::Null))),
        sane_year(json_i32(v.get("objectEndDate").unwrap_or(&Value::Null))),
        Some(artist.birth),
        Some(artist.death),
    );
    if !years_fit(year_start, year_end, artist) {
        return None;
    }
    let mut hints = Vec::new();
    if let Some(tags) = v.get("tags").and_then(|t| t.as_array()) {
        for tag in tags {
            if let Some(term) = tag.get("term").and_then(|t| t.as_str()) {
                hints.push(term.to_string());
            }
        }
    }
    hints.truncate(12);
    let qid = v
        .get("objectWikidata_URL")
        .and_then(|x| x.as_str())
        .and_then(qid_from_url);
    Some(Candidate {
        museum: "met".into(),
        object_id,
        title_en: title,
        title_original: None,
        extra_titles: Vec::new(),
        artist_index,
        year_start,
        year_end,
        circa,
        medium_en: medium,
        dimensions: clip(v.get("dimensions").and_then(|x| x.as_str()).unwrap_or(""), 400),
        license,
        source_url,
        highlight: json_bool(v.get("isHighlight").unwrap_or(&Value::Null)),
        artwork_qid: qid,
        subject_hints: hints,
        image: ImageSource::Met {
            primary: primary.to_string(),
            small: small.to_string(),
        },
    })
}

fn is_met_painting(v: &Value) -> bool {
    let class = fold(v.get("classification").and_then(|x| x.as_str()).unwrap_or(""));
    let name = fold(v.get("objectName").and_then(|x| x.as_str()).unwrap_or(""));
    if class.contains("print")
        || class.contains("drawing")
        || class.contains("photograph")
        || class.contains("sculpture")
        || class.contains("textile")
        || class.contains("ceramic")
    {
        return false;
    }
    class.contains("painting") || name.contains("painting")
}

fn met_artist_name(v: &Value) -> String {
    let n = v.get("artistDisplayName").and_then(|x| x.as_str()).unwrap_or("").trim();
    if !n.is_empty() {
        return n.to_string();
    }
    if let Some(arr) = v.get("constituents").and_then(|c| c.as_array()) {
        for c in arr {
            let role = c.get("role").and_then(|r| r.as_str()).unwrap_or("");
            if fold(role).contains("artist") {
                if let Some(name) = c.get("name").and_then(|n| n.as_str()) {
                    return name.to_string();
                }
            }
        }
    }
    String::new()
}

pub fn accept_named(name: &str, birth: Option<i32>, death: Option<i32>, artist: &Artist) -> bool {
    if name.trim().is_empty() || uncertain_attribution(name) {
        return false;
    }
    let birth = sane_year(birth);
    let death = sane_year(death);
    if let Some(d) = death {
        if d >= 1956 {
            return false;
        }
    }
    if !dates_compatible(birth, death, artist) {
        return false;
    }
    let blob = fold(&format!(
        "{name} {} {}",
        birth.map(|n| n.to_string()).unwrap_or_default(),
        death.map(|n| n.to_string()).unwrap_or_default()
    ));
    if !artist.must_all.iter().all(|t| blob.contains(t)) {
        return false;
    }
    let any_ok = artist.must_any.is_empty() || artist.must_any.iter().any(|t| blob.contains(t));
    if any_ok {
        return true;
    }
    death.is_some_and(|d| (d - artist.death).abs() <= 1)
}

fn dates_compatible(birth: Option<i32>, death: Option<i32>, artist: &Artist) -> bool {
    if let Some(d) = death {
        if (d - artist.death).abs() > 4 {
            return false;
        }
    }
    if let Some(b) = birth {
        if (b - artist.birth).abs() > 20 {
            return false;
        }
    }
    true
}

fn years_fit(start: Option<i32>, end: Option<i32>, artist: &Artist) -> bool {
    if let Some(y) = start {
        if y + 10 < artist.birth {
            return false;
        }
    }
    if let Some(y) = end.or(start) {
        if y > artist.death + 8 {
            return false;
        }
    }
    true
}

fn sane_year(y: Option<i32>) -> Option<i32> {
    y.filter(|y| (1000..=1955).contains(y))
}

fn string_list(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    match v {
        Value::Array(arr) => {
            for item in arr {
                if let Some(s) = item.as_str() {
                    let c = clean_ws(s);
                    if c.chars().count() >= 2 && c.chars().count() <= 180 {
                        out.push(c);
                    }
                } else if let Some(s) = item.get("title").and_then(|t| t.as_str()) {
                    let c = clean_ws(s);
                    if c.chars().count() >= 2 && c.chars().count() <= 180 {
                        out.push(c);
                    }
                }
            }
        }
        Value::String(s) => {
            let c = clean_ws(s);
            if c.chars().count() >= 2 {
                out.push(c);
            }
        }
        _ => {}
    }
    out
}

fn clip(s: &str, max_chars: usize) -> String {
    let c = clean_ws(s);
    c.chars().take(max_chars).collect()
}

fn json_bool(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
        || v.as_i64() == Some(1)
        || v.as_str().map(|s| s.eq_ignore_ascii_case("true")).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::all;
    use crate::model::Artist;

    fn artist_named(name: &str) -> Artist {
        all().iter()
            .find(|a| a.name_en == name)
            .map(Artist::from)
            .expect(name)
    }

    #[test]
    fn rejects_workshop_and_wrong_death() {
        let rembrandt = artist_named("Rembrandt");
        assert!(accept_named("Rembrandt van Rijn", Some(1606), Some(1669), &rembrandt));
        assert!(!accept_named("Workshop of Rembrandt", Some(1606), Some(1669), &rembrandt));
        let raphael = artist_named("Raphael");
        assert!(accept_named("Raphael", Some(1483), Some(1520), &raphael));
        assert!(!accept_named(
            "Workshop (?) of Raphael",
            Some(1483),
            Some(1520),
            &raphael
        ));
        assert!(!accept_named("Rembrandt", Some(1606), Some(1800), &rembrandt));
    }

    #[test]
    fn holbein_elder_rejected() {
        let h = artist_named("Hans Holbein the Younger");
        assert!(accept_named("Hans Holbein the Younger", Some(1497), Some(1543), &h));
        assert!(!accept_named("Hans Holbein the Elder", Some(1465), Some(1524), &h));
        assert!(accept_named("Hans Holbein", None, Some(1543), &h));
    }
}
