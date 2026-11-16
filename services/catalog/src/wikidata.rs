use std::collections::HashMap;

use serde_json::Value;

use crate::http::Http;
use crate::model::{Artist, Candidate};
use crate::util::{cache_key, clean_ws, find_years, fold, percent_encode};

#[derive(Clone, Debug)]
pub struct FameHit {
    pub score: i32,
    pub title_ru: Option<String>,
    pub aliases: Vec<String>,
    pub from_wikidata: bool,
}

#[derive(Default)]
pub struct WikiState {
    pub failures: u32,
    pub disabled: bool,
    pub errors: u32,
}

impl WikiState {
    fn note(&mut self, ok: bool) {
        if ok {
            self.failures = 0;
            return;
        }
        self.failures += 1;
        self.errors += 1;
        if self.failures >= 6 {
            self.disabled = true;
            eprintln!("wikidata paused after repeated errors; remaining scores stay conservative");
        }
    }
}

pub fn resolve_artist_qids(http: &mut Http, artists: &mut [Artist], state: &mut WikiState) {
    let known: Vec<String> = artists.iter().filter_map(|a| a.qid.clone()).collect();
    if !known.is_empty() && !state.disabled {
        if let Some(labels) = labels_for(http, &known, state) {
            for artist in artists.iter_mut() {
                let Some(qid) = artist.qid.clone() else { continue };
                let Some((en, ru)) = labels.get(&qid) else { continue };
                let blob = fold(en);
                if !artist.must_all.iter().all(|t| blob.contains(t)) {
                    eprintln!("drop qid {qid} for {}: Wikidata label is {en}", artist.name_en);
                    artist.qid = None;
                    continue;
                }
                if let Some(ru) = ru {
                    if !ru.trim().is_empty() && ru.chars().count() < 80 {
                        artist.name_ru = ru.clone();
                    }
                }
            }
        }
    }
    for artist in artists.iter_mut() {
        if artist.qid.is_some() || state.disabled {
            continue;
        }
        match search_artist(http, artist) {
            Ok(Some(qid)) => {
                state.note(true);
                artist.qid = Some(qid);
            }
            Ok(None) => {}
            Err(err) => {
                eprintln!("wikidata artist {}: {err}", artist.name_en);
                state.note(false);
            }
        }
    }
}

pub fn fame_for(http: &mut Http, work: &Candidate, artist: &Artist, state: &mut WikiState) -> FameHit {
    let conservative = FameHit {
        score: if work.highlight { 4 } else { 2 },
        title_ru: None,
        aliases: Vec::new(),
        from_wikidata: false,
    };
    if state.disabled {
        return conservative;
    }
    if let Some(qid) = &work.artwork_qid {
        match entity_fame(http, qid) {
            Ok(hit) => {
                state.note(true);
                return hit;
            }
            Err(err) => {
                eprintln!("wikidata {qid}: {err}");
                state.note(false);
                if state.disabled {
                    return conservative;
                }
            }
        }
    }
    if state.disabled {
        return conservative;
    }
    match search_artwork(http, work, artist) {
        Ok(Some(qid)) => match entity_fame(http, &qid) {
            Ok(hit) => {
                state.note(true);
                hit
            }
            Err(err) => {
                eprintln!("wikidata {qid}: {err}");
                state.note(false);
                conservative
            }
        },
        Ok(None) => conservative,
        Err(err) => {
            eprintln!("wikidata search: {err}");
            state.note(false);
            conservative
        }
    }
}

fn labels_for(
    http: &mut Http,
    qids: &[String],
    state: &mut WikiState,
) -> Option<HashMap<String, (String, Option<String>)>> {
    let mut map = HashMap::new();
    for chunk in qids.chunks(30) {
        let ids = chunk.join("|");
        let url = format!(
            "https://www.wikidata.org/w/api.php?action=wbgetentities&ids={ids}&props=labels&languages=en%7Cru&format=json"
        );
        let cache = format!("wikidata/labels/{}.json", cache_key(&ids));
        match http.get_json("wikidata", 1100, &cache, &url) {
            Ok(v) => {
                state.note(true);
                let Some(entities) = v.get("entities").and_then(|e| e.as_object()) else {
                    continue;
                };
                for (qid, ent) in entities {
                    if ent.get("missing").is_some() {
                        continue;
                    }
                    let en = ent
                        .pointer("/labels/en/value")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let ru = ent
                        .pointer("/labels/ru/value")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    if !en.is_empty() {
                        map.insert(qid.clone(), (en, ru));
                    }
                }
            }
            Err(err) => {
                eprintln!("wikidata labels: {err}");
                state.note(false);
            }
        }
    }
    Some(map)
}

fn search_artist(http: &mut Http, artist: &Artist) -> Result<Option<String>, String> {
    let query = artist.queries.first().copied().unwrap_or(artist.name_en);
    let url = format!(
        "https://www.wikidata.org/w/api.php?action=wbsearchentities&search={}&language=en&format=json&type=item&limit=5",
        percent_encode(query)
    );
    let cache = format!("wikidata/artist-search/{}.json", cache_key(query));
    let v = http
        .get_json("wikidata", 1100, &cache, &url)
        .map_err(|e| e.to_string())?;
    let Some(hits) = v.get("search").and_then(|s| s.as_array()) else {
        return Ok(None);
    };
    for hit in hits {
        let desc = fold(hit.get("description").and_then(|d| d.as_str()).unwrap_or(""));
        let label = fold(hit.get("label").and_then(|d| d.as_str()).unwrap_or(""));
        if desc.contains("family name")
            || desc.contains("painting by")
            || desc.contains("sculpture")
            || desc.contains("painting series")
        {
            continue;
        }
        if !(desc.contains("painter") || desc.contains("artist") || desc.contains("peint")) {
            continue;
        }
        if !artist.must_all.iter().all(|t| label.contains(t) || desc.contains(t)) {
            continue;
        }
        let years = find_years(&desc);
        if let Some(death) = years.last().copied() {
            if (death - artist.death).abs() > 4 {
                continue;
            }
        }
        return Ok(hit.get("id").and_then(|i| i.as_str()).map(|s| s.to_string()));
    }
    Ok(None)
}

fn search_artwork(http: &mut Http, work: &Candidate, artist: &Artist) -> Result<Option<String>, String> {
    let query = format!("{} {}", work.title_en, artist.name_en);
    let url = format!(
        "https://www.wikidata.org/w/api.php?action=wbsearchentities&search={}&language=en&format=json&type=item&limit=5",
        percent_encode(&query)
    );
    let cache = format!("wikidata/search/{}.json", cache_key(&query));
    let v = http
        .get_json("wikidata", 1100, &cache, &url)
        .map_err(|e| e.to_string())?;
    let Some(hits) = v.get("search").and_then(|s| s.as_array()) else {
        return Ok(None);
    };
    for hit in hits {
        if search_hit_ok(hit, work, artist) {
            return Ok(hit.get("id").and_then(|i| i.as_str()).map(|s| s.to_string()));
        }
    }
    Ok(None)
}

fn search_hit_ok(hit: &Value, work: &Candidate, artist: &Artist) -> bool {
    let desc_raw = hit.get("description").and_then(|d| d.as_str()).unwrap_or("");
    let label_raw = hit.get("label").and_then(|d| d.as_str()).unwrap_or("");
    let desc = fold(desc_raw);
    let label = fold(label_raw);
    if !(desc.contains("painting") || desc.contains("картина")) {
        return false;
    }
    if !artist.must_all.iter().any(|t| desc.contains(t) || label.contains(t)) {
        return false;
    }
    let tokens = distinctive_tokens(&work.title_en);
    let year_ok = work
        .year_start
        .map(|y| desc_raw.contains(&y.to_string()) || label_raw.contains(&y.to_string()))
        .unwrap_or(false);
    if tokens.len() >= 2 {
        tokens.iter().filter(|t| label.contains(t.as_str())).count() >= 2
    } else if tokens.len() == 1 {
        label.contains(&tokens[0]) && (year_ok || fold(label_raw) == fold(&work.title_en))
    } else {
        year_ok && title_words_covered(&work.title_en, &label)
    }
}

fn title_words_covered(title: &str, label: &str) -> bool {
    let words: Vec<String> = fold(title)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 4)
        .map(|s| s.to_string())
        .collect();
    !words.is_empty() && words.iter().all(|w| label.contains(w))
}

fn distinctive_tokens(title: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "portrait", "portraits", "landscape", "landscapes", "flowers", "flower", "water", "lilies",
        "still", "study", "woman", "women", "young", "view", "saint", "virgin", "madame", "river",
        "garden", "bridge", "seated", "standing", "holding", "interior", "figure", "child",
        "children", "family", "scene", "night", "morning", "evening", "summer", "winter", "spring",
        "autumn", "self", "life", "head", "lady", "girl", "boy", "with", "from", "near", "after",
        "over", "under", "into", "the", "and", "man", "men", "three", "four", "five", "small",
        "large", "great", "little", "untitled",
    ];
    fold(title)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 5 && !STOP.contains(t))
        .map(|s| s.to_string())
        .collect()
}

fn entity_fame(http: &mut Http, qid: &str) -> Result<FameHit, String> {
    let url = format!("https://www.wikidata.org/wiki/Special:EntityData/{qid}.json");
    let cache = format!("wikidata/entity/{qid}.json");
    let v = http
        .get_json("wikidata", 1100, &cache, &url)
        .map_err(|e| e.to_string())?;
    let ent = v
        .get("entities")
        .and_then(|e| e.get(qid))
        .ok_or_else(|| format!("missing entity {qid}"))?;
    let score = ent
        .get("sitelinks")
        .and_then(|s| s.as_object())
        .map(|o| o.len() as i32)
        .unwrap_or(0);
    let title_ru = ent
        .pointer("/labels/ru/value")
        .and_then(|v| v.as_str())
        .map(clean_ws)
        .filter(|s| !s.is_empty() && s.chars().count() <= 160 && s.split_whitespace().count() <= 14);
    let mut aliases = Vec::new();
    for lang in ["en", "ru", "fr", "nl", "de", "es", "it"] {
        if let Some(label) = ent
            .pointer(&format!("/labels/{lang}/value"))
            .and_then(|v| v.as_str())
        {
            push_alias(&mut aliases, label);
        }
        if let Some(arr) = ent.get("aliases").and_then(|a| a.get(lang)).and_then(|v| v.as_array()) {
            for item in arr.iter().take(4) {
                if let Some(s) = item.get("value").and_then(|v| v.as_str()) {
                    push_alias(&mut aliases, s);
                }
            }
        }
        if aliases.len() >= 16 {
            break;
        }
    }
    Ok(FameHit {
        score,
        title_ru,
        aliases,
        from_wikidata: true,
    })
}

fn push_alias(out: &mut Vec<String>, s: &str) {
    let c = clean_ws(s);
    if c.chars().count() < 2 || c.chars().count() > 120 || c.contains("http") {
        return;
    }
    if !out.iter().any(|e| e.eq_ignore_ascii_case(&c)) {
        out.push(c);
    }
}
