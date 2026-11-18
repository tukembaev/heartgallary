//! Style paths and the shared daily quests.
//!
//! Reading a node is free. Experience and quest rewards are decided here.
//! The client never sends an experience amount or a "quiz passed" flag.

use chrono::{Duration, NaiveDate, Utc};
use heart_domain::paths::{
    attempt_mode, credit_lesson, gates, grade_attempt, threshold_reached, AttemptMode, LockReason, NodeKind, NodeSnap,
    NodeStatus, Progress,
};
use heart_domain::{EnergyState, PackKind};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::game::{open_in_tx, open_trail};
use super::{
    ensure_shell, load_energy, load_receipt, lock_user, media_url, post_ledger, save_energy, save_receipt, year_label,
    Tx,
};
use crate::engine;
use crate::error::{db, ApiError};
use crate::state::AppState;

pub async fn list_paths(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        "SELECT sp.slug, sp.title_ru, sp.blurb_ru, sp.map_theme, g.slug AS genre_slug, \
            (SELECT COUNT(*) FROM path_sections s WHERE s.path_id = sp.id) AS sections_total, \
            (SELECT COUNT(*) FROM path_sections s \
              WHERE s.path_id = sp.id AND EXISTS ( \
                SELECT 1 FROM path_nodes n \
                JOIN path_node_progress p ON p.node_id = n.id \
                WHERE n.section_id = s.id AND n.kind = 'exam' \
                  AND p.user_id = $1 AND p.state = 'credited' \
                  AND n.position = ( \
                    SELECT MAX(n2.position) FROM path_nodes n2 \
                    WHERE n2.section_id = s.id AND n2.kind = 'exam' \
                  ) \
              )) AS sections_done, \
            COALESCE((SELECT xp FROM path_xp x WHERE x.path_id = sp.id AND x.user_id = $1), 0) AS xp, \
            COALESCE((SELECT MAX(xp_required) FROM path_reward_tiers t WHERE t.path_id = sp.id), 0) AS xp_max, \
            EXISTS(SELECT 1 FROM user_styles us WHERE us.user_id = $1 AND us.genre_id = sp.genre_id) AS opened \
         FROM style_paths sp \
         JOIN genres g ON g.id = sp.genre_id \
         WHERE sp.published AND sp.genre_id IS NOT NULL \
         ORDER BY sp.sort_order, sp.title_ru",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut paths = Vec::with_capacity(rows.len());
    for row in rows {
        paths.push(json!({
            "slug": row.try_get::<String, _>("slug").map_err(db)?,
            "title": row.try_get::<String, _>("title_ru").map_err(db)?,
            "blurb": row.try_get::<String, _>("blurb_ru").map_err(db)?,
            "map_theme": theme(&row.try_get::<String, _>("map_theme").map_err(db)?),
            "genre_slug": row.try_get::<Option<String>, _>("genre_slug").map_err(db)?,
            "sections_done": row.try_get::<i64, _>("sections_done").map_err(db)?,
            "sections_total": row.try_get::<i64, _>("sections_total").map_err(db)?,
            "xp": row.try_get::<i32, _>("xp").map_err(db)?,
            "xp_max": row.try_get::<i32, _>("xp_max").map_err(db)?,
            "opened": row.try_get::<bool, _>("opened").map_err(db)?,
        }));
    }
    Ok(json!({ "paths": paths }))
}

pub async fn path_detail(state: &AppState, user_id: Uuid, slug: &str) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let energy = refresh_energy(&mut tx, state, user_id).await?;
    let head = load_head(&mut tx, slug).await?;
    ensure_style_open(&mut tx, user_id, head.genre_id).await?;
    let graph = load_graph(&mut tx, head.id, user_id).await?;
    let xp = load_xp(&mut tx, user_id, head.id).await?;
    let rewards = load_rewards(&mut tx, user_id, head.id, xp).await?;
    tx.commit().await.map_err(db)?;
    Ok(detail_body(&head, &graph, xp, &rewards, &energy_body(state, energy), &state.config.paths))
}

pub async fn node_detail(state: &AppState, user_id: Uuid, node_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let placed = place_node(&mut tx, node_id).await?;
    ensure_style_open(&mut tx, user_id, placed.genre_id).await?;
    let graph = load_graph(&mut tx, placed.path_id, user_id).await?;
    let gate = node_gate(&graph, node_id).ok_or(ApiError::NotFound)?;
    if gate.status == NodeStatus::Locked {
        let reason = gate.lock.unwrap_or(LockReason::Previous);
        return Err(locked(reason));
    }
    let material = load_material(&mut tx, node_id).await?;
    let artworks = load_artworks(&mut tx, &material.artwork_ids).await?;
    let artists = load_artists(&mut tx, &material.artist_ids).await?;
    tx.commit().await.map_err(db)?;
    let next_id = next_open_node(&graph, node_id);
    Ok(json!({
        "id": node_id,
        "path_slug": placed.slug,
        "section_position": placed.section_position,
        "section_title": placed.section_title,
        "position": placed.position,
        "kind": placed.kind.as_str(),
        "title": material.title,
        "body_md": material.body,
        "status": gate.status.as_str(),
        "artworks": artworks,
        "artists": artists,
        "questions": public_questions(&material.questions),
        "next_node_id": next_id,
    }))
}

pub async fn complete_node(
    state: &AppState,
    user_id: Uuid,
    node_id: Uuid,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    if let Some(saved) = load_receipt(&mut tx, user_id, idempotency_key).await? {
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    let placed = place_node(&mut tx, node_id).await?;
    ensure_style_open(&mut tx, user_id, placed.genre_id).await?;
    let graph = load_graph(&mut tx, placed.path_id, user_id).await?;
    let gate = node_gate(&graph, node_id).ok_or(ApiError::NotFound)?;
    if gate.status == NodeStatus::Locked {
        return Err(locked(gate.lock.unwrap_or(LockReason::Previous)));
    }
    if placed.kind != NodeKind::Lesson {
        return Err(ApiError::bad("lessons only"));
    }
    let current = progress_of(&graph, node_id);
    let (outcome_progress, xp_gained, coins_gained, shards_gained, energy) =
        credit_lesson_row(&mut tx, state, user_id, placed.path_id, node_id, current, idempotency_key).await?;
    let unlocked = if outcome_progress == Progress::Credited {
        artwork_grants(&mut tx, "node", Some(node_id), None, None).await?
    } else {
        Vec::new()
    };
    let xp = load_xp(&mut tx, user_id, placed.path_id).await?;
    let body = json!({
        "status": outcome_progress.as_str().unwrap_or("credited"),
        "xp_gained": xp_gained,
        "coins_gained": coins_gained,
        "shards_gained": shards_gained,
        "xp": xp,
        "energy": energy_body(state, energy),
        "practice": false,
        "unlocked": unlocked,
        "unlocked_total": unlocked.len(),
    });
    save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
    tx.commit().await.map_err(db)?;
    Ok(body)
}

pub async fn claim_reward(
    state: &AppState,
    user_id: Uuid,
    slug: &str,
    tier_id: Uuid,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    if let Some(saved) = load_receipt(&mut tx, user_id, idempotency_key).await? {
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    let head = load_head(&mut tx, slug).await?;
    let tier = load_tier(&mut tx, head.id, tier_id).await?;
    let xp = load_xp(&mut tx, user_id, head.id).await?;
    if !threshold_reached(xp.max(0) as u32, tier.xp_required.max(0) as u32) {
        return Err(ApiError::Conflict(json!({
            "error": "threshold",
            "xp": xp,
            "required": tier.xp_required,
        })));
    }
    if tier_claimed(&mut tx, user_id, tier_id).await? {
        let pack = if tier.kind == "trail_pack" {
            load_pack(&mut tx, &pack_key(user_id, tier_id)).await?
        } else {
            Value::Null
        };
        let body = claim_body(&tier, true, pack);
        save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
        tx.commit().await.map_err(db)?;
        return Ok(body);
    }
    if tier.kind == "trail_pack" {
        tx.commit().await.map_err(db)?;
        let artwork = trail_artwork(state, head.id).await?;
        let pack = open_trail(state, user_id, artwork, &pack_key(user_id, tier_id)).await?;
        let mut tx = state.pool.begin().await.map_err(db)?;
        lock_user(&mut tx, user_id).await?;
        insert_claim(&mut tx, user_id, tier_id, idempotency_key).await?;
        let body = claim_body(&tier, false, pack);
        save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
        tx.commit().await.map_err(db)?;
        return Ok(body);
    }
    grant_tier(&mut tx, user_id, &tier).await?;
    insert_claim(&mut tx, user_id, tier_id, idempotency_key).await?;
    let body = claim_body(&tier, false, Value::Null);
    save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
    tx.commit().await.map_err(db)?;
    Ok(body)
}

pub async fn list_quests(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let today = engine::today();
    let quests = sync_quests(&mut tx, state).await?;
    let measured = measure(&mut tx, user_id, today, &quests).await?;
    store_progress(&mut tx, user_id, today, &measured).await?;
    let reviews_due: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM review_schedule WHERE user_id = $1 AND due_on <= $2",
    )
    .bind(user_id)
    .bind(today)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let artwork = daily_artwork(&mut tx, today).await?;
    tx.commit().await.map_err(db)?;
    let mut body = Vec::with_capacity(measured.len());
    for quest in measured {
        let mut row = json!({
            "id": quest.id,
            "key": quest.key,
            "goal": quest.goal,
            "progress": quest.progress,
            "coins": quest.coins,
            "shards": quest.shards,
            "claimed": quest.claimed,
            "claimable": quest.progress >= quest.goal && !quest.claimed,
            "chest": quest.chest,
        });
        if quest.key == "daily_painting" {
            if let Some(object) = row.as_object_mut() {
                object.insert("artwork".into(), artwork.clone());
            }
        }
        body.push(row);
    }
    Ok(json!({ "reviews_due": reviews_due, "quests": body }))
}

pub async fn claim_quest(
    state: &AppState,
    user_id: Uuid,
    quest_id: Uuid,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    if let Some(saved) = load_receipt(&mut tx, user_id, idempotency_key).await? {
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    let today = engine::today();
    let quests = sync_quests(&mut tx, state).await?;
    let measured = measure(&mut tx, user_id, today, &quests).await?;
    store_progress(&mut tx, user_id, today, &measured).await?;
    let quest = measured
        .iter()
        .find(|item| item.id == quest_id)
        .ok_or(ApiError::NotFound)?;
    if quest.claimed {
        let pack = if quest.chest {
            load_pack(&mut tx, &format!("quest-chest:{user_id}:{today}")).await?
        } else {
            Value::Null
        };
        let body = quest_body(true, quest.coins, quest.shards, pack);
        save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
        tx.commit().await.map_err(db)?;
        return Ok(body);
    }
    if quest.progress < quest.goal {
        return Err(ApiError::Conflict(json!({"error": "not_ready"})));
    }
    let pack = if quest.chest {
        open_in_tx(
            &mut tx,
            state,
            user_id,
            &PackKind::DailyGift,
            None,
            &format!("quest-chest:{user_id}:{today}"),
            None,
        )
        .await?
    } else {
        if quest.key == "daily_painting" {
            bump_streak(&mut tx, user_id, today).await?;
        }
        if quest.coins > 0 {
            post_ledger(
                &mut tx,
                user_id,
                "coins",
                i64::from(quest.coins),
                "daily_quest",
                &format!("quest:{user_id}:{quest_id}:{today}:coins"),
                json!({"key": quest.key}),
            )
            .await?;
        }
        if quest.shards > 0 {
            post_ledger(
                &mut tx,
                user_id,
                "shards",
                i64::from(quest.shards),
                "daily_quest",
                &format!("quest:{user_id}:{quest_id}:{today}:shards"),
                json!({"key": quest.key}),
            )
            .await?;
        }
        Value::Null
    };
    sqlx::query(
        "UPDATE daily_quest_progress SET claimed = true, idempotency_key = $4 \
         WHERE user_id = $1 AND quest_id = $2 AND day = $3",
    )
    .bind(user_id)
    .bind(quest_id)
    .bind(today)
    .bind(idempotency_key)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let body = quest_body(false, quest.coins, quest.shards, pack);
    save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
    tx.commit().await.map_err(db)?;
    Ok(body)
}

struct Head {
    id: Uuid,
    slug: String,
    title: String,
    blurb: String,
    map_theme: String,
    genre_slug: Option<String>,
    genre_id: Option<Uuid>,
}

struct GraphNode {
    id: Uuid,
    position: i32,
    kind: NodeKind,
    title: String,
    summary: String,
    outcomes: Vec<String>,
    duration_min: i32,
    progress: Progress,
    energy_cost: i32,
    pass_percent: Option<i32>,
    best_stars: i32,
    unlock_count: i64,
}

struct SectionBuild {
    id: Uuid,
    position: i32,
    title: String,
    nodes: Vec<GraphNode>,
}

struct Placed {
    path_id: Uuid,
    slug: String,
    path_title: String,
    section_position: i32,
    section_title: String,
    position: i32,
    kind: NodeKind,
    genre_id: Option<Uuid>,
}

struct Material {
    title: String,
    body: String,
    artwork_ids: Vec<Uuid>,
    artist_ids: Vec<Uuid>,
    questions: Value,
}

struct Tier {
    id: Uuid,
    kind: String,
    xp_required: i32,
    coins: i32,
    shards: i32,
    frame: Option<String>,
    title: Option<String>,
}

struct QuestRow {
    id: Uuid,
    key: String,
    goal: i32,
    coins: i32,
    shards: i32,
    chest: bool,
}

struct Measured {
    id: Uuid,
    key: String,
    goal: i32,
    coins: i32,
    shards: i32,
    chest: bool,
    progress: i32,
    claimed: bool,
}

async fn load_head(tx: &mut Tx<'_>, slug: &str) -> Result<Head, ApiError> {
    let row = sqlx::query(
        "SELECT sp.id, sp.slug, sp.title_ru, sp.blurb_ru, sp.map_theme, sp.genre_id, g.slug AS genre_slug \
         FROM style_paths sp LEFT JOIN genres g ON g.id = sp.genre_id WHERE sp.slug = $1",
    )
    .bind(slug)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    Ok(Head {
        id: row.try_get("id").map_err(db)?,
        slug: row.try_get("slug").map_err(db)?,
        title: row.try_get("title_ru").map_err(db)?,
        blurb: row.try_get("blurb_ru").map_err(db)?,
        map_theme: row.try_get("map_theme").map_err(db)?,
        genre_slug: row.try_get("genre_slug").map_err(db)?,
        genre_id: row.try_get("genre_id").map_err(db)?,
    })
}

async fn load_graph(tx: &mut Tx<'_>, path_id: Uuid, user_id: Uuid) -> Result<Vec<SectionBuild>, ApiError> {
    let rows = sqlx::query(
        "SELECT s.id AS section_id, s.position AS section_position, s.title_ru AS section_title, \
                n.id AS node_id, n.position AS node_position, n.kind, n.title_ru AS node_title, p.state, \
                n.summary_ru, n.outcomes_ru, n.duration_min, \
                n.energy_cost, n.pass_percent, COALESCE(p.best_stars, 0) AS best_stars, \
                (SELECT COUNT(*) FROM unlock_grants g WHERE g.node_id = n.id) AS unlock_count \
         FROM path_sections s \
         LEFT JOIN path_nodes n ON n.section_id = s.id \
         LEFT JOIN path_node_progress p ON p.node_id = n.id AND p.user_id = $2 \
         WHERE s.path_id = $1 \
         ORDER BY s.position, n.position NULLS LAST",
    )
    .bind(path_id)
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut sections: Vec<SectionBuild> = Vec::new();
    for row in rows {
        let section_id: Uuid = row.try_get("section_id").map_err(db)?;
        if sections.last().map(|section| section.id) != Some(section_id) {
            sections.push(SectionBuild {
                id: section_id,
                position: row.try_get("section_position").map_err(db)?,
                title: row.try_get("section_title").map_err(db)?,
                nodes: Vec::new(),
            });
        }
        let node_id: Option<Uuid> = row.try_get("node_id").map_err(db)?;
        if let Some(node_id) = node_id {
            let kind: String = row.try_get("kind").map_err(db)?;
            let state: Option<String> = row.try_get("state").map_err(db)?;
            if let Some(section) = sections.last_mut() {
                section.nodes.push(GraphNode {
                    id: node_id,
                    position: row.try_get("node_position").map_err(db)?,
                    kind: NodeKind::parse(&kind),
                    title: row.try_get("node_title").map_err(db)?,
                    summary: row.try_get("summary_ru").map_err(db)?,
                    outcomes: row.try_get("outcomes_ru").map_err(db)?,
                    duration_min: row.try_get("duration_min").map_err(db)?,
                    progress: Progress::parse(state.as_deref()),
                    energy_cost: row.try_get("energy_cost").map_err(db)?,
                    pass_percent: row.try_get("pass_percent").map_err(db)?,
                    best_stars: row.try_get("best_stars").map_err(db)?,
                    unlock_count: row.try_get("unlock_count").map_err(db)?,
                });
            }
        }
    }
    Ok(sections)
}

fn snaps(sections: &[SectionBuild]) -> Vec<Vec<NodeSnap>> {
    sections
        .iter()
        .map(|section| {
            section
                .nodes
                .iter()
                .map(|node| NodeSnap {
                    kind: node.kind,
                    progress: node.progress,
                })
                .collect()
        })
        .collect()
}

fn node_gate(sections: &[SectionBuild], node_id: Uuid) -> Option<heart_domain::paths::NodeGate> {
    let laid = gates(&snaps(sections));
    for (section, gate) in sections.iter().zip(laid) {
        for (node, node_gate) in section.nodes.iter().zip(gate.nodes) {
            if node.id == node_id {
                return Some(node_gate);
            }
        }
    }
    None
}

fn progress_of(sections: &[SectionBuild], node_id: Uuid) -> Progress {
    sections
        .iter()
        .flat_map(|section| section.nodes.iter())
        .find(|node| node.id == node_id)
        .map(|node| node.progress)
        .unwrap_or(Progress::None)
}

fn next_open_node(sections: &[SectionBuild], node_id: Uuid) -> Option<Uuid> {
    let laid = gates(&snaps(sections));
    let flat: Vec<(Uuid, NodeStatus)> = sections
        .iter()
        .zip(laid)
        .flat_map(|(section, gate)| {
            section
                .nodes
                .iter()
                .zip(gate.nodes)
                .map(|(node, node_gate)| (node.id, node_gate.status))
        })
        .collect();
    let index = flat.iter().position(|(id, _)| *id == node_id)?;
    flat.get(index + 1).and_then(|(id, status)| (*status != NodeStatus::Locked).then_some(*id))
}

fn detail_body(
    head: &Head,
    sections: &[SectionBuild],
    xp: i32,
    rewards: &[Value],
    energy: &Value,
    cfg: &heart_domain::config::PathCfg,
) -> Value {
    let laid = gates(&snaps(sections));
    let mut section_json = Vec::new();
    let mut xp_max = 0_i32;
    for reward in rewards {
        if let Some(required) = reward.get("xp_required").and_then(Value::as_i64) {
            xp_max = xp_max.max(required as i32);
        }
    }
    for (section, gate) in sections.iter().zip(laid) {
        let mut nodes = Vec::new();
        let mut previous_title = String::new();
        for (node, node_gate) in section.nodes.iter().zip(gate.nodes) {
            let economy = node.kind.economy(cfg);
            let lock_label = match node_gate.lock {
                Some(LockReason::Section) => Some("Итоговый тест предыдущего раздела".to_string()),
                Some(LockReason::Previous) if !previous_title.is_empty() => {
                    Some(format!("Пройдите «{previous_title}»"))
                }
                Some(LockReason::Previous) => Some("Пройдите предыдущую точку".to_string()),
                None => None,
            };
            nodes.push(json!({
                "id": node.id,
                "position": node.position,
                "kind": node.kind.as_str(),
                "title": node.title,
                "status": node_gate.status.as_str(),
                "lock_reason": node_gate.lock.map(LockReason::as_str),
                "lock_label": lock_label,
                "energy_cost": if node.energy_cost > 0 || node.kind == NodeKind::Lesson { node.energy_cost } else { economy.energy as i32 },
                "pass_percent": node.pass_percent.unwrap_or(economy.pass_percent as i32),
                "best_stars": node.best_stars,
                "unlock_count": node.unlock_count,
                "summary": node.summary,
                "outcomes": node.outcomes,
                "duration_min": node.duration_min,
                "xp": economy.xp,
                "coins": economy.coins,
                "shards": economy.shards,
            }));
            previous_title = node.title.clone();
        }
        section_json.push(json!({
            "id": section.id,
            "position": section.position,
            "title": section.title,
            "unlocked": gate.unlocked,
            "lock_reason": if gate.unlocked { Value::Null } else { json!("section") },
            "nodes": nodes,
        }));
    }
    json!({
        "slug": head.slug,
        "title": head.title,
        "blurb": head.blurb,
        "map_theme": theme(&head.map_theme),
        "genre_slug": head.genre_slug,
        "xp": xp,
        "xp_max": xp_max,
        "energy": energy,
        "sections": section_json,
        "rewards": rewards,
    })
}

async fn place_node(tx: &mut Tx<'_>, node_id: Uuid) -> Result<Placed, ApiError> {
    let row = sqlx::query(
        "SELECT n.position, n.kind, s.path_id, s.position AS section_position, s.title_ru AS section_title, \
                sp.slug, sp.title_ru AS path_title, sp.genre_id \
         FROM path_nodes n \
         JOIN path_sections s ON s.id = n.section_id \
         JOIN style_paths sp ON sp.id = s.path_id \
         WHERE n.id = $1",
    )
    .bind(node_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let kind: String = row.try_get("kind").map_err(db)?;
    Ok(Placed {
        path_id: row.try_get("path_id").map_err(db)?,
        slug: row.try_get("slug").map_err(db)?,
        path_title: row.try_get("path_title").map_err(db)?,
        section_position: row.try_get("section_position").map_err(db)?,
        section_title: row.try_get("section_title").map_err(db)?,
        position: row.try_get("position").map_err(db)?,
        kind: NodeKind::parse(&kind),
        genre_id: row.try_get("genre_id").map_err(db)?,
    })
}

async fn ensure_style_open(tx: &mut Tx<'_>, user_id: Uuid, genre_id: Option<Uuid>) -> Result<(), ApiError> {
    let Some(genre_id) = genre_id else {
        return Err(ApiError::Conflict(json!({"error": "style_locked"})));
    };
    let open: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM user_styles WHERE user_id = $1 AND genre_id = $2)",
    )
    .bind(user_id)
    .bind(genre_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    if open {
        Ok(())
    } else {
        Err(ApiError::Conflict(json!({"error": "style_locked"})))
    }
}

async fn path_genre(tx: &mut Tx<'_>, path_id: Uuid) -> Result<Option<Uuid>, ApiError> {
    sqlx::query_scalar("SELECT genre_id FROM style_paths WHERE id = $1")
        .bind(path_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)
}

async fn load_material(tx: &mut Tx<'_>, node_id: Uuid) -> Result<Material, ApiError> {
    let row = sqlx::query(
        "SELECT title_ru, body_md, artwork_ids, artist_ids, questions FROM path_nodes WHERE id = $1",
    )
    .bind(node_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    Ok(Material {
        title: row.try_get("title_ru").map_err(db)?,
        body: row.try_get("body_md").map_err(db)?,
        artwork_ids: row.try_get("artwork_ids").map_err(db)?,
        artist_ids: row.try_get("artist_ids").map_err(db)?,
        questions: row.try_get("questions").map_err(db)?,
    })
}

async fn load_artworks(tx: &mut Tx<'_>, ids: &[Uuid]) -> Result<Vec<Value>, ApiError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(
        "SELECT a.id, a.title_ru, a.year_start, a.year_end, a.rarity::text AS rarity, \
                a.license, a.source_url, ar.id AS artist_id, ar.name_ru AS artist, \
                g.id AS genre_id, g.slug AS genre_slug, g.name_ru AS genre_name, \
                src.museum_name AS museum, img.path \
         FROM artworks a \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN sources src ON src.id = a.source_id \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images \
            WHERE artwork_id = a.id AND role IN ('large', 'medium', 'thumb') \
            ORDER BY CASE role WHEN 'large' THEN 1 WHEN 'medium' THEN 2 ELSE 3 END \
            LIMIT 1 \
         ) img ON true \
         WHERE a.id = ANY($1)",
    )
    .bind(ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut by_id = Vec::new();
    for row in rows {
        let id: Uuid = row.try_get("id").map_err(db)?;
        let path: Option<String> = row.try_get("path").map_err(db)?;
        by_id.push((
            id,
            json!({
                "id": id,
                "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
                "artist": row.try_get::<Option<String>, _>("artist").map_err(db)?,
                "artist_id": row.try_get::<Option<Uuid>, _>("artist_id").map_err(db)?,
                "year": year_label(row.try_get("year_start").map_err(db)?, row.try_get("year_end").map_err(db)?),
                "image_url": path.map(|path| media_url(&path)),
                "rarity": row.try_get::<String, _>("rarity").map_err(db)?,
                "license": row.try_get::<Option<String>, _>("license").map_err(db)?,
                "source_url": row.try_get::<Option<String>, _>("source_url").map_err(db)?,
                "genre_id": row.try_get::<Option<Uuid>, _>("genre_id").map_err(db)?,
                "genre_slug": row.try_get::<Option<String>, _>("genre_slug").map_err(db)?,
                "genre_name": row.try_get::<Option<String>, _>("genre_name").map_err(db)?,
                "museum": row.try_get::<Option<String>, _>("museum").map_err(db)?,
            }),
        ));
    }
    let mut ordered = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some((_, value)) = by_id.iter().find(|(found, _)| found == id) {
            ordered.push(value.clone());
        }
    }
    Ok(ordered)
}

async fn load_artists(tx: &mut Tx<'_>, ids: &[Uuid]) -> Result<Vec<Value>, ApiError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query("SELECT id, name_ru FROM artists WHERE id = ANY($1)")
        .bind(ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
    let mut ordered = Vec::new();
    for id in ids {
        if let Some(row) = rows.iter().find(|row| row.try_get::<Uuid, _>("id").ok() == Some(*id)) {
            ordered.push(json!({
                "id": id,
                "name": row.try_get::<String, _>("name_ru").map_err(db)?,
            }));
        }
    }
    Ok(ordered)
}

async fn credit_lesson_row(
    tx: &mut Tx<'_>,
    state: &AppState,
    user_id: Uuid,
    path_id: Uuid,
    node_id: Uuid,
    current: Progress,
    idempotency_key: &str,
) -> Result<(Progress, i32, i32, i32, EnergyState), ApiError> {
    let energy = refresh_energy(tx, state, user_id).await?;
    let (xp, coins) = credit_lesson(current == Progress::Credited, &state.config.paths.lesson);
    let shards = if current == Progress::Credited {
        0
    } else {
        state.config.paths.lesson.shards
    };
    if current != Progress::Credited {
        sqlx::query(
            "INSERT INTO path_node_progress (user_id, node_id, state, idempotency_key, updated_at) \
             VALUES ($1, $2, 'credited', $3, now()) \
             ON CONFLICT (user_id, node_id) DO UPDATE SET \
               state = 'credited', idempotency_key = EXCLUDED.idempotency_key, updated_at = now()",
        )
        .bind(user_id)
        .bind(node_id)
        .bind(idempotency_key)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    }
    if xp > 0 {
        sqlx::query(
            "INSERT INTO path_xp (user_id, path_id, xp) VALUES ($1, $2, $3) \
             ON CONFLICT (user_id, path_id) DO UPDATE SET xp = path_xp.xp + EXCLUDED.xp",
        )
        .bind(user_id)
        .bind(path_id)
        .bind(xp as i32)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
        if let Some(genre_id) = path_genre(tx, path_id).await? {
            super::knowledge::award_knowledge(
                tx,
                user_id,
                genre_id,
                xp,
                &format!("knowledge:{idempotency_key}"),
            )
            .await?;
        }
    }
    if coins > 0 {
        post_ledger(
            tx,
            user_id,
            "coins",
            i64::from(coins),
            "path_lesson",
            &format!("path-lesson:{user_id}:{node_id}"),
            json!({"node_id": node_id}),
        )
        .await?;
    }
    if shards > 0 {
        post_ledger(
            tx,
            user_id,
            "shards",
            i64::from(shards),
            "path_lesson",
            &format!("path-lesson:{user_id}:{node_id}:shards"),
            json!({"node_id": node_id}),
        )
        .await?;
    }
    Ok((Progress::Credited, xp as i32, coins as i32, shards as i32, energy))
}

async fn grant_completion(
    tx: &mut Tx<'_>,
    state: &AppState,
    user_id: Uuid,
    path_id: Uuid,
    idempotency_key: &str,
) -> Result<Option<Value>, ApiError> {
    let done: bool = sqlx::query_scalar(
        "SELECT EXISTS ( \
           SELECT 1 FROM style_paths sp \
           WHERE sp.id = $2 \
             AND EXISTS (SELECT 1 FROM path_nodes n JOIN path_sections s ON s.id = n.section_id \
                         WHERE s.path_id = sp.id AND n.kind = 'exam') \
             AND NOT EXISTS ( \
               SELECT 1 FROM path_nodes n JOIN path_sections s ON s.id = n.section_id \
               WHERE s.path_id = sp.id AND n.kind = 'exam' \
                 AND NOT EXISTS ( \
                   SELECT 1 FROM path_node_progress p \
                   WHERE p.user_id = $1 AND p.node_id = n.id AND p.state = 'credited' \
                 ) \
             ) \
         )",
    )
    .bind(user_id)
    .bind(path_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    if !done {
        return Ok(None);
    }
    let sections: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM path_sections WHERE path_id = $1")
        .bind(path_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    let override_coins: Option<i32> =
        sqlx::query_scalar("SELECT completion_coins_override FROM style_paths WHERE id = $1")
            .bind(path_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(db)?;
    let (formula, shards) = heart_domain::completion_reward(sections.max(0) as u32, &state.config);
    let coins = match override_coins {
        Some(value) if value > 0 => (value as u32).clamp(
            state.config.paths.completion.coins_min,
            state.config.paths.completion.coins_max,
        ),
        _ => formula,
    };
    let key = format!("completion:{user_id}:{path_id}:{idempotency_key}");
    let inserted = sqlx::query(
        "INSERT INTO path_completion_claims (user_id, path_id, coins, shards, idempotency_key) \
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (user_id, path_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(path_id)
    .bind(coins as i32)
    .bind(shards as i32)
    .bind(&key)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    if inserted.rows_affected() == 0 {
        return Ok(None);
    }
    if coins > 0 {
        post_ledger(
            tx,
            user_id,
            "coins",
            i64::from(coins),
            "path_completion",
            &format!("completion:{user_id}:{path_id}:coins"),
            json!({"path_id": path_id}),
        )
        .await?;
    }
    if shards > 0 {
        post_ledger(
            tx,
            user_id,
            "shards",
            i64::from(shards),
            "path_completion",
            &format!("completion:{user_id}:{path_id}:shards"),
            json!({"path_id": path_id}),
        )
        .await?;
    }
    Ok(Some(json!({"coins": coins, "shards": shards})))
}

async fn load_xp(tx: &mut Tx<'_>, user_id: Uuid, path_id: Uuid) -> Result<i32, ApiError> {
    let xp: i32 = sqlx::query_scalar(
        "SELECT COALESCE((SELECT xp FROM path_xp WHERE user_id = $1 AND path_id = $2), 0)",
    )
    .bind(user_id)
    .bind(path_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    Ok(xp)
}

async fn load_rewards(tx: &mut Tx<'_>, user_id: Uuid, path_id: Uuid, xp: i32) -> Result<Vec<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT t.id, t.position, t.xp_required, t.kind, t.coins, t.shards, t.frame, t.title_ru, \
                (c.user_id IS NOT NULL) AS claimed \
         FROM path_reward_tiers t \
         LEFT JOIN path_reward_claims c ON c.tier_id = t.id AND c.user_id = $2 \
         WHERE t.path_id = $1 \
         ORDER BY t.position",
    )
    .bind(path_id)
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut rewards = Vec::new();
    for row in rows {
        let required: i32 = row.try_get("xp_required").map_err(db)?;
        rewards.push(json!({
            "id": row.try_get::<Uuid, _>("id").map_err(db)?,
            "position": row.try_get::<i32, _>("position").map_err(db)?,
            "xp_required": required,
            "kind": row.try_get::<String, _>("kind").map_err(db)?,
            "coins": row.try_get::<i32, _>("coins").map_err(db)?,
            "shards": row.try_get::<i32, _>("shards").map_err(db)?,
            "frame": row.try_get::<Option<String>, _>("frame").map_err(db)?,
            "title": row.try_get::<Option<String>, _>("title_ru").map_err(db)?,
            "reached": threshold_reached(xp.max(0) as u32, required.max(0) as u32),
            "claimed": row.try_get::<bool, _>("claimed").map_err(db)?,
        }));
    }
    Ok(rewards)
}

async fn load_tier(tx: &mut Tx<'_>, path_id: Uuid, tier_id: Uuid) -> Result<Tier, ApiError> {
    let row = sqlx::query(
        "SELECT id, kind, xp_required, coins, shards, frame, title_ru \
         FROM path_reward_tiers WHERE id = $1 AND path_id = $2",
    )
    .bind(tier_id)
    .bind(path_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    Ok(Tier {
        id: row.try_get("id").map_err(db)?,
        kind: row.try_get("kind").map_err(db)?,
        xp_required: row.try_get("xp_required").map_err(db)?,
        coins: row.try_get("coins").map_err(db)?,
        shards: row.try_get("shards").map_err(db)?,
        frame: row.try_get("frame").map_err(db)?,
        title: row.try_get("title_ru").map_err(db)?,
    })
}

async fn tier_claimed(tx: &mut Tx<'_>, user_id: Uuid, tier_id: Uuid) -> Result<bool, ApiError> {
    let claimed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM path_reward_claims WHERE user_id = $1 AND tier_id = $2)",
    )
    .bind(user_id)
    .bind(tier_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    Ok(claimed)
}

async fn insert_claim(tx: &mut Tx<'_>, user_id: Uuid, tier_id: Uuid, key: &str) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO path_reward_claims (user_id, tier_id, idempotency_key) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, tier_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(tier_id)
    .bind(key)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    Ok(())
}

async fn grant_tier(tx: &mut Tx<'_>, user_id: Uuid, tier: &Tier) -> Result<(), ApiError> {
    if tier.coins > 0 {
        post_ledger(
            tx,
            user_id,
            "coins",
            i64::from(tier.coins),
            "path_reward",
            &format!("path-reward:{user_id}:{}:coins", tier.id),
            json!({"kind": tier.kind}),
        )
        .await?;
    }
    if tier.shards > 0 {
        post_ledger(
            tx,
            user_id,
            "shards",
            i64::from(tier.shards),
            "path_reward",
            &format!("path-reward:{user_id}:{}:shards", tier.id),
            json!({"kind": tier.kind}),
        )
        .await?;
    }
    if tier.kind == "title" {
        if let Some(title) = tier.title.as_deref().filter(|title| !title.is_empty()) {
            sqlx::query("INSERT INTO profile_titles (user_id, title) VALUES ($1, $2) ON CONFLICT DO NOTHING")
                .bind(user_id)
                .bind(title)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
        }
    }
    if tier.kind == "frame" {
        if let Some(frame) = tier.frame.as_deref().filter(|frame| !frame.is_empty()) {
            sqlx::query("INSERT INTO profile_frames (user_id, frame) VALUES ($1, $2) ON CONFLICT DO NOTHING")
                .bind(user_id)
                .bind(frame)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
        }
    }
    Ok(())
}

fn claim_body(tier: &Tier, replayed: bool, pack: Value) -> Value {
    json!({
        "replayed": replayed,
        "kind": tier.kind,
        "coins": tier.coins,
        "shards": tier.shards,
        "title": tier.title,
        "frame": tier.frame,
        "pack": pack,
    })
}

fn pack_key(user_id: Uuid, tier_id: Uuid) -> String {
    format!("path-pack:{user_id}:{tier_id}")
}

async fn load_pack(tx: &mut Tx<'_>, key: &str) -> Result<Value, ApiError> {
    let value: Option<Value> = sqlx::query_scalar("SELECT result FROM pack_openings WHERE idempotency_key = $1")
        .bind(key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db)?;
    Ok(value.unwrap_or(Value::Null))
}

async fn trail_artwork(state: &AppState, path_id: Uuid) -> Result<Uuid, ApiError> {
    let from_path: Option<Uuid> = sqlx::query_scalar(
        "SELECT n.artwork_ids[1] FROM path_nodes n \
         JOIN path_sections s ON s.id = n.section_id \
         WHERE s.path_id = $1 AND cardinality(n.artwork_ids) > 0 \
         ORDER BY s.position DESC, n.position DESC LIMIT 1",
    )
    .bind(path_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?;
    if let Some(id) = from_path {
        return Ok(id);
    }
    let any: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM artworks WHERE published AND NOT hidden ORDER BY title_ru LIMIT 1",
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?;
    any.ok_or_else(|| ApiError::Conflict(json!({"error": "no_content", "message": "no published artworks"})))
}

fn public_questions(questions: &Value) -> Value {
    let Some(items) = questions.as_array() else {
        return json!([]);
    };
    json!(items
        .iter()
        .map(|item| {
            let options = item
                .get("options")
                .and_then(Value::as_array)
                .map(|options| {
                    options
                        .iter()
                        .map(|option| {
                            json!({
                                "id": option.get("id").and_then(Value::as_str).unwrap_or(""),
                                "label": option
                                    .get("label")
                                    .or_else(|| option.get("label_ru"))
                                    .and_then(Value::as_str)
                                    .unwrap_or(""),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            json!({
                "prompt": item
                    .get("prompt")
                    .or_else(|| item.get("prompt_ru"))
                    .and_then(Value::as_str)
                    .unwrap_or(""),
                "options": options,
            })
        })
        .collect::<Vec<_>>())
}

async fn refresh_energy(tx: &mut Tx<'_>, state: &AppState, user_id: Uuid) -> Result<EnergyState, ApiError> {
    let now = Utc::now().timestamp();
    let energy = engine::refreshed(load_energy(tx, user_id).await?, now, &state.config);
    save_energy(tx, user_id, energy).await?;
    Ok(energy)
}

fn energy_body(state: &AppState, energy: EnergyState) -> Value {
    let max = state.config.energy.max;
    let regen = i64::from(state.config.energy.regen_seconds.max(1));
    let now = Utc::now().timestamp();
    let next = if energy.amount >= max {
        0
    } else {
        let into = (now - energy.as_of).max(0) % regen;
        if into == 0 { regen } else { regen - into }
    };
    json!({
        "amount": energy.amount,
        "max": max,
        "next_in_seconds": next,
    })
}

fn locked(reason: LockReason) -> ApiError {
    ApiError::Conflict(json!({"error": "locked", "reason": reason.as_str()}))
}

fn theme(raw: &str) -> &'static str {
    match raw {
        "drift" => "drift",
        "grid" => "grid",
        _ => "curve",
    }
}

async fn sync_quests(tx: &mut Tx<'_>, state: &AppState) -> Result<Vec<QuestRow>, ApiError> {
    for (index, item) in state.config.quests.items.iter().enumerate() {
        sqlx::query(
            "INSERT INTO daily_quests (key, goal, coins, shards, sort_order, chest) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (key) DO UPDATE SET goal = EXCLUDED.goal, coins = EXCLUDED.coins, \
               shards = EXCLUDED.shards, sort_order = EXCLUDED.sort_order, chest = EXCLUDED.chest",
        )
        .bind(&item.key)
        .bind(item.goal.max(1) as i32)
        .bind(item.coins as i32)
        .bind(item.shards as i32)
        .bind(index as i32)
        .bind(item.chest)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    }
    let keys: Vec<String> = state.config.quests.items.iter().map(|item| item.key.clone()).collect();
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(
        "SELECT id, key, goal, coins, shards, chest FROM daily_quests WHERE key = ANY($1)",
    )
    .bind(&keys)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut quests = Vec::new();
    for key in keys {
        if let Some(row) = rows.iter().find(|row| row.try_get::<String, _>("key").ok().as_deref() == Some(key.as_str()))
        {
            quests.push(QuestRow {
                id: row.try_get("id").map_err(db)?,
                key: row.try_get("key").map_err(db)?,
                goal: row.try_get("goal").map_err(db)?,
                coins: row.try_get("coins").map_err(db)?,
                shards: row.try_get("shards").map_err(db)?,
                chest: row.try_get("chest").map_err(db)?,
            });
        }
    }
    Ok(quests)
}

async fn measure(tx: &mut Tx<'_>, user_id: Uuid, today: NaiveDate, quests: &[QuestRow]) -> Result<Vec<Measured>, ApiError> {
    let mut measured = Vec::with_capacity(quests.len());
    for quest in quests.iter().filter(|quest| !quest.chest) {
        let progress = activity(tx, user_id, today, &quest.key).await?;
        let claimed = quest_claimed(tx, user_id, quest.id, today).await?;
        measured.push(Measured {
            id: quest.id,
            key: quest.key.clone(),
            goal: quest.goal.max(1),
            coins: quest.coins,
            shards: quest.shards,
            chest: false,
            progress: progress.min(quest.goal.max(1)),
            claimed,
        });
    }
    let others = measured.len() as i32;
    let done = measured.iter().filter(|quest| quest.progress >= quest.goal).count() as i32;
    if let Some(chest) = quests.iter().find(|quest| quest.chest) {
        let claimed = quest_claimed(tx, user_id, chest.id, today).await?;
        measured.push(Measured {
            id: chest.id,
            key: chest.key.clone(),
            goal: others.max(1),
            coins: 0,
            shards: 0,
            chest: true,
            progress: done,
            claimed,
        });
    }
    Ok(measured)
}

async fn activity(tx: &mut Tx<'_>, user_id: Uuid, today: NaiveDate, key: &str) -> Result<i32, ApiError> {
    let count: i64 = match key {
        "daily_painting" => {
            let answers: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM question_log WHERE user_id = $1 AND answered_at IS NOT NULL \
                 AND (answered_at AT TIME ZONE 'UTC')::date = $2 \
                 AND mode IN ('daily_genre', 'daily_era', 'daily_region')",
            )
            .bind(user_id)
            .bind(today)
            .fetch_one(&mut **tx)
            .await
            .map_err(db)?;
            let claimed: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM ledger WHERE user_id = $1 AND idempotency_key = $2)",
            )
            .bind(user_id)
            .bind(format!("daily:{user_id}:{today}:coins"))
            .fetch_one(&mut **tx)
            .await
            .map_err(db)?;
            if answers > 0 || claimed { 1_i64 } else { 0_i64 }
        }
        "answer_five" => sqlx::query_scalar(
            "SELECT COUNT(*) FROM question_log WHERE user_id = $1 AND answered_at IS NOT NULL \
             AND (answered_at AT TIME ZONE 'UTC')::date = $2",
        )
        .bind(user_id)
        .bind(today)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?,
        "review_cards" => sqlx::query_scalar(
            "SELECT COUNT(*) FROM question_log WHERE user_id = $1 AND answered_at IS NOT NULL \
             AND (answered_at AT TIME ZONE 'UTC')::date = $2 \
             AND COALESCE(payload->>'repetition', 'false') = 'true'",
        )
        .bind(user_id)
        .bind(today)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?,
        "credit_node" => sqlx::query_scalar(
            "SELECT COUNT(*) FROM path_node_progress WHERE user_id = $1 AND state = 'credited' \
             AND (updated_at AT TIME ZONE 'UTC')::date = $2",
        )
        .bind(user_id)
        .bind(today)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?,
        "pass_test" => sqlx::query_scalar(
            "SELECT COUNT(*) FROM path_node_progress p \
             JOIN path_nodes n ON n.id = p.node_id \
             WHERE p.user_id = $1 AND n.kind = 'exam' AND p.state = 'credited' \
               AND (p.updated_at AT TIME ZONE 'UTC')::date = $2",
        )
        .bind(user_id)
        .bind(today)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?,
        _ => 0_i64,
    };
    Ok(i32::try_from(count).unwrap_or(i32::MAX).max(0))
}

async fn quest_claimed(tx: &mut Tx<'_>, user_id: Uuid, quest_id: Uuid, today: NaiveDate) -> Result<bool, ApiError> {
    let claimed: bool = sqlx::query_scalar(
        "SELECT COALESCE((SELECT claimed FROM daily_quest_progress \
          WHERE user_id = $1 AND quest_id = $2 AND day = $3), false)",
    )
    .bind(user_id)
    .bind(quest_id)
    .bind(today)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    Ok(claimed)
}

async fn store_progress(tx: &mut Tx<'_>, user_id: Uuid, today: NaiveDate, quests: &[Measured]) -> Result<(), ApiError> {
    for quest in quests {
        sqlx::query(
            "INSERT INTO daily_quest_progress (user_id, quest_id, day, progress, claimed) \
             VALUES ($1, $2, $3, $4, false) \
             ON CONFLICT (user_id, quest_id, day) DO UPDATE SET progress = EXCLUDED.progress",
        )
        .bind(user_id)
        .bind(quest.id)
        .bind(today)
        .bind(quest.progress)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    }
    Ok(())
}

async fn bump_streak(tx: &mut Tx<'_>, user_id: Uuid, today: NaiveDate) -> Result<(), ApiError> {
    let row = sqlx::query("SELECT streak_count, streak_last_date FROM profiles WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    let streak_count: i32 = row.try_get("streak_count").map_err(db)?;
    let last: Option<NaiveDate> = row.try_get("streak_last_date").map_err(db)?;
    if last == Some(today) {
        return Ok(());
    }
    let yesterday = today.checked_sub_signed(Duration::days(1));
    let streak = if last.is_some() && last == yesterday { streak_count + 1 } else { 1 };
    sqlx::query("UPDATE profiles SET streak_count = $2, streak_last_date = $3 WHERE user_id = $1")
        .bind(user_id)
        .bind(streak)
        .bind(today)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    Ok(())
}

async fn daily_artwork(tx: &mut Tx<'_>, today: NaiveDate) -> Result<Value, ApiError> {
    let row = sqlx::query(
        "SELECT a.id, a.title_ru, a.year_start, a.year_end, a.rarity::text AS rarity, \
                ar.name_ru AS artist, ar.id AS artist_id, g.slug AS genre_slug, g.name_ru AS genre_name, \
                src.museum_name AS museum, img.path \
         FROM daily_challenges dc \
         JOIN artworks a ON a.id = dc.artwork_id \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN sources src ON src.id = a.source_id \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images WHERE artwork_id = a.id AND role IN ('thumb', 'medium', 'large') \
            ORDER BY CASE role WHEN 'thumb' THEN 1 WHEN 'medium' THEN 2 ELSE 3 END LIMIT 1 \
         ) img ON true \
         WHERE dc.day = $1",
    )
    .bind(today)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Ok(Value::Null);
    };
    let path: Option<String> = row.try_get("path").map_err(db)?;
    Ok(json!({
        "id": row.try_get::<Uuid, _>("id").map_err(db)?,
        "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
        "artist": row.try_get::<Option<String>, _>("artist").map_err(db)?,
        "artist_id": row.try_get::<Option<Uuid>, _>("artist_id").map_err(db)?,
        "year": year_label(row.try_get("year_start").map_err(db)?, row.try_get("year_end").map_err(db)?),
        "image_url": path.map(|path| media_url(&path)),
        "rarity": row.try_get::<String, _>("rarity").map_err(db)?,
        "genre_slug": row.try_get::<Option<String>, _>("genre_slug").map_err(db)?,
        "genre_name": row.try_get::<Option<String>, _>("genre_name").map_err(db)?,
        "museum": row.try_get::<Option<String>, _>("museum").map_err(db)?,
    }))
}

fn quest_body(replayed: bool, coins: i32, shards: i32, pack: Value) -> Value {
    json!({
        "replayed": replayed,
        "coins": coins,
        "shards": shards,
        "pack": pack,
    })
}

pub async fn preview_node(state: &AppState, user_id: Uuid, node_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let energy = refresh_energy(&mut tx, state, user_id).await?;
    let placed = place_node(&mut tx, node_id).await?;
    ensure_style_open(&mut tx, user_id, placed.genre_id).await?;
    let graph = load_graph(&mut tx, placed.path_id, user_id).await?;
    let gate = node_gate(&graph, node_id).ok_or(ApiError::NotFound)?;
    let row = sqlx::query(
        "SELECT n.summary_ru, n.outcomes_ru, n.duration_min, n.energy_cost, n.pass_percent, n.tasks, n.lesson_format, \
                COALESCE(p.best_stars, 0) AS best_stars \
         FROM path_nodes n \
         LEFT JOIN path_node_progress p ON p.node_id = n.id AND p.user_id = $2 \
         WHERE n.id = $1",
    )
    .bind(node_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let economy = placed.kind.economy(&state.config.paths);
    let energy_cost: i32 = row.try_get("energy_cost").map_err(db)?;
    let cost = if placed.kind == NodeKind::Lesson { 0 } else { energy_cost.max(0) as u32 };
    let pass_percent: Option<i32> = row.try_get("pass_percent").map_err(db)?;
    let tasks: Value = row.try_get("tasks").map_err(db)?;
    let outcomes: Vec<String> = row.try_get("outcomes_ru").map_err(db)?;
    let summary: String = row.try_get("summary_ru").map_err(db)?;
    let duration: i32 = row.try_get("duration_min").map_err(db)?;
    let best_stars: i32 = row.try_get("best_stars").map_err(db)?;
    let lesson_format: Option<String> = row.try_get("lesson_format").map_err(db)?;
    let (unlock_count, artists, rarities) = unlock_preview(&mut tx, node_id).await?;
    let next = next_label(&graph, node_id);
    let lock_label = lock_text(&graph, node_id, gate.lock);
    let mode = if placed.kind == NodeKind::Lesson {
        "lesson"
    } else if energy.amount >= cost {
        "ranked"
    } else {
        "training"
    };
    tx.commit().await.map_err(db)?;
    Ok(json!({
        "id": node_id,
        "path_slug": placed.slug,
        "path_title": placed.path_title,
        "section_position": placed.section_position,
        "section_title": placed.section_title,
        "position": placed.position,
        "kind": placed.kind.as_str(),
        "lesson_format": lesson_format,
        "title": node_title(&graph, node_id).unwrap_or_default(),
        "summary": summary,
        "outcomes": outcomes,
        "tasks": task_outline(&tasks, placed.kind),
        "duration_min": duration,
        "status": gate.status.as_str(),
        "lock_reason": gate.lock.map(LockReason::as_str),
        "lock_label": lock_label,
        "energy_cost": cost,
        "pass_percent": pass_percent.unwrap_or(economy.pass_percent as i32),
        "xp": economy.xp,
        "coins": economy.coins,
        "shards": economy.shards,
        "best_stars": best_stars,
        "unlock_count": unlock_count,
        "artists": artists,
        "rarities": rarities,
        "next_label": next,
        "energy": energy_body(state, energy),
        "mode": mode,
    }))
}

pub async fn start_attempt(
    state: &AppState,
    user_id: Uuid,
    node_id: Uuid,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    if let Some(saved) = load_receipt(&mut tx, user_id, idempotency_key).await? {
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    let placed = place_node(&mut tx, node_id).await?;
    ensure_style_open(&mut tx, user_id, placed.genre_id).await?;
    if placed.kind == NodeKind::Lesson {
        return Err(ApiError::bad("lessons are completed, not attempted"));
    }
    let graph = load_graph(&mut tx, placed.path_id, user_id).await?;
    let gate = node_gate(&graph, node_id).ok_or(ApiError::NotFound)?;
    if gate.status == NodeStatus::Locked {
        return Err(locked(gate.lock.unwrap_or(LockReason::Previous)));
    }
    if let Some(open) = open_attempt(&mut tx, user_id, node_id).await? {
        let body = attempt_body(state, &open.0, &open.1, &open.2, open.3);
        save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
        tx.commit().await.map_err(db)?;
        return Ok(body);
    }
    let cost = energy_cost_of(&mut tx, node_id, placed.kind, &state.config.paths).await?;
    let now = Utc::now().timestamp();
    let refreshed = engine::refreshed(load_energy(&mut tx, user_id).await?, now, &state.config);
    let mode = attempt_mode(refreshed.amount, cost);
    let spent = if mode == AttemptMode::Ranked { cost } else { 0 };
    let energy = if spent > 0 {
        engine::spend_cost(refreshed, now, spent, &state.config).state()
    } else {
        refreshed
    };
    save_energy(&mut tx, user_id, energy).await?;
    let attempt_id = Uuid::new_v4();
    let payload = super::path_tasks::build_payload(&mut tx, node_id, attempt_id).await?;
    sqlx::query(
        "INSERT INTO path_attempts (id, user_id, node_id, mode, energy_spent, payload, idempotency_key) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(attempt_id)
    .bind(user_id)
    .bind(node_id)
    .bind(mode.as_str())
    .bind(spent as i32)
    .bind(&payload)
    .bind(idempotency_key)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let body = attempt_body(state, &attempt_id, mode.as_str(), &payload, energy);
    save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
    tx.commit().await.map_err(db)?;
    Ok(body)
}

pub async fn submit_attempt(
    state: &AppState,
    user_id: Uuid,
    attempt_id: Uuid,
    answers: &[(String, String, Option<u32>)],
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    if let Some(saved) = load_receipt(&mut tx, user_id, idempotency_key).await? {
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    let row = sqlx::query(
        "SELECT node_id, mode, payload, finished_at FROM path_attempts WHERE id = $1 AND user_id = $2",
    )
    .bind(attempt_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let node_id: Uuid = row.try_get("node_id").map_err(db)?;
    let mode = AttemptMode::parse(&row.try_get::<String, _>("mode").map_err(db)?);
    let payload: Value = row.try_get("payload").map_err(db)?;
    let finished: Option<chrono::DateTime<Utc>> = row.try_get("finished_at").map_err(db)?;
    if finished.is_some() {
        return Err(ApiError::Conflict(json!({"error": "finished"})));
    }
    let placed = place_node(&mut tx, node_id).await?;
    ensure_style_open(&mut tx, user_id, placed.genre_id).await?;
    let given: Vec<super::path_tasks::GivenAnswer> = answers
        .iter()
        .map(|(id, value, stage)| super::path_tasks::GivenAnswer {
            id: id.clone(),
            value: value.clone(),
            stage: *stage,
        })
        .collect();
    let (earned, total, results) = super::path_tasks::grade_payload(&payload, &given);
    let pass_percent = energy_pass(&mut tx, node_id, placed.kind, &state.config.paths).await?.1;
    let grade = grade_attempt(earned, total, pass_percent);
    let graph = load_graph(&mut tx, placed.path_id, user_id).await?;
    let current = progress_of(&graph, node_id);
    let ranked_pass = mode == AttemptMode::Ranked && grade.passed;
    let mut xp_gained = 0_i32;
    let mut coins_gained = 0_i32;
    let mut shards_gained = 0_i32;
    let mut node_shards = 0_i32;
    let mut unlocked = Vec::new();
    if ranked_pass && current != Progress::Credited {
        let economy = placed.kind.economy(&state.config.paths);
        xp_gained = economy.xp as i32;
        coins_gained = economy.coins as i32;
        node_shards = economy.shards as i32;
        mark_credited(&mut tx, user_id, node_id, idempotency_key).await?;
        if xp_gained > 0 {
            sqlx::query(
                "INSERT INTO path_xp (user_id, path_id, xp) VALUES ($1, $2, $3) \
                 ON CONFLICT (user_id, path_id) DO UPDATE SET xp = path_xp.xp + EXCLUDED.xp",
            )
            .bind(user_id)
            .bind(placed.path_id)
            .bind(xp_gained)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            if let Some(genre_id) = placed.genre_id {
                super::knowledge::award_knowledge(
                    &mut tx,
                    user_id,
                    genre_id,
                    xp_gained as u32,
                    &format!("knowledge:{idempotency_key}"),
                )
                .await?;
            }
        }
        if coins_gained > 0 {
            post_ledger(
                &mut tx,
                user_id,
                "coins",
                i64::from(coins_gained),
                "path_attempt",
                &format!("path-attempt:{user_id}:{node_id}"),
                json!({"node_id": node_id}),
            )
            .await?;
        }
        if node_shards > 0 {
            post_ledger(
                &mut tx,
                user_id,
                "shards",
                i64::from(node_shards),
                "path_attempt",
                &format!("path-attempt:{user_id}:{node_id}:shards"),
                json!({"node_id": node_id}),
            )
            .await?;
        }
        unlocked = artwork_grants(&mut tx, if placed.kind == NodeKind::Exam { "exam" } else { "node" }, Some(node_id), None, None).await?;
        if placed.kind == NodeKind::Exam {
            let extra = wave_extras(&mut tx, user_id, placed.path_id, node_id).await?;
            unlocked.extend(extra);
            let count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM unlock_grants WHERE node_id = $1 AND source_kind = 'exam'",
            )
            .bind(node_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
            let min = state.config.unlocks.exam_min as i64;
            if count < min {
                let shards = (min - count) as u32 * state.config.unlocks.shortage_shards_per_work;
                if shards > 0 {
                    shards_gained = shards as i32;
                    post_ledger(
                        &mut tx,
                        user_id,
                        "shards",
                        i64::from(shards),
                        "path_shortage",
                        &format!("path-shortage:{user_id}:{node_id}"),
                        json!({"node_id": node_id, "missing": min - count}),
                    )
                    .await?;
                }
            }
        }
    }
    if mode == AttemptMode::Ranked {
        sqlx::query(
            "UPDATE path_node_progress SET best_stars = GREATEST(best_stars, $3) \
             WHERE user_id = $1 AND node_id = $2",
        )
        .bind(user_id)
        .bind(node_id)
        .bind(i32::from(grade.stars))
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    }
    sqlx::query(
        "UPDATE path_attempts SET score = $2, stars = $3, passed = $4, finished_at = now() WHERE id = $1",
    )
    .bind(attempt_id)
    .bind(grade.percent as i32)
    .bind(i32::from(grade.stars))
    .bind(grade.passed)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let energy = refresh_energy(&mut tx, state, user_id).await?;
    let xp = load_xp(&mut tx, user_id, placed.path_id).await?;
    let progress = if ranked_pass || current == Progress::Credited {
        Progress::Credited
    } else {
        current
    };
    let completion = if ranked_pass && placed.kind == NodeKind::Exam {
        grant_completion(&mut tx, state, user_id, placed.path_id, idempotency_key).await?
    } else {
        None
    };
    let mut body = json!({
        "attempt_id": attempt_id,
        "mode": mode.as_str(),
        "percent": grade.percent,
        "stars": grade.stars,
        "passed": grade.passed,
        "status": progress.as_str().unwrap_or("open"),
        "xp_gained": xp_gained,
        "coins_gained": coins_gained,
        "shards_gained": node_shards,
        "shortage_shards": shards_gained,
        "xp": xp,
        "energy": energy_body(state, energy),
        "practice": mode == AttemptMode::Training,
        "results": results,
        "unlocked": unlocked,
        "unlocked_total": unlocked.len(),
    });
    if let Some(completion) = completion {
        body["completion"] = completion;
    }
    save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
    tx.commit().await.map_err(db)?;
    Ok(body)
}

fn attempt_body(state: &AppState, id: &Uuid, mode: &str, payload: &Value, energy: EnergyState) -> Value {
    json!({
        "attempt_id": id,
        "mode": mode,
        "energy": energy_body(state, energy),
        "tasks": super::path_tasks::public_tasks(payload),
    })
}

async fn open_attempt(tx: &mut Tx<'_>, user_id: Uuid, node_id: Uuid) -> Result<Option<(Uuid, String, Value, EnergyState)>, ApiError> {
    let row = sqlx::query(
        "SELECT id, mode, payload FROM path_attempts \
         WHERE user_id = $1 AND node_id = $2 AND finished_at IS NULL \
         ORDER BY started_at DESC LIMIT 1",
    )
    .bind(user_id)
    .bind(node_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let energy = load_energy(tx, user_id).await?;
    Ok(Some((
        row.try_get("id").map_err(db)?,
        row.try_get("mode").map_err(db)?,
        row.try_get("payload").map_err(db)?,
        energy,
    )))
}

async fn energy_cost_of(
    tx: &mut Tx<'_>,
    node_id: Uuid,
    kind: NodeKind,
    cfg: &heart_domain::config::PathCfg,
) -> Result<u32, ApiError> {
    Ok(energy_pass(tx, node_id, kind, cfg).await?.0)
}

async fn energy_pass(
    tx: &mut Tx<'_>,
    node_id: Uuid,
    kind: NodeKind,
    cfg: &heart_domain::config::PathCfg,
) -> Result<(u32, u32), ApiError> {
    let row = sqlx::query("SELECT energy_cost, pass_percent FROM path_nodes WHERE id = $1")
        .bind(node_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    let energy_cost: i32 = row.try_get("energy_cost").map_err(db)?;
    let pass_percent: Option<i32> = row.try_get("pass_percent").map_err(db)?;
    let economy = kind.economy(cfg);
    let cost = if kind == NodeKind::Lesson {
        0
    } else if energy_cost > 0 {
        energy_cost as u32
    } else {
        economy.energy
    };
    let pass = pass_percent.map(|value| value.max(0) as u32).filter(|value| *value > 0).unwrap_or(economy.pass_percent);
    Ok((cost, pass))
}

async fn mark_credited(tx: &mut Tx<'_>, user_id: Uuid, node_id: Uuid, key: &str) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO path_node_progress (user_id, node_id, state, idempotency_key, updated_at, best_stars) \
         VALUES ($1, $2, 'credited', $3, now(), 0) \
         ON CONFLICT (user_id, node_id) DO UPDATE SET state = 'credited', updated_at = now()",
    )
    .bind(user_id)
    .bind(node_id)
    .bind(key)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    Ok(())
}

async fn artwork_grants(
    tx: &mut Tx<'_>,
    source: &str,
    node_id: Option<Uuid>,
    path_id: Option<Uuid>,
    milestone: Option<i32>,
) -> Result<Vec<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT a.id, a.title_ru, a.rarity::text AS rarity, img.path \
         FROM unlock_grants g \
         JOIN artworks a ON a.id = g.artwork_id \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images WHERE artwork_id = a.id AND role IN ('thumb', 'medium', 'large') \
            ORDER BY CASE role WHEN 'thumb' THEN 1 WHEN 'medium' THEN 2 ELSE 3 END LIMIT 1 \
         ) img ON true \
         WHERE g.source_kind = $1 \
           AND ($2::uuid IS NULL OR g.node_id = $2) \
           AND ($3::uuid IS NULL OR g.path_id = $3) \
           AND ($4::int IS NULL OR g.milestone = $4) \
         ORDER BY a.title_ru",
    )
    .bind(source)
    .bind(node_id)
    .bind(path_id)
    .bind(milestone)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut out = Vec::new();
    for row in rows {
        let id: Uuid = row.try_get("id").map_err(db)?;
        let path: Option<String> = row.try_get("path").map_err(db)?;
        out.push(json!({
            "id": id,
            "title": row.try_get::<String, _>("title_ru").map_err(db)?,
            "image_url": path.map(|path| media_url(&path)),
            "rarity": row.try_get::<String, _>("rarity").map_err(db)?,
        }));
    }
    Ok(out)
}

async fn wave_extras(tx: &mut Tx<'_>, user_id: Uuid, path_id: Uuid, node_id: Uuid) -> Result<Vec<Value>, ApiError> {
    let mut extra = Vec::new();
    let open_exams: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM path_nodes n \
         JOIN path_sections s ON s.id = n.section_id \
         WHERE s.path_id = $1 AND n.kind = 'exam' \
           AND NOT EXISTS ( \
             SELECT 1 FROM path_node_progress p \
             WHERE p.node_id = n.id AND p.user_id = $2 AND p.state = 'credited' \
           )",
    )
    .bind(path_id)
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    if open_exams == 0 {
        extra.extend(artwork_grants(tx, "path_final", None, Some(path_id), None).await?);
    }
    let exams: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM path_node_progress p \
         JOIN path_nodes n ON n.id = p.node_id \
         WHERE p.user_id = $1 AND p.state = 'credited' AND n.kind = 'exam'",
    )
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    let before = exams.saturating_sub(1);
    let rows = sqlx::query(
        "SELECT DISTINCT milestone FROM unlock_grants \
         WHERE source_kind = 'milestone' AND milestone IS NOT NULL AND milestone > $1 AND milestone <= $2",
    )
    .bind(before as i32)
    .bind(exams as i32)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    for row in rows {
        let mark: i32 = row.try_get("milestone").map_err(db)?;
        extra.extend(artwork_grants(tx, "milestone", None, None, Some(mark)).await?);
    }
    let _ = node_id;
    Ok(extra)
}

async fn unlock_preview(tx: &mut Tx<'_>, node_id: Uuid) -> Result<(i64, Vec<String>, Value), ApiError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM unlock_grants WHERE node_id = $1")
        .bind(node_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    let artists = sqlx::query(
        "SELECT ar.name_ru, COUNT(*) AS n \
         FROM unlock_grants g \
         JOIN artworks a ON a.id = g.artwork_id \
         JOIN artists ar ON ar.id = a.artist_id \
         WHERE g.node_id = $1 \
         GROUP BY ar.name_ru ORDER BY n DESC, ar.name_ru LIMIT 6",
    )
    .bind(node_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut names = Vec::new();
    for row in artists {
        names.push(row.try_get::<String, _>("name_ru").map_err(db)?);
    }
    let rarities = sqlx::query(
        "SELECT a.rarity::text AS rarity, COUNT(*) AS n \
         FROM unlock_grants g JOIN artworks a ON a.id = g.artwork_id \
         WHERE g.node_id = $1 GROUP BY a.rarity ORDER BY a.rarity",
    )
    .bind(node_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut rarity_json = Vec::new();
    for row in rarities {
        rarity_json.push(json!({
            "rarity": row.try_get::<String, _>("rarity").map_err(db)?,
            "count": row.try_get::<i64, _>("n").map_err(db)?,
        }));
    }
    Ok((count, names, json!(rarity_json)))
}

fn task_outline(tasks: &Value, kind: NodeKind) -> Value {
    let mut items = Vec::new();
    let mut total = 0_i64;
    if let Some(list) = tasks.as_array() {
        for task in list {
            let task_type = task.get("type").and_then(Value::as_str).unwrap_or("");
            if task_type.is_empty() {
                continue;
            }
            let count = task.get("count").and_then(Value::as_i64).unwrap_or(1).clamp(1, 8);
            total += count;
            items.push(json!({"type": task_type, "count": count}));
        }
    }
    if items.is_empty() && kind != NodeKind::Lesson {
        total = if kind == NodeKind::Exam { 12 } else { 6 };
    }
    json!({"items": items, "count": total})
}

fn node_title(sections: &[SectionBuild], node_id: Uuid) -> Option<String> {
    sections.iter().flat_map(|section| section.nodes.iter()).find(|node| node.id == node_id).map(|node| node.title.clone())
}

fn next_label(sections: &[SectionBuild], node_id: Uuid) -> Option<String> {
    let flat: Vec<&GraphNode> = sections.iter().flat_map(|section| section.nodes.iter()).collect();
    let index = flat.iter().position(|node| node.id == node_id)?;
    flat.get(index + 1).map(|node| node.title.clone())
}

fn lock_text(sections: &[SectionBuild], node_id: Uuid, reason: Option<LockReason>) -> Option<String> {
    let Some(reason) = reason else {
        return None;
    };
    if reason == LockReason::Section {
        return Some("Итоговый тест предыдущего раздела".to_string());
    }
    let flat: Vec<&GraphNode> = sections.iter().flat_map(|section| section.nodes.iter()).collect();
    let index = flat.iter().position(|node| node.id == node_id).unwrap_or(0);
    if index == 0 {
        return Some("Пройдите предыдущую точку".to_string());
    }
    Some(format!("Пройдите «{}»", flat[index - 1].title))
}
