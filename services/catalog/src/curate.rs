use std::collections::{HashMap, HashSet, VecDeque};

use crate::artists::{genre_order, genre_target};
use crate::model::{Artist, Artwork, Candidate};
use crate::util::{fold, year_phrase};

pub struct Selection {
    pub chosen: Vec<Candidate>,
    pub backups: Vec<Candidate>,
}

pub fn select(candidates: &[Candidate], artists: &[Artist]) -> Selection {
    let mut chosen = Vec::new();
    let mut used = HashSet::new();
    for genre in genre_order() {
        let target = genre_target(genre);
        let mut buckets: Vec<(usize, VecDeque<usize>)> = Vec::new();
        let mut grouped: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, c) in candidates.iter().enumerate() {
            if artists[c.artist_index].genre != *genre {
                continue;
            }
            grouped.entry(c.artist_index).or_default().push(i);
        }
        let mut aids: Vec<usize> = grouped.keys().copied().collect();
        aids.sort_unstable();
        for aid in aids {
            let mut idxs = grouped.remove(&aid).unwrap_or_default();
            idxs.sort_by(|&a, &b| cmp_candidate(&candidates[a], &candidates[b]));
            buckets.push((aid, idxs.into()));
        }
        for (aid, bucket) in buckets.iter_mut() {
            let need = artists[*aid].min_works as usize;
            while genre_count(&chosen, artists, genre) < target
                && chosen.iter().filter(|c| c.artist_index == *aid).count() < need
            {
                if !push_next(bucket, candidates, &mut used, &mut chosen) {
                    break;
                }
            }
        }
        for cap in [2usize, 4, 6] {
            if genre_count(&chosen, artists, genre) >= target {
                break;
            }
            loop {
                if genre_count(&chosen, artists, genre) >= target {
                    break;
                }
                let mut progress = false;
                for (aid, bucket) in buckets.iter_mut() {
                    if genre_count(&chosen, artists, genre) >= target {
                        break;
                    }
                    let have = chosen.iter().filter(|c| c.artist_index == *aid).count();
                    let allow = cap.max(artists[*aid].min_works as usize);
                    if have >= allow {
                        continue;
                    }
                    if push_next(bucket, candidates, &mut used, &mut chosen) {
                        progress = true;
                    }
                }
                if !progress {
                    break;
                }
            }
        }
    }

    let mut backups = Vec::new();
    let mut per_museum: HashMap<(&str, &str), usize> = HashMap::new();
    let mut rest: Vec<&Candidate> = candidates
        .iter()
        .filter(|c| !used.contains(&key(c)))
        .collect();
    rest.sort_by(|a, b| cmp_candidate(a, b));
    for c in rest {
        let g = artists[c.artist_index].genre;
        let n = per_museum.entry((g, c.museum.as_str())).or_insert(0);
        if *n >= 10 {
            continue;
        }
        *n += 1;
        backups.push(c.clone());
    }
    Selection { chosen, backups }
}

pub fn take_backup(
    backups: &mut Vec<Candidate>,
    genre: &str,
    artists: &[Artist],
    prefer: Option<usize>,
) -> Option<Candidate> {
    if let Some(aid) = prefer {
        if let Some(pos) = backups.iter().position(|c| c.artist_index == aid) {
            return Some(backups.remove(pos));
        }
    }
    let pos = backups
        .iter()
        .position(|c| artists[c.artist_index].genre == genre)?;
    Some(backups.remove(pos))
}

fn push_next(
    bucket: &mut VecDeque<usize>,
    candidates: &[Candidate],
    used: &mut HashSet<String>,
    chosen: &mut Vec<Candidate>,
) -> bool {
    while let Some(i) = bucket.pop_front() {
        let k = key(&candidates[i]);
        if !used.insert(k) {
            continue;
        }
        chosen.push(candidates[i].clone());
        return true;
    }
    false
}

fn key(c: &Candidate) -> String {
    format!("{}:{}", c.museum, c.object_id)
}

fn genre_count(chosen: &[Candidate], artists: &[Artist], genre: &str) -> usize {
    chosen
        .iter()
        .filter(|c| artists[c.artist_index].genre == genre)
        .count()
}

fn cmp_candidate(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    let penalty = |c: &Candidate| {
        let t = fold(&c.title_en);
        t.contains("study") || t.contains("sketch") || t.contains("untitled")
    };
    penalty(a)
        .cmp(&penalty(b))
        .then(b.highlight.cmp(&a.highlight))
        .then(museum_rank(&a.museum).cmp(&museum_rank(&b.museum)))
        .then(a.object_id.cmp(&b.object_id))
}

fn museum_rank(museum: &str) -> u8 {
    match museum {
        "met" => 0,
        "aic" => 1,
        "cleveland" => 2,
        _ => 9,
    }
}

struct RankRow {
    fame: i32,
    genre: String,
    tie: String,
    rarity: String,
}

pub fn assign_rarity(items: &mut [Artwork], artists: &[Artist]) {
    let mut rows: Vec<RankRow> = items
        .iter()
        .map(|item| RankRow {
            fame: item.fame_score,
            genre: artists[item.candidate.artist_index].genre.to_string(),
            tie: item.id.clone(),
            rarity: String::new(),
        })
        .collect();
    assign_rows(&mut rows);
    for (item, row) in items.iter_mut().zip(rows) {
        item.rarity = row.rarity;
    }
}

fn assign_rows(rows: &mut [RankRow]) {
    let n = rows.len();
    if n == 0 {
        return;
    }
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| rows[b].fame.cmp(&rows[a].fame).then(rows[a].tie.cmp(&rows[b].tie)));
    let mut n_leg = ((n as f64) * 0.03).round() as usize;
    let mut n_epic = ((n as f64) * 0.10).round() as usize;
    let mut n_rare = ((n as f64) * 0.27).round() as usize;
    if n >= 20 {
        n_leg = n_leg.max(1);
    }
    while n_leg + n_epic + n_rare > n.saturating_sub(1) && (n_rare > 0 || n_epic > 0 || n_leg > 0) {
        if n_rare > 0 {
            n_rare -= 1;
        } else if n_epic > 0 {
            n_epic -= 1;
        } else {
            n_leg -= 1;
        }
    }
    for (rank, &i) in idx.iter().enumerate() {
        rows[i].rarity = if rank < n_leg {
            "legendary"
        } else if rank < n_leg + n_epic {
            "epic"
        } else if rank < n_leg + n_epic + n_rare {
            "rare"
        } else {
            "common"
        }
        .to_string();
    }
    let genres: Vec<String> = rows
        .iter()
        .map(|r| r.genre.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    for genre in genres {
        if rows.iter().any(|r| r.genre == genre && r.rarity == "common") {
            continue;
        }
        let Some(ri) = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.genre == genre && r.rarity != "common")
            .min_by_key(|(_, r)| (r.fame, r.tie.clone()))
            .map(|(i, _)| i)
        else {
            continue;
        };
        let donor = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.rarity == "common" && r.genre != genre)
            .filter(|(_, r)| {
                rows.iter()
                    .filter(|o| o.genre == r.genre && o.rarity == "common")
                    .count()
                    >= 2
            })
            .max_by_key(|(_, r)| (r.fame, r.tie.clone()))
            .map(|(i, _)| i);
        if let Some(di) = donor {
            let old = rows[ri].rarity.clone();
            rows[ri].rarity = "common".into();
            rows[di].rarity = old;
        } else {
            rows[ri].rarity = "common".into();
        }
    }
}

pub fn description_ru(artist_ru: &str, work: &Candidate, museum_ru: &str) -> String {
    let years = year_phrase(work.year_start, work.year_end, work.circa);
    if years.is_empty() {
        format!("Автор — {artist_ru}, {museum_ru}.")
    } else {
        format!("Автор — {artist_ru}, {years}, {museum_ru}.")
    }
}

pub fn museum_ru(slug: &str) -> &'static str {
    match slug {
        "met" => "Метрополитен-музей",
        "aic" => "Институт искусств Чикаго",
        "cleveland" => "Художественный музей Кливленда",
        _ => "музей",
    }
}

pub fn tag_slugs(work: &Candidate, artist: &Artist) -> Vec<String> {
    let mut tags = vec![format!("region-{}", artist.region), era_slug(work, artist)];
    tags.extend(subjects(&work.title_en, &work.subject_hints));
    tags.sort();
    tags.dedup();
    tags
}

fn era_slug(work: &Candidate, artist: &Artist) -> String {
    let y = work.year_start.unwrap_or(match artist.genre {
        "renaissance" => {
            if artist.birth < 1470 {
                1450
            } else {
                1520
            }
        }
        "baroque" | "dutch-golden-age" => 1650,
        "rococo" => 1740,
        "romanticism" => 1820,
        "realism" | "impressionism" => 1870,
        "post-impressionism" => 1890,
        _ => 1800,
    });
    if y < 1500 {
        "era-15"
    } else if y < 1600 {
        "era-16"
    } else if y < 1700 {
        "era-17"
    } else if y < 1800 {
        "era-18"
    } else if y < 1900 {
        "era-19"
    } else {
        "era-20"
    }
    .to_string()
}

pub fn subjects(title: &str, hints: &[String]) -> Vec<String> {
    let blob = fold(&format!("{title} {}", hints.join(" ")));
    let phrase = |p: &str| blob.contains(p);
    let token = |t: &str| {
        blob.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == t)
    };
    let mut out = Vec::new();
    if phrase("madonna")
        || phrase("annunciation")
        || phrase("nativity")
        || phrase("adoration")
        || phrase("crucifix")
        || phrase("holy family")
        || phrase("magdalene")
        || phrase("pieta")
        || phrase("resurrection")
        || phrase("baptism")
        || phrase("last supper")
        || phrase("assumption")
        || phrase("bathsheba")
        || phrase("susanna")
        || token("judith")
        || token("moses")
        || phrase("virgin and")
        || phrase("the virgin")
        || phrase("saint john")
        || phrase("saint peter")
        || phrase("saint jerome")
        || phrase("saint francis")
        || phrase("saint sebastian")
        || phrase("saint catherine")
        || phrase("saint matthew")
        || phrase("saint luke")
        || phrase("saint mark")
        || phrase("saint george")
        || phrase("saint paul")
        || phrase("saint anne")
        || phrase("saint augustine")
    {
        out.push("subject-religious".to_string());
    }
    if token("venus")
        || token("diana")
        || token("apollo")
        || token("bacchus")
        || token("hercules")
        || token("cupid")
        || token("psyche")
        || token("nymph")
        || token("satyr")
        || token("jupiter")
        || token("andromeda")
        || token("perseus")
        || token("europa")
        || token("leda")
        || phrase("mythology")
        || phrase("mythological")
    {
        out.push("subject-myth".to_string());
    }
    if phrase("still life") || phrase("still-life") || token("vanitas") || token("bouquet") || token("sunflowers")
    {
        out.push("subject-still-life".to_string());
    }
    if token("landscape")
        || token("seascape")
        || token("haystack")
        || token("haystacks")
        || token("cypress")
        || token("cypresses")
        || token("coast")
        || token("mountain")
        || token("sunset")
        || token("sunrise")
        || token("harbor")
        || token("harbour")
        || token("canal")
        || token("meadow")
        || token("forest")
        || token("cliff")
        || token("beach")
        || phrase("water lil")
        || phrase("view of")
        || phrase("wheat field")
        || hints.iter().any(|h| {
            let f = fold(h);
            f == "landscape" || f == "landscapes"
        })
    {
        out.push("subject-landscape".to_string());
    }
    if token("portrait")
        || phrase("self-portrait")
        || phrase("self portrait")
        || hints.iter().any(|h| {
            let f = fold(h);
            f == "portrait" || f == "portraits"
        })
    {
        out.push("subject-portrait".to_string());
    }
    if token("interior")
        || token("tavern")
        || token("peasant")
        || token("ballet")
        || token("dancer")
        || token("dancers")
        || token("cafe")
        || token("railway")
        || token("boating")
        || token("gleaner")
        || token("gleaners")
        || token("rehearsal")
        || token("absinthe")
        || phrase("dance class")
    {
        out.push("subject-everyday".to_string());
    }
    out.sort();
    out.dedup();
    out.truncate(3);
    out
}

pub fn compose_aliases(
    artist: &Artist,
    work: &Candidate,
    title_ru: &str,
    wiki_aliases: &[String],
) -> Vec<String> {
    let mut raw = vec![work.title_en.clone(), title_ru.to_string()];
    if let Some(orig) = &work.title_original {
        raw.push(orig.clone());
    }
    raw.extend(work.extra_titles.iter().cloned());
    raw.extend(wiki_aliases.iter().cloned());
    raw.extend(sure_aliases(artist, &work.title_en));
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for item in raw {
        let text = item.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.chars().count() < 2 || text.chars().count() > 180 {
            continue;
        }
        let norm = crate::util::normalize_alias(&text);
        if norm.is_empty() || !seen.insert(norm) {
            continue;
        }
        out.push(text);
    }
    out
}

fn sure_aliases(artist: &Artist, title: &str) -> Vec<String> {
    let t = fold(title);
    let last = artist.must_all.last().copied().unwrap_or("");
    let mut v = Vec::new();
    if last == "seurat" && t.contains("grande") && t.contains("jatte") {
        v.push("Воскресный день на острове Гранд-Жатт".into());
        v.push("A Sunday Afternoon on the Island of La Grande Jatte".into());
    }
    if last == "gogh" && t.contains("bedroom") {
        v.push("Спальня в Арле".into());
    }
    if last == "rembrandt" && t.contains("aristotle") && t.contains("homer") {
        v.push("Аристотель перед бюстом Гомера".into());
    }
    if last == "monet" && t.contains("impression") && (t.contains("sunrise") || t.contains("soleil")) {
        v.push("Впечатление. Восходящее солнце".into());
    }
    if last == "manet" && t.contains("folies") {
        v.push("Бар в Фоли-Бержер".into());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saint_lazare_is_not_religious() {
        let tags = subjects("Arrival of the Normandy Train, Gare Saint-Lazare", &[]);
        assert!(!tags.iter().any(|t| t.contains("religious")), "{tags:?}");
    }

    #[test]
    fn rarity_targets_and_genre_commons() {
        let genres = [
            "renaissance",
            "baroque",
            "dutch-golden-age",
            "rococo",
            "romanticism",
            "realism",
            "impressionism",
            "post-impressionism",
        ];
        let mut rows: Vec<RankRow> = (0..100)
            .map(|i| RankRow {
                fame: 1000 - i,
                genre: genres[(i as usize) % genres.len()].to_string(),
                tie: format!("{i:03}"),
                rarity: String::new(),
            })
            .collect();
        assign_rows(&mut rows);
        let count = |name: &str| rows.iter().filter(|r| r.rarity == name).count();
        assert_eq!(count("legendary"), 3, "legendary");
        assert_eq!(count("epic"), 10, "epic");
        assert_eq!(count("rare"), 27, "rare");
        assert_eq!(count("common"), 60, "common");
        for g in genres {
            assert!(
                rows.iter().any(|r| r.genre == g && r.rarity == "common"),
                "{g} needs a common"
            );
        }
    }
}
