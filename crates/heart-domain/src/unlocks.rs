//! Assigns each catalog work to one unlock basket.
//!
//! Already assigned works stay where they are. New works fill baskets that are
//! still short of their target. The result is a pure function of the input:
//! the same catalog, path, and grants always produce the same new grants.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::UnlockCfg;
use crate::paths::{validate_section, NodeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceKind {
    Baseline,
    Node,
    Exam,
    PathFinal,
    Milestone,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Node => "node",
            Self::Exam => "exam",
            Self::PathFinal => "path_final",
            Self::Milestone => "milestone",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "baseline" => Some(Self::Baseline),
            "node" => Some(Self::Node),
            "exam" => Some(Self::Exam),
            "path_final" => Some(Self::PathFinal),
            "milestone" => Some(Self::Milestone),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkIn {
    pub id: String,
    pub genre_id: String,
    pub artist_id: String,
    pub year: i32,
    pub rarity: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeIn {
    pub id: String,
    pub kind: NodeKind,
    pub artwork_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionIn {
    pub nodes: Vec<NodeIn>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathIn {
    pub id: String,
    pub genre_id: String,
    pub sections: Vec<SectionIn>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantIn {
    pub artwork_id: String,
    pub source: SourceKind,
    pub node_id: Option<String>,
    pub path_id: Option<String>,
    pub milestone: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantOut {
    pub artwork_id: String,
    pub source: SourceKind,
    pub node_id: Option<String>,
    pub path_id: Option<String>,
    pub milestone: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathReport {
    pub path_id: String,
    pub path_final: u32,
    pub shortage: u32,
    pub compensation_shards: u32,
    pub imbalance: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocOutput {
    pub grants: Vec<GrantOut>,
    pub paths: Vec<PathReport>,
    pub milestone_works: u32,
    pub warnings: Vec<String>,
}

pub struct AllocInput<'a> {
    pub works: &'a [WorkIn],
    pub paths: &'a [PathIn],
    pub existing: &'a [GrantIn],
    pub cfg: &'a UnlockCfg,
}

pub fn allocate(input: &AllocInput<'_>) -> AllocOutput {
    let mut taken: BTreeSet<String> = input.existing.iter().map(|grant| grant.artwork_id.clone()).collect();
    let mut grants = Vec::new();
    let mut by_genre: BTreeMap<String, Vec<&WorkIn>> = BTreeMap::new();
    for work in input.works {
        by_genre.entry(work.genre_id.clone()).or_default().push(work);
    }
    for list in by_genre.values_mut() {
        list.sort_by(|left, right| left.id.cmp(&right.id));
    }

    let mut path_genres = BTreeSet::new();
    let mut reports = Vec::new();
    let mut warnings = Vec::new();
    for path in input.paths {
        if path.genre_id.is_empty() {
            warnings.push(format!("{}: у пути нет жанра", path.id));
            continue;
        }
        path_genres.insert(path.genre_id.clone());
        let pool = by_genre.get(&path.genre_id).map(Vec::as_slice).unwrap_or(&[]);
        let report = allocate_path(path, pool, input.existing, input.cfg, &mut taken, &mut grants);
        warnings.extend(report.warnings.iter().cloned());
        reports.push(report);
    }

    let milestone_works = allocate_milestones(input, &path_genres, &mut taken, &mut grants);
    if milestone_works > 0 {
        warnings.push(format!(
            "жанры без пути: {milestone_works} работ в корзине milestone"
        ));
    }

    AllocOutput {
        grants,
        paths: reports,
        milestone_works,
        warnings,
    }
}

fn allocate_path(
    path: &PathIn,
    pool: &[&WorkIn],
    existing: &[GrantIn],
    cfg: &UnlockCfg,
    taken: &mut BTreeSet<String>,
    grants: &mut Vec<GrantOut>,
) -> PathReport {
    let mut warnings = Vec::new();
    for (index, section) in path.sections.iter().enumerate() {
        let kinds: Vec<NodeKind> = section.nodes.iter().map(|node| node.kind).collect();
        if validate_section(&kinds).is_err() {
            warnings.push(format!(
                "{}: секция {} не по схеме урок, проверка, итоговый тест",
                path.id,
                index + 1
            ));
        }
    }

    let discussed: BTreeSet<&str> = path
        .sections
        .iter()
        .flat_map(|section| section.nodes.iter())
        .filter(|node| node.kind == NodeKind::Lesson)
        .flat_map(|node| node.artwork_ids.iter().map(String::as_str))
        .collect();

    let baseline_have = existing
        .iter()
        .filter(|grant| grant.source == SourceKind::Baseline && grant.path_id.as_deref() == Some(path.id.as_str()))
        .count() as u32;
    let baseline_need = cfg.baseline_per_genre.saturating_sub(baseline_have);
    if baseline_need > 0 {
        let mut candidates: Vec<&WorkIn> = pool
            .iter()
            .copied()
            .filter(|work| !taken.contains(&work.id))
            .collect();
        candidates.sort_by(|left, right| {
            let left_discussed = discussed.contains(left.id.as_str());
            let right_discussed = discussed.contains(right.id.as_str());
            left_discussed
                .cmp(&right_discussed)
                .then(left.id.cmp(&right.id))
        });
        for work in candidates.into_iter().take(baseline_need as usize) {
            push_grant(grants, taken, work.id.clone(), SourceKind::Baseline, None, Some(path.id.clone()), None);
        }
    }

    let lesson_max = cfg.lesson_max.max(cfg.lesson_min);
    for section in &path.sections {
        for node in &section.nodes {
            if node.kind != NodeKind::Lesson {
                continue;
            }
            let have = count_node(existing, &node.id, SourceKind::Node);
            let room = lesson_max.saturating_sub(have);
            if room == 0 {
                continue;
            }
            let mut added = 0_u32;
            for artwork_id in &node.artwork_ids {
                if added >= room {
                    break;
                }
                if taken.contains(artwork_id) {
                    continue;
                }
                if !pool.iter().any(|work| &work.id == artwork_id) {
                    continue;
                }
                push_grant(
                    grants,
                    taken,
                    artwork_id.clone(),
                    SourceKind::Node,
                    Some(node.id.clone()),
                    Some(path.id.clone()),
                    None,
                );
                added += 1;
            }
            if have + added < cfg.lesson_min {
                warnings.push(format!(
                    "{}: урок {} разбирает меньше {} работ",
                    path.id, node.id, cfg.lesson_min
                ));
            }
        }
    }

    let exams: Vec<&NodeIn> = path
        .sections
        .iter()
        .flat_map(|section| section.nodes.iter())
        .filter(|node| node.kind == NodeKind::Exam)
        .collect();
    let existing_counts: Vec<u32> = exams
        .iter()
        .map(|node| count_node(existing, &node.id, SourceKind::Exam))
        .collect();
    let existing_final = existing
        .iter()
        .filter(|grant| grant.source == SourceKind::PathFinal && grant.path_id.as_deref() == Some(path.id.as_str()))
        .count() as u32;
    let mut free: Vec<&WorkIn> = pool
        .iter()
        .copied()
        .filter(|work| !taken.contains(&work.id))
        .collect();
    free = thematic(&free);
    let wave_total = free.len() as u32 + existing_counts.iter().sum::<u32>() + existing_final;
    let (desired, _, _) = exam_quotas(
        wave_total,
        exams.len(),
        cfg.exam_growth,
        cfg.exam_min,
        cfg.exam_max.max(cfg.exam_min),
    );
    let mut cursor = 0_usize;
    for (index, node) in exams.iter().enumerate() {
        let want = desired.get(index).copied().unwrap_or(0);
        let add = want.saturating_sub(existing_counts.get(index).copied().unwrap_or(0));
        let end = (cursor + add as usize).min(free.len());
        for work in &free[cursor..end] {
            push_grant(
                grants,
                taken,
                work.id.clone(),
                SourceKind::Exam,
                Some(node.id.clone()),
                Some(path.id.clone()),
                None,
            );
        }
        cursor = end;
    }
    for work in &free[cursor..] {
        push_grant(
            grants,
            taken,
            work.id.clone(),
            SourceKind::PathFinal,
            None,
            Some(path.id.clone()),
            None,
        );
    }

    let mut shortage = 0_u32;
    for node in &exams {
        let placed = count_node(existing, &node.id, SourceKind::Exam)
            + grants
                .iter()
                .filter(|grant| grant.node_id.as_deref() == Some(node.id.as_str()) && grant.source == SourceKind::Exam)
                .count() as u32;
        if placed < cfg.exam_min {
            shortage = shortage.saturating_add(cfg.exam_min - placed);
        }
    }
    let path_final = existing_final
        + grants
            .iter()
            .filter(|grant| grant.source == SourceKind::PathFinal && grant.path_id.as_deref() == Some(path.id.as_str()))
            .count() as u32;
    if path_final > 0 {
        warnings.push(format!(
            "{}: ёмкость тестов кончилась, {} работ уйдут в «Хранилище стиля»",
            path.id, path_final
        ));
    }
    if shortage > 0 {
        warnings.push(format!(
            "{}: добавьте картины или сократите секции, нехватка {shortage}",
            path.id
        ));
    }
    let compensation = shortage.saturating_mul(cfg.shortage_shards_per_work);
    PathReport {
        path_id: path.id.clone(),
        path_final,
        shortage,
        compensation_shards: compensation,
        imbalance: path_final > 0 || shortage > 0,
        warnings,
    }
}

fn allocate_milestones(
    input: &AllocInput<'_>,
    path_genres: &BTreeSet<String>,
    taken: &mut BTreeSet<String>,
    grants: &mut Vec<GrantOut>,
) -> u32 {
    let mut free: Vec<&WorkIn> = input
        .works
        .iter()
        .filter(|work| !path_genres.contains(&work.genre_id) && !taken.contains(&work.id))
        .collect();
    free.sort_by(|left, right| left.id.cmp(&right.id));
    let every = input.cfg.milestone_every_exams.max(1);
    let size = input.cfg.milestone_size.max(1);
    let mut filled: BTreeMap<u32, u32> = BTreeMap::new();
    for grant in input.existing {
        if grant.source == SourceKind::Milestone {
            if let Some(mark) = grant.milestone {
                *filled.entry(mark).or_default() += 1;
            }
        }
    }
    let before = grants.len();
    let mut cursor = 0_usize;
    let mut step = 1_u32;
    while cursor < free.len() {
        let mark = step.saturating_mul(every);
        let have = filled.get(&mark).copied().unwrap_or(0);
        let room = size.saturating_sub(have);
        if room == 0 {
            step += 1;
            continue;
        }
        let end = (cursor + room as usize).min(free.len());
        for work in &free[cursor..end] {
            push_grant(grants, taken, work.id.clone(), SourceKind::Milestone, None, None, Some(mark));
        }
        cursor = end;
        step += 1;
    }
    (grants.len() - before) as u32
}

fn count_node(existing: &[GrantIn], node_id: &str, source: SourceKind) -> u32 {
    existing
        .iter()
        .filter(|grant| grant.source == source && grant.node_id.as_deref() == Some(node_id))
        .count() as u32
}

fn push_grant(
    grants: &mut Vec<GrantOut>,
    taken: &mut BTreeSet<String>,
    artwork_id: String,
    source: SourceKind,
    node_id: Option<String>,
    path_id: Option<String>,
    milestone: Option<u32>,
) {
    if !taken.insert(artwork_id.clone()) {
        return;
    }
    grants.push(GrantOut {
        artwork_id,
        source,
        node_id,
        path_id,
        milestone,
    });
}

fn thematic<'a>(works: &[&'a WorkIn]) -> Vec<&'a WorkIn> {
    let mut groups: BTreeMap<&str, Vec<&WorkIn>> = BTreeMap::new();
    for work in works {
        groups.entry(work.artist_id.as_str()).or_default().push(*work);
    }
    for group in groups.values_mut() {
        group.sort_by(|left, right| left.year.cmp(&right.year).then(left.id.cmp(&right.id)));
    }
    let mut keys: Vec<&str> = groups.keys().copied().collect();
    keys.sort_by(|left, right| {
        let left_len = groups.get(left).map(Vec::len).unwrap_or(0);
        let right_len = groups.get(right).map(Vec::len).unwrap_or(0);
        right_len.cmp(&left_len).then(left.cmp(right))
    });
    let mut out = Vec::with_capacity(works.len());
    for key in keys {
        if let Some(group) = groups.get(key) {
            out.extend(group.iter().copied());
        }
    }
    out
}

fn exam_quotas(total: u32, exams: usize, growth: f64, min_each: u32, max_each: u32) -> (Vec<u32>, u32, u32) {
    if exams == 0 {
        return (Vec::new(), total, 0);
    }
    let growth = if growth.is_finite() && growth >= 1.0 { growth } else { 1.0 };
    let max_each = max_each.max(1);
    let min_each = min_each.min(max_each);
    let weights: Vec<f64> = (0..exams).map(|index| growth.powi(index as i32)).collect();
    let floor_sum = (exams as u32).saturating_mul(min_each);
    let cap = (exams as u32).saturating_mul(max_each);
    if total < floor_sum {
        let quotas = proportional(total, &weights);
        let shortage = quotas.iter().map(|quota| min_each.saturating_sub(*quota)).sum();
        (quotas, 0, shortage)
    } else {
        let give = total.min(cap);
        let overflow = total - give;
        (fill_range(give, &weights, min_each, max_each), overflow, 0)
    }
}

fn fill_range(total: u32, weights: &[f64], min_each: u32, max_each: u32) -> Vec<u32> {
    let exams = weights.len();
    let mut out = vec![min_each; exams];
    let mut left = total.saturating_sub((exams as u32).saturating_mul(min_each));
    let extra = proportional(left, weights);
    for index in 0..exams {
        let room = max_each.saturating_sub(out[index]);
        let add = extra[index].min(room);
        out[index] += add;
        left = left.saturating_sub(add);
    }
    if left > 0 {
        for index in (0..exams).rev() {
            let room = max_each.saturating_sub(out[index]);
            let add = room.min(left);
            out[index] += add;
            left -= add;
            if left == 0 {
                break;
            }
        }
    }
    out
}

fn proportional(total: u32, weights: &[f64]) -> Vec<u32> {
    let count = weights.len();
    if count == 0 || total == 0 {
        return vec![0; count];
    }
    let sum: f64 = weights.iter().copied().filter(|weight| weight.is_finite() && *weight > 0.0).sum();
    if sum <= 0.0 {
        let mut out = vec![0; count];
        for index in 0..total as usize {
            out[index % count] += 1;
        }
        return out;
    }
    let raw: Vec<f64> = weights
        .iter()
        .map(|weight| {
            let weight = if weight.is_finite() && *weight > 0.0 { *weight } else { 0.0 };
            f64::from(total) * weight / sum
        })
        .collect();
    let mut floors: Vec<u32> = raw.iter().map(|value| value.floor().max(0.0) as u32).collect();
    let mut left = total.saturating_sub(floors.iter().sum());
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by(|&left_index, &right_index| {
        let left_frac = raw[left_index] - raw[left_index].floor();
        let right_frac = raw[right_index] - raw[right_index].floor();
        right_frac
            .partial_cmp(&left_frac)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(left_index.cmp(&right_index))
    });
    for index in order {
        if left == 0 {
            break;
        }
        floors[index] += 1;
        left -= 1;
    }
    floors
}
