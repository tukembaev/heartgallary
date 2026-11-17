//! Runs the catalog allocator and writes only the new baskets.

use std::collections::BTreeMap;

use chrono::Utc;
use heart_domain::paths::NodeKind;
use heart_domain::unlocks::{allocate, AllocInput, GrantIn, NodeIn, PathIn, SectionIn, SourceKind, WorkIn};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::{load_receipt, lock_user, save_receipt, Tx};
use crate::error::{db, ApiError};
use crate::state::AppState;

pub async fn allocate_unlocks(
    state: &AppState,
    user_id: Uuid,
    dry_run: bool,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    if !dry_run {
        lock_user(&mut tx, user_id).await?;
        if let Some(saved) = load_receipt(&mut tx, user_id, idempotency_key).await? {
            tx.commit().await.map_err(db)?;
            return Ok(saved);
        }
    }
    let works = load_works(&mut tx).await?;
    let paths = load_paths(&mut tx).await?;
    let existing = load_grants(&mut tx).await?;
    let output = allocate(&AllocInput {
        works: &works,
        paths: &paths,
        existing: &existing,
        cfg: &state.config.unlocks,
    });
    let version = Utc::now().timestamp();
    if !dry_run {
        for grant in &output.grants {
            let Ok(artwork_id) = Uuid::parse_str(&grant.artwork_id) else {
                continue;
            };
            let node_id = grant.node_id.as_deref().and_then(|raw| Uuid::parse_str(raw).ok());
            let path_id = grant.path_id.as_deref().and_then(|raw| Uuid::parse_str(raw).ok());
            sqlx::query(
                "INSERT INTO unlock_grants (artwork_id, source_kind, node_id, path_id, milestone, catalog_version) \
                 VALUES ($1, $2, $3, $4, $5, $6) \
                 ON CONFLICT (artwork_id) DO NOTHING",
            )
            .bind(artwork_id)
            .bind(grant.source.as_str())
            .bind(node_id)
            .bind(path_id)
            .bind(grant.milestone.map(|value| value as i32))
            .bind(version)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
    }
    let mut by_source: BTreeMap<&str, usize> = BTreeMap::new();
    for grant in &output.grants {
        *by_source.entry(grant.source.as_str()).or_default() += 1;
    }
    let paths_json: Vec<Value> = output
        .paths
        .iter()
        .map(|report| {
            json!({
                "path_id": report.path_id,
                "path_final": report.path_final,
                "shortage": report.shortage,
                "compensation_shards": report.compensation_shards,
                "imbalance": report.imbalance,
                "warnings": report.warnings,
            })
        })
        .collect();
    let body = json!({
        "dry_run": dry_run,
        "new_grants": output.grants.len(),
        "by_source": by_source,
        "milestone_works": output.milestone_works,
        "warnings": output.warnings,
        "paths": paths_json,
    });
    if dry_run {
        tx.rollback().await.map_err(db)?;
    } else {
        save_receipt(&mut tx, user_id, idempotency_key, &body).await?;
        tx.commit().await.map_err(db)?;
    }
    Ok(body)
}

async fn load_works(tx: &mut Tx<'_>) -> Result<Vec<WorkIn>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, genre_id, artist_id, year_start, rarity::text AS rarity \
         FROM artworks WHERE published AND NOT hidden ORDER BY id",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut works = Vec::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = row.try_get("id").map_err(db)?;
        let genre_id: Option<Uuid> = row.try_get("genre_id").map_err(db)?;
        let artist_id: Option<Uuid> = row.try_get("artist_id").map_err(db)?;
        works.push(WorkIn {
            id: id.to_string(),
            genre_id: genre_id.map(|id| id.to_string()).unwrap_or_default(),
            artist_id: artist_id.map(|id| id.to_string()).unwrap_or_default(),
            year: row.try_get::<Option<i32>, _>("year_start").map_err(db)?.unwrap_or(0),
            rarity: row.try_get("rarity").map_err(db)?,
        });
    }
    Ok(works)
}

async fn load_paths(tx: &mut Tx<'_>) -> Result<Vec<PathIn>, ApiError> {
    let rows = sqlx::query(
        "SELECT sp.id AS path_id, sp.genre_id, s.id AS section_id, \
                n.id AS node_id, n.kind, n.artwork_ids \
         FROM style_paths sp \
         JOIN path_sections s ON s.path_id = sp.id \
         LEFT JOIN path_nodes n ON n.section_id = s.id \
         ORDER BY sp.id, s.position, n.position NULLS LAST",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut paths: Vec<PathIn> = Vec::new();
    let mut path_ids: Vec<Uuid> = Vec::new();
    let mut section_ids: Vec<Vec<Uuid>> = Vec::new();
    for row in rows {
        let path_id: Uuid = row.try_get("path_id").map_err(db)?;
        if path_ids.last().copied() != Some(path_id) {
            let genre_id: Option<Uuid> = row.try_get("genre_id").map_err(db)?;
            path_ids.push(path_id);
            section_ids.push(Vec::new());
            paths.push(PathIn {
                id: path_id.to_string(),
                genre_id: genre_id.map(|id| id.to_string()).unwrap_or_default(),
                sections: Vec::new(),
            });
        }
        let section_id: Uuid = row.try_get("section_id").map_err(db)?;
        let path_index = paths.len() - 1;
        let known = section_ids[path_index].last().copied();
        if known != Some(section_id) {
            section_ids[path_index].push(section_id);
            paths[path_index].sections.push(SectionIn { nodes: Vec::new() });
        }
        let node_id: Option<Uuid> = row.try_get("node_id").map_err(db)?;
        if let Some(node_id) = node_id {
            let kind: String = row.try_get("kind").map_err(db)?;
            let artwork_ids: Vec<Uuid> = row.try_get("artwork_ids").map_err(db)?;
            if let Some(section) = paths[path_index].sections.last_mut() {
                section.nodes.push(NodeIn {
                    id: node_id.to_string(),
                    kind: NodeKind::parse(&kind),
                    artwork_ids: artwork_ids.into_iter().map(|id| id.to_string()).collect(),
                });
            }
        }
    }
    paths.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(paths)
}

async fn load_grants(tx: &mut Tx<'_>) -> Result<Vec<GrantIn>, ApiError> {
    let rows = sqlx::query("SELECT artwork_id, source_kind, node_id, path_id, milestone FROM unlock_grants")
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
    let mut grants = Vec::new();
    for row in rows {
        let artwork_id: Uuid = row.try_get("artwork_id").map_err(db)?;
        let source: String = row.try_get("source_kind").map_err(db)?;
        let Some(source) = SourceKind::parse(&source) else {
            continue;
        };
        let node_id: Option<Uuid> = row.try_get("node_id").map_err(db)?;
        let path_id: Option<Uuid> = row.try_get("path_id").map_err(db)?;
        let milestone: Option<i32> = row.try_get("milestone").map_err(db)?;
        grants.push(GrantIn {
            artwork_id: artwork_id.to_string(),
            source,
            node_id: node_id.map(|id| id.to_string()),
            path_id: path_id.map(|id| id.to_string()),
            milestone: milestone.and_then(|value| u32::try_from(value).ok()),
        });
    }
    Ok(grants)
}
