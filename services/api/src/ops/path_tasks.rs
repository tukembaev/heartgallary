//! Builds and grades the games inside a practice or exam attempt.
//!
//! The stored payload keeps the right answers. The client receives the same
//! tasks with those fields removed.

use std::collections::BTreeSet;

use heart_domain::rng::shuffle;
use heart_domain::{match_answer, AnswerVerdict, DomainRng, SplitMix64};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::{media_url, Tx};
use crate::error::{db, ApiError};

pub struct GivenAnswer {
    pub id: String,
    pub value: String,
    pub stage: Option<u32>,
}

struct Art {
    id: String,
    title: String,
    artist: String,
    year: i32,
    image: String,
}

pub async fn build_payload(tx: &mut Tx<'_>, node_id: Uuid, attempt_id: Uuid) -> Result<Value, ApiError> {
    let row = sqlx::query(
        "SELECT n.kind, n.tasks, n.artwork_ids, n.source_node_ids, n.outcomes_ru, n.section_id, sp.genre_id \
         FROM path_nodes n \
         JOIN path_sections s ON s.id = n.section_id \
         JOIN style_paths sp ON sp.id = s.path_id \
         WHERE n.id = $1",
    )
    .bind(node_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    let kind: String = row.try_get("kind").map_err(db)?;
    let tasks: Value = row.try_get("tasks").map_err(db)?;
    let own: Vec<Uuid> = row.try_get("artwork_ids").map_err(db)?;
    let sources: Vec<Uuid> = row.try_get("source_node_ids").map_err(db)?;
    let outcomes: Vec<String> = row.try_get("outcomes_ru").map_err(db)?;
    let section_id: Uuid = row.try_get("section_id").map_err(db)?;
    let genre_id: Option<Uuid> = row.try_get("genre_id").map_err(db)?;
    let mut ids = own;
    ids.extend(artwork_ids_of(tx, &sources).await?);
    if kind == "exam" {
        let lesson_ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM path_nodes WHERE section_id = $1 AND kind = 'lesson' ORDER BY position",
        )
        .bind(section_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
        ids.extend(artwork_ids_of(tx, &lesson_ids).await?);
    }
    ids.sort();
    ids.dedup();
    let mut arts = load_arts(tx, &ids).await?;
    if arts.len() < 4 {
        if let Some(genre_id) = genre_id {
            let extra: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM artworks WHERE genre_id = $1 AND published AND NOT hidden \
                 ORDER BY fame_score DESC NULLS LAST, id LIMIT 24",
            )
            .bind(genre_id)
            .fetch_all(&mut **tx)
            .await
            .map_err(db)?;
            let mut more = load_arts(tx, &extra).await?;
            arts.append(&mut more);
            arts.sort_by(|left, right| left.id.cmp(&right.id));
            arts.dedup_by(|left, right| left.id == right.id);
        }
    }
    let plan = templates(&tasks, &kind);
    let mut rng = SplitMix64::seed_from_u64(seed_of(attempt_id));
    let mut built = Vec::new();
    for (task_type, count) in plan {
        for _ in 0..count {
            let made = make_task(&mut rng, &task_type, &arts, &outcomes).unwrap_or_else(|| myth(&mut rng, &outcomes, built.len() as u32));
            built.push(made);
        }
    }
    if built.is_empty() {
        built.push(myth(&mut rng, &outcomes, 0));
    }
    for (index, task) in built.iter_mut().enumerate() {
        if let Some(object) = task.as_object_mut() {
            object.insert("id".into(), json!((index + 1).to_string()));
        }
    }
    Ok(json!({ "tasks": built }))
}

pub fn public_tasks(payload: &Value) -> Value {
    let Some(tasks) = payload.get("tasks").and_then(Value::as_array) else {
        return json!([]);
    };
    json!(tasks.iter().map(redact).collect::<Vec<_>>())
}

pub fn grade_payload(payload: &Value, answers: &[GivenAnswer]) -> (u32, u32, Vec<Value>) {
    let Some(tasks) = payload.get("tasks").and_then(Value::as_array) else {
        return (0, 0, Vec::new());
    };
    let mut earned = 0_u32;
    let mut total = 0_u32;
    let mut results = Vec::new();
    for task in tasks {
        total += 100;
        let id = task.get("id").and_then(Value::as_str).unwrap_or("");
        let given = answers.iter().find(|answer| answer.id == id);
        let points = score_task(task, given);
        earned += points;
        results.push(json!({
            "id": id,
            "correct": points == 100,
            "points": points,
            "explanation": task.get("explanation").and_then(Value::as_str).unwrap_or(""),
        }));
    }
    (earned, total, results)
}

fn redact(task: &Value) -> Value {
    let mut copy = task.clone();
    if let Some(object) = copy.as_object_mut() {
        object.remove("answer");
        object.remove("aliases");
        object.remove("explanation");
    }
    copy
}

fn score_task(task: &Value, given: Option<&GivenAnswer>) -> u32 {
    let Some(given) = given else {
        return 0;
    };
    let kind = task.get("type").and_then(Value::as_str).unwrap_or("");
    let answer = task.get("answer").and_then(Value::as_str).unwrap_or("");
    match kind {
        "signature" => {
            let aliases = task
                .get("aliases")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(|item| item.as_str()).collect::<Vec<_>>())
                .filter(|items| !items.is_empty())
                .unwrap_or_else(|| vec![answer]);
            if matches!(match_answer(&given.value, &aliases), AnswerVerdict::Accept) {
                100
            } else {
                0
            }
        }
        "reveal" => {
            if given.value != answer {
                return 0;
            }
            match given.stage.unwrap_or(0).min(3) {
                0 => 100,
                1 => 75,
                2 => 50,
                _ => 25,
            }
        }
        "chronology" => {
            if sequence(&given.value) == sequence(answer) {
                100
            } else {
                0
            }
        }
        "pairs" | "curator" => {
            if pairs(&given.value) == pairs(answer) && !answer.is_empty() {
                100
            } else {
                0
            }
        }
        _ => {
            if !answer.is_empty() && given.value == answer {
                100
            } else {
                0
            }
        }
    }
}

fn sequence(raw: &str) -> Vec<String> {
    raw.split(',').map(|part| part.trim().to_string()).filter(|part| !part.is_empty()).collect()
}

fn pairs(raw: &str) -> BTreeSet<(String, String)> {
    raw.split(',')
        .filter_map(|part| {
            let (left, right) = part.split_once('=')?;
            let left = left.trim();
            let right = right.trim();
            if left.is_empty() || right.is_empty() {
                None
            } else {
                Some((left.to_string(), right.to_string()))
            }
        })
        .collect()
}

fn templates(raw: &Value, kind: &str) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    if let Some(items) = raw.as_array() {
        for item in items {
            let task_type = item.get("type").and_then(Value::as_str).unwrap_or("").to_string();
            if task_type.is_empty() {
                continue;
            }
            let count = item.get("count").and_then(Value::as_u64).unwrap_or(1).clamp(1, 8) as u32;
            out.push((task_type, count));
        }
    }
    if out.is_empty() {
        defaults(kind)
    } else {
        out
    }
}

fn defaults(kind: &str) -> Vec<(String, u32)> {
    if kind == "exam" {
        vec![
            ("whose_brush".into(), 2),
            ("fragment".into(), 1),
            ("chronology".into(), 1),
            ("pairs".into(), 1),
            ("true_myth".into(), 2),
            ("curator".into(), 1),
            ("reveal".into(), 1),
            ("odd_one".into(), 1),
            ("signature".into(), 2),
        ]
    } else {
        vec![
            ("whose_brush".into(), 1),
            ("fragment".into(), 1),
            ("true_myth".into(), 1),
            ("signature".into(), 1),
            ("chronology".into(), 1),
            ("odd_one".into(), 1),
        ]
    }
}

fn make_task(rng: &mut SplitMix64, kind: &str, arts: &[Art], outcomes: &[String]) -> Option<Value> {
    match kind {
        "whose_brush" => choice(rng, arts, "whose_brush", "Чья кисть?"),
        "reveal" => choice(rng, arts, "reveal", "Кто написал эту картину?"),
        "fragment" => fragment(rng, arts),
        "chronology" => chronology(rng, arts),
        "pairs" => pairs_task(rng, arts),
        "true_myth" => {
            let salt = rng.next_u32();
            Some(myth(rng, outcomes, salt))
        }
        "curator" => curator(rng, arts),
        "odd_one" => odd_one(rng, arts),
        "signature" => signature(rng, arts),
        _ => None,
    }
}

fn choice(rng: &mut SplitMix64, arts: &[Art], kind: &str, prompt: &str) -> Option<Value> {
    let usable: Vec<&Art> = arts.iter().filter(|art| !art.artist.is_empty()).collect();
    let art = *usable.get(rng.gen_index(usable.len()))?;
    let mut names: Vec<String> = usable
        .iter()
        .map(|item| item.artist.clone())
        .filter(|name| name != &art.artist)
        .collect();
    names.sort();
    names.dedup();
    if names.len() < 2 {
        return None;
    }
    shuffle(rng, &mut names);
    names.truncate(3);
    names.push(art.artist.clone());
    shuffle(rng, &mut names);
    let options: Vec<Value> = names
        .iter()
        .map(|name| json!({"id": name, "label": name}))
        .collect();
    Some(json!({
        "type": kind,
        "prompt": prompt,
        "image_url": art.image,
        "artwork_id": art.id,
        "options": options,
        "answer": art.artist,
        "explanation": format!("Это {}.", art.artist),
    }))
}

fn fragment(rng: &mut SplitMix64, arts: &[Art]) -> Option<Value> {
    if arts.len() < 3 {
        return None;
    }
    let mut picks = unique_picks(rng, arts, 4);
    if picks.len() < 3 {
        return None;
    }
    let correct = picks[0];
    shuffle(rng, &mut picks);
    let options: Vec<Value> = picks
        .iter()
        .map(|art| json!({"id": art.id, "label": art.title, "image_url": art.image}))
        .collect();
    let crop = json!({
        "x": (rng.below(50) as f64) / 100.0,
        "y": (rng.below(50) as f64) / 100.0,
        "w": 0.28,
        "h": 0.28,
    });
    Some(json!({
        "type": "fragment",
        "prompt": "Какой картине принадлежит фрагмент?",
        "image_url": correct.image,
        "crop": crop,
        "options": options,
        "answer": correct.id,
        "explanation": format!("Фрагмент из «{}».", correct.title),
    }))
}

fn chronology(rng: &mut SplitMix64, arts: &[Art]) -> Option<Value> {
    let mut dated: Vec<&Art> = arts.iter().filter(|art| art.year > 0).collect();
    dated.sort_by(|left, right| left.year.cmp(&right.year).then(left.id.cmp(&right.id)));
    dated.dedup_by(|left, right| left.year == right.year);
    if dated.len() < 3 {
        return None;
    }
    shuffle(rng, &mut dated);
    dated.truncate(4);
    let mut ordered = dated.clone();
    ordered.sort_by(|left, right| left.year.cmp(&right.year).then(left.id.cmp(&right.id)));
    let answer = ordered.iter().map(|art| art.id.as_str()).collect::<Vec<_>>().join(",");
    shuffle(rng, &mut dated);
    let items: Vec<Value> = dated
        .iter()
        .map(|art| json!({"id": art.id, "title": art.title, "image_url": art.image}))
        .collect();
    Some(json!({
        "type": "chronology",
        "prompt": "Расставьте картины от ранней к поздней",
        "items": items,
        "answer": answer,
        "explanation": "Порядок следует году создания.",
    }))
}

fn pairs_task(rng: &mut SplitMix64, arts: &[Art]) -> Option<Value> {
    if arts.len() < 3 {
        return None;
    }
    let picks = unique_picks(rng, arts, 4);
    if picks.len() < 3 {
        return None;
    }
    let mut right: Vec<Value> = picks
        .iter()
        .map(|art| json!({"id": art.id, "label": label_of(art)}))
        .collect();
    shuffle(rng, &mut right);
    let left: Vec<Value> = picks
        .iter()
        .map(|art| json!({"id": art.id, "title": art.title, "image_url": art.image}))
        .collect();
    let answer = picks
        .iter()
        .map(|art| format!("{}={}", art.id, art.id))
        .collect::<Vec<_>>()
        .join(",");
    Some(json!({
        "type": "pairs",
        "prompt": "Соедините картину с названием",
        "left": left,
        "right": right,
        "answer": answer,
        "explanation": "Каждая картина соединяется со своим названием.",
    }))
}

fn curator(rng: &mut SplitMix64, arts: &[Art]) -> Option<Value> {
    let mut by_artist: Vec<(String, Vec<&Art>)> = Vec::new();
    for art in arts.iter().filter(|art| !art.artist.is_empty()) {
        if let Some((_, group)) = by_artist.iter_mut().find(|(name, _)| name == &art.artist) {
            group.push(art);
        } else {
            by_artist.push((art.artist.clone(), vec![art]));
        }
    }
    by_artist.retain(|(_, group)| !group.is_empty());
    if by_artist.len() < 2 {
        return None;
    }
    by_artist.sort_by(|left, right| right.1.len().cmp(&left.1.len()).then(left.0.cmp(&right.0)));
    let halls = vec![by_artist[0].0.clone(), by_artist[1].0.clone()];
    let mut picks = Vec::new();
    for (_, group) in by_artist.iter().take(2) {
        let mut group = group.clone();
        shuffle(rng, &mut group);
        picks.extend(group.into_iter().take(2));
    }
    if picks.len() < 3 {
        return None;
    }
    shuffle(rng, &mut picks);
    let items: Vec<Value> = picks
        .iter()
        .map(|art| json!({"id": art.id, "title": art.title, "image_url": art.image}))
        .collect();
    let answer = picks
        .iter()
        .map(|art| format!("{}={}", art.id, art.artist))
        .collect::<Vec<_>>()
        .join(",");
    Some(json!({
        "type": "curator",
        "prompt": "Разложите картины по залам",
        "halls": halls,
        "items": items,
        "answer": answer,
        "explanation": "Зал называется именем автора.",
    }))
}

fn odd_one(rng: &mut SplitMix64, arts: &[Art]) -> Option<Value> {
    let mut by_artist: Vec<(String, Vec<&Art>)> = Vec::new();
    for art in arts.iter().filter(|art| !art.artist.is_empty()) {
        if let Some((_, group)) = by_artist.iter_mut().find(|(name, _)| name == &art.artist) {
            group.push(art);
        } else {
            by_artist.push((art.artist.clone(), vec![art]));
        }
    }
    let majority = by_artist.iter().find(|(_, group)| group.len() >= 3)?;
    let odd = by_artist.iter().find(|(name, group)| name != &majority.0 && !group.is_empty())?;
    let mut same = majority.1.clone();
    shuffle(rng, &mut same);
    let mut picks = same.into_iter().take(3).collect::<Vec<_>>();
    picks.push(odd.1[0]);
    let odd_id = odd.1[0].id.clone();
    shuffle(rng, &mut picks);
    let items: Vec<Value> = picks
        .iter()
        .map(|art| json!({"id": art.id, "title": art.title, "image_url": art.image, "label": art.artist}))
        .collect();
    Some(json!({
        "type": "odd_one",
        "prompt": "Какая картина здесь лишняя?",
        "items": items,
        "answer": odd_id,
        "explanation": format!("Лишняя картина другого автора: {}.", odd.0),
    }))
}

fn signature(rng: &mut SplitMix64, arts: &[Art]) -> Option<Value> {
    let usable: Vec<&Art> = arts.iter().filter(|art| !art.artist.is_empty()).collect();
    let art = *usable.get(rng.gen_index(usable.len()))?;
    Some(json!({
        "type": "signature",
        "prompt": "Подпишите автора",
        "image_url": art.image,
        "artwork_id": art.id,
        "title": art.title,
        "answer": art.artist,
        "aliases": [art.artist],
        "explanation": format!("Автор — {}.", art.artist),
    }))
}

fn myth(rng: &mut SplitMix64, outcomes: &[String], salt: u32) -> Value {
    let statement = outcomes
        .get((salt as usize).wrapping_add(rng.below(8) as usize) % outcomes.len().max(1))
        .cloned()
        .unwrap_or_else(|| "Картины этого шага относятся к теме урока".to_string());
    let flip = !outcomes.is_empty() && salt % 2 == 1;
    if flip {
        json!({
            "type": "true_myth",
            "prompt": format!("Неверно, что {statement}"),
            "answer": "false",
            "explanation": "Утверждение с «неверно» ложное.",
        })
    } else {
        json!({
            "type": "true_myth",
            "prompt": statement,
            "answer": "true",
            "explanation": "Это верное утверждение урока.",
        })
    }
}

fn unique_picks<'a>(rng: &mut SplitMix64, arts: &'a [Art], count: usize) -> Vec<&'a Art> {
    let mut indexes: Vec<usize> = (0..arts.len()).collect();
    shuffle(rng, &mut indexes);
    indexes.into_iter().take(count.min(arts.len())).map(|index| &arts[index]).collect()
}

fn label_of(art: &Art) -> String {
    if art.title.is_empty() { art.artist.clone() } else { art.title.clone() }
}

fn seed_of(id: Uuid) -> u64 {
    let mut seed = 0xcbf2_9ce4_8422_2325_u64;
    for byte in id.as_bytes() {
        seed ^= u64::from(*byte);
        seed = seed.wrapping_mul(0x100_0000_01b3);
    }
    seed
}

async fn artwork_ids_of(tx: &mut Tx<'_>, nodes: &[Uuid]) -> Result<Vec<Uuid>, ApiError> {
    if nodes.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<Vec<Uuid>> = sqlx::query_scalar("SELECT artwork_ids FROM path_nodes WHERE id = ANY($1)")
        .bind(nodes)
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
    Ok(rows.into_iter().flatten().collect())
}

async fn load_arts(tx: &mut Tx<'_>, ids: &[Uuid]) -> Result<Vec<Art>, ApiError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(
        "SELECT a.id, a.title_ru, a.year_start, ar.name_ru AS artist, img.path \
         FROM artworks a \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images WHERE artwork_id = a.id AND role IN ('large', 'medium', 'thumb') \
            ORDER BY CASE role WHEN 'large' THEN 1 WHEN 'medium' THEN 2 ELSE 3 END LIMIT 1 \
         ) img ON true \
         WHERE a.id = ANY($1) AND a.published AND NOT a.hidden",
    )
    .bind(ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut arts = Vec::new();
    for row in rows {
        let id: Uuid = row.try_get("id").map_err(db)?;
        let path: Option<String> = row.try_get("path").map_err(db)?;
        arts.push(Art {
            id: id.to_string(),
            title: row.try_get::<String, _>("title_ru").map_err(db)?,
            artist: row.try_get::<Option<String>, _>("artist").map_err(db)?.unwrap_or_default(),
            year: row.try_get::<Option<i32>, _>("year_start").map_err(db)?.unwrap_or(0),
            image: path.map(|path| media_url(&path)).unwrap_or_default(),
        });
    }
    arts.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(arts)
}
