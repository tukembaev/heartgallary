//! Pure question builders.
//!
//! The struct returned to the server contains the correct answer. [`redacted`](StyleQuestion::redacted)
//! views strip it for a future HTTP layer. Distractors are chosen only from
//! lists the caller supplies (neighbors the content editor already checked),
//! except era buckets, which are derived from the year.

use crate::config::Config;
use crate::difficulty::Difficulty;
use crate::error::DomainError;
use crate::rng::{shuffle, DomainRng};

/// Year-range buckets used by the daily sequence and odd-one-out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EraBucket {
    Before1400,
    /// 1400–1599.
    Renaissance,
    /// 1600–1749.
    Baroque,
    /// 1750–1849.
    Romantic,
    /// 1850–1909.
    LateNineteenth,
    /// 1910–1945.
    EarlyTwentieth,
    /// 1946–1979.
    Postwar,
    /// 1980 and after.
    Contemporary,
}

impl EraBucket {
    pub const ALL: [EraBucket; 8] = [
        EraBucket::Before1400,
        EraBucket::Renaissance,
        EraBucket::Baroque,
        EraBucket::Romantic,
        EraBucket::LateNineteenth,
        EraBucket::EarlyTwentieth,
        EraBucket::Postwar,
        EraBucket::Contemporary,
    ];

    pub fn from_year(year: i32) -> Self {
        match year {
            y if y < 1400 => EraBucket::Before1400,
            y if y < 1600 => EraBucket::Renaissance,
            y if y < 1750 => EraBucket::Baroque,
            y if y < 1850 => EraBucket::Romantic,
            y if y < 1910 => EraBucket::LateNineteenth,
            y if y < 1946 => EraBucket::EarlyTwentieth,
            y if y < 1980 => EraBucket::Postwar,
            _ => EraBucket::Contemporary,
        }
    }

    /// Inclusive label the client can show once the answer is revealed.
    pub fn year_range(self) -> &'static str {
        match self {
            EraBucket::Before1400 => "before 1400",
            EraBucket::Renaissance => "1400–1599",
            EraBucket::Baroque => "1600–1749",
            EraBucket::Romantic => "1750–1849",
            EraBucket::LateNineteenth => "1850–1909",
            EraBucket::EarlyTwentieth => "1910–1945",
            EraBucket::Postwar => "1946–1979",
            EraBucket::Contemporary => "1980 and after",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|era| *era == self).unwrap_or(0)
    }
}

/// Where recent accuracy sits relative to the 55–75% band.
///
/// Strictly above `accuracy_target.high` (0.75) is Harder. Strictly below
/// `low` (0.55) is Easier. The endpoints themselves stay Steady, so a player
/// who is exactly on the band is not pushed. Non-finite input is Steady.
/// Harder means fewer and closer distractors on the style question, and the
/// caller should prefer a typed author. Easier keeps four options and, when
/// the neighbor list is ordered closest-first, uses the far end of that list.
pub fn difficulty_hint(recent_accuracy: f64, cfg: &Config) -> Difficulty {
    if !recent_accuracy.is_finite() {
        return Difficulty::Steady;
    }
    if recent_accuracy > cfg.accuracy_target.high {
        Difficulty::Harder
    } else if recent_accuracy < cfg.accuracy_target.low {
        Difficulty::Easier
    } else {
        Difficulty::Steady
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleQuestion {
    pub artwork_id: String,
    pub options: Vec<String>,
    pub correct_genre: String,
    /// True when the hint was Harder: offer a typed author after the choice.
    pub prefer_typed_author: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedStyleQuestion {
    pub artwork_id: String,
    pub options: Vec<String>,
    pub prefer_typed_author: bool,
}

impl StyleQuestion {
    pub fn redacted(&self) -> RedactedStyleQuestion {
        RedactedStyleQuestion {
            artwork_id: self.artwork_id.clone(),
            options: self.options.clone(),
            prefer_typed_author: self.prefer_typed_author,
        }
    }
}

/// Style question: one artwork, genre options, distractors from `neighbor_genres`.
///
/// The list is closest-first. Steady uses the first three. Easier uses the
/// last three when more are available. Harder uses the first two and sets
/// [`StyleQuestion::prefer_typed_author`]. Options are shuffled.
pub fn build_style_question(
    artwork_id: &str,
    correct_genre: &str,
    neighbor_genres: &[String],
    difficulty: Difficulty,
    rng: &mut impl DomainRng,
) -> Result<StyleQuestion, DomainError> {
    let neighbors = clean_list(correct_genre, neighbor_genres);
    let (take, from_end, prefer_typed_author) = match difficulty {
        Difficulty::Easier => (3, true, false),
        Difficulty::Steady => (3, false, false),
        Difficulty::Harder => (2, false, true),
    };
    if neighbors.len() < take {
        return Err(DomainError::NotEnoughDistractors);
    }
    let start = if from_end { neighbors.len() - take } else { 0 };
    let mut options: Vec<String> = neighbors[start..start + take].to_vec();
    options.push(correct_genre.to_string());
    shuffle(rng, &mut options);
    Ok(StyleQuestion {
        artwork_id: artwork_id.to_string(),
        options,
        correct_genre: correct_genre.to_string(),
        prefer_typed_author,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatedArt {
    pub id: String,
    pub year: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OlderYoungerQuestion {
    pub left_id: String,
    pub right_id: String,
    pub left_year: i32,
    pub right_year: i32,
    /// The artwork with the earlier year.
    pub correct_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedOlderYounger {
    pub left_id: String,
    pub right_id: String,
}

impl OlderYoungerQuestion {
    pub fn redacted(&self) -> RedactedOlderYounger {
        RedactedOlderYounger {
            left_id: self.left_id.clone(),
            right_id: self.right_id.clone(),
        }
    }
}

/// Two artworks. The correct id is the one with the earlier year.
/// Display order is shuffled. Equal years are an error.
pub fn build_older_younger(
    first: DatedArt,
    second: DatedArt,
    rng: &mut impl DomainRng,
) -> Result<OlderYoungerQuestion, DomainError> {
    if first.year == second.year {
        return Err(DomainError::SameYear);
    }
    let (earlier, later) = if first.year < second.year {
        (first, second)
    } else {
        (second, first)
    };
    let mut question = OlderYoungerQuestion {
        left_id: earlier.id.clone(),
        right_id: later.id.clone(),
        left_year: earlier.year,
        right_year: later.year,
        correct_id: earlier.id,
    };
    if rng.below(2) == 1 {
        std::mem::swap(&mut question.left_id, &mut question.right_id);
        std::mem::swap(&mut question.left_year, &mut question.right_year);
    }
    Ok(question)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggedArt {
    pub id: String,
    pub genre: String,
    pub year: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OddAxis {
    Genre,
    Era,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OddOneOutQuestion {
    pub ids: [String; 4],
    pub genres: [String; 4],
    pub years: [i32; 4],
    pub odd_id: String,
    pub axis: OddAxis,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedOddOneOut {
    pub ids: [String; 4],
}

impl OddOneOutQuestion {
    pub fn redacted(&self) -> RedactedOddOneOut {
        RedactedOddOneOut {
            ids: self.ids.clone(),
        }
    }
}

/// Four artworks, exactly one of which differs by genre or by era bucket.
///
/// If both readings find the same artwork, the axis is genre. If they find
/// different artworks, this is [`DomainError::AmbiguousOddOneOut`]. Display
/// order is shuffled. Years inside one [`EraBucket`] are not an era difference.
pub fn build_odd_one_out(
    artworks: [TaggedArt; 4],
    rng: &mut impl DomainRng,
) -> Result<OddOneOutQuestion, DomainError> {
    let genres: Vec<String> = artworks.iter().map(|art| art.genre.clone()).collect();
    let eras: Vec<EraBucket> = artworks
        .iter()
        .map(|art| EraBucket::from_year(art.year))
        .collect();
    let genre_odd = lone_index(&genres);
    let era_odd = lone_index(&eras);
    let (index, axis) = match (genre_odd, era_odd) {
        (Some(genre), Some(era)) if genre == era => (genre, OddAxis::Genre),
        (Some(_), Some(_)) => return Err(DomainError::AmbiguousOddOneOut),
        (Some(genre), None) => (genre, OddAxis::Genre),
        (None, Some(era)) => (era, OddAxis::Era),
        (None, None) => return Err(DomainError::NotOddOneOut),
    };
    let mut order = [0, 1, 2, 3];
    shuffle(rng, &mut order);
    let odd_id = artworks[index].id.clone();
    let mut ids = std::array::from_fn(|_| String::new());
    let mut out_genres = std::array::from_fn(|_| String::new());
    let mut years = [0; 4];
    for (slot, source) in order.into_iter().enumerate() {
        ids[slot] = artworks[source].id.clone();
        out_genres[slot] = artworks[source].genre.clone();
        years[slot] = artworks[source].year;
    }
    Ok(OddOneOutQuestion {
        ids,
        genres: out_genres,
        years,
        odd_id,
        axis,
    })
}

fn lone_index<T: PartialEq>(items: &[T]) -> Option<usize> {
    if items.len() != 4 {
        return None;
    }
    for index in 0..4 {
        let same = items.iter().filter(|item| *item == &items[index]).count();
        if same != 1 {
            continue;
        }
        let rest: Vec<usize> = (0..4).filter(|other| *other != index).collect();
        if items[rest[0]] == items[rest[1]] && items[rest[1]] == items[rest[2]] {
            return Some(index);
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailySource {
    pub artwork_id: String,
    pub genre: String,
    pub year: i32,
    pub region: String,
    pub author_aliases: Vec<String>,
    pub title_aliases: Vec<String>,
    pub sitelinks: u32,
}

/// Daily painting sequence: genre, era bucket, region, then author and title
/// aliases kept for the bonus fields. The client view drops every answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyQuestion {
    pub artwork_id: String,
    pub genre_options: Vec<String>,
    pub correct_genre: String,
    pub era_options: Vec<EraBucket>,
    pub correct_era: EraBucket,
    pub region_options: Vec<String>,
    pub correct_region: String,
    pub author_aliases: Vec<String>,
    pub title_aliases: Vec<String>,
    pub famous: bool,
    pub year: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedDailyQuestion {
    pub artwork_id: String,
    pub genre_options: Vec<String>,
    pub era_options: Vec<EraBucket>,
    pub region_options: Vec<String>,
}

impl DailyQuestion {
    pub fn redacted(&self) -> RedactedDailyQuestion {
        RedactedDailyQuestion {
            artwork_id: self.artwork_id.clone(),
            genre_options: self.genre_options.clone(),
            era_options: self.era_options.clone(),
            region_options: self.region_options.clone(),
        }
    }
}

/// Build the daily sequence. Genre and region distractors come from the
/// caller. Era distractors are the three nearest buckets. Each step has four
/// shuffled options. `famous` follows [`Config::is_famous`].
pub fn build_daily(
    source: DailySource,
    genre_neighbors: &[String],
    region_distractors: &[String],
    rng: &mut impl DomainRng,
    cfg: &Config,
) -> Result<DailyQuestion, DomainError> {
    let genres = clean_list(&source.genre, genre_neighbors);
    let regions = clean_list(&source.region, region_distractors);
    if genres.len() < 3 || regions.len() < 3 {
        return Err(DomainError::NotEnoughDistractors);
    }
    let correct_era = EraBucket::from_year(source.year);
    let mut genre_options = genres[..3].to_vec();
    genre_options.push(source.genre.clone());
    let mut region_options = regions[..3].to_vec();
    region_options.push(source.region.clone());
    let mut era_options = nearest_eras(correct_era);
    era_options.push(correct_era);
    shuffle(rng, &mut genre_options);
    shuffle(rng, &mut region_options);
    shuffle(rng, &mut era_options);
    Ok(DailyQuestion {
        artwork_id: source.artwork_id,
        genre_options,
        correct_genre: source.genre,
        era_options,
        correct_era,
        region_options,
        correct_region: source.region,
        author_aliases: source.author_aliases,
        title_aliases: source.title_aliases,
        famous: cfg.is_famous(source.sitelinks),
        year: source.year,
    })
}

fn nearest_eras(correct: EraBucket) -> Vec<EraBucket> {
    let origin = correct.index();
    let mut others: Vec<EraBucket> = EraBucket::ALL
        .into_iter()
        .filter(|era| *era != correct)
        .collect();
    others.sort_by_key(|era| (era.index().abs_diff(origin), era.index()));
    others.truncate(3);
    others
}

fn clean_list(correct: &str, values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        if value.is_empty() || value == correct || out.iter().any(|existing: &String| existing == value) {
            continue;
        }
        out.push(value.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_config_from_str;
    use crate::rng::ScriptedRng;

    fn cfg() -> Config {
        load_config_from_str(include_str!("../tests/fixtures/economy.v1.yaml")).unwrap()
    }

    fn neighbors() -> Vec<String> {
        ["close-a", "close-b", "close-c", "far-a", "far-b", "far-c"]
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn difficulty_band_is_strict_at_the_endpoints() {
        let cfg = cfg();
        assert_eq!(difficulty_hint(0.54, &cfg), Difficulty::Easier);
        assert_eq!(difficulty_hint(0.55, &cfg), Difficulty::Steady);
        assert_eq!(difficulty_hint(0.75, &cfg), Difficulty::Steady);
        assert_eq!(difficulty_hint(0.76, &cfg), Difficulty::Harder);
        assert_eq!(difficulty_hint(f64::NAN, &cfg), Difficulty::Steady);
    }

    #[test]
    fn style_options_follow_difficulty_and_redaction_drops_the_key() {
        let built = build_style_question(
            "art-1",
            "impressionism",
            &neighbors(),
            Difficulty::Steady,
            &mut ScriptedRng::always(0),
        )
        .unwrap();
        assert_eq!(built.options.len(), 4);
        assert!(built.options.iter().any(|option| option == "impressionism"));
        assert!(built.options.iter().any(|option| option == "close-a"));
        assert!(!built.prefer_typed_author);
        let redacted = built.redacted();
        assert!(!format!("{redacted:?}").contains("correct_genre"));

        let harder = build_style_question(
            "art-1",
            "impressionism",
            &neighbors(),
            Difficulty::Harder,
            &mut ScriptedRng::always(0),
        )
        .unwrap();
        assert_eq!(harder.options.len(), 3);
        assert!(harder.prefer_typed_author);
        assert!(harder.options.contains(&"close-a".to_string()));
        assert!(harder.options.contains(&"close-b".to_string()));
        assert!(!harder.options.iter().any(|option| option.starts_with("far")));

        let easier = build_style_question(
            "art-1",
            "impressionism",
            &neighbors(),
            Difficulty::Easier,
            &mut ScriptedRng::always(0),
        )
        .unwrap();
        assert_eq!(easier.options.len(), 4);
        assert!(easier.options.contains(&"far-a".to_string()));
        assert!(easier.options.contains(&"far-c".to_string()));
        assert!(!easier.options.iter().any(|option| option.starts_with("close")));
    }

    #[test]
    fn older_younger_picks_the_earlier_year_and_hides_it() {
        let question = build_older_younger(
            DatedArt {
                id: "later".into(),
                year: 1888,
            },
            DatedArt {
                id: "earlier".into(),
                year: 1512,
            },
            &mut ScriptedRng::always(0),
        )
        .unwrap();
        assert_eq!(question.correct_id, "earlier");
        let redacted = question.redacted();
        let debug = format!("{redacted:?}");
        assert!(!debug.contains("1512"));
        assert!(!debug.contains("1888"));
        assert!(!debug.contains("correct_id"));
        let err = build_older_younger(
            DatedArt {
                id: "a".into(),
                year: 1600,
            },
            DatedArt {
                id: "b".into(),
                year: 1600,
            },
            &mut ScriptedRng::always(0),
        )
        .unwrap_err();
        assert_eq!(err, DomainError::SameYear);
    }

    #[test]
    fn odd_one_out_by_genre_or_era_bucket() {
        let by_genre = build_odd_one_out(
            [
                art("a", "impressionism", 1875),
                art("b", "impressionism", 1880),
                art("c", "impressionism", 1890),
                art("odd", "realism", 1882),
            ],
            &mut ScriptedRng::always(0),
        )
        .unwrap();
        assert_eq!(by_genre.odd_id, "odd");
        assert_eq!(by_genre.axis, OddAxis::Genre);
        let redacted = by_genre.redacted();
        assert!(!format!("{redacted:?}").contains("realism"));

        let by_era = build_odd_one_out(
            [
                art("a", "realism", 1880),
                art("b", "realism", 1899),
                art("c", "realism", 1909),
                art("odd", "realism", 1920),
            ],
            &mut ScriptedRng::always(0),
        )
        .unwrap();
        assert_eq!(by_era.odd_id, "odd");
        assert_eq!(by_era.axis, OddAxis::Era);
        assert_eq!(EraBucket::from_year(1909), EraBucket::LateNineteenth);
        assert_eq!(EraBucket::from_year(1910), EraBucket::EarlyTwentieth);

        let ambiguous = build_odd_one_out(
            [
                art("a", "realism", 1880),
                art("b", "realism", 1881),
                art("c", "realism", 1600),
                art("d", "impressionism", 1882),
            ],
            &mut ScriptedRng::always(0),
        );
        assert_eq!(ambiguous.unwrap_err(), DomainError::AmbiguousOddOneOut);
    }

    #[test]
    fn daily_sequence_hides_aliases_and_marks_famous_works() {
        let question = build_daily(
            DailySource {
                artwork_id: "daily".into(),
                genre: "impressionism".into(),
                year: 1872,
                region: "france".into(),
                author_aliases: vec!["SECRET_ALIAS_XYZ".into()],
                title_aliases: vec!["Impression, Sunrise".into()],
                sitelinks: 20,
            },
            &neighbors(),
            &["italy".into(), "spain".into(), "japan".into()],
            &mut ScriptedRng::always(0),
            &cfg(),
        )
        .unwrap();
        assert!(question.famous);
        assert_eq!(question.correct_era, EraBucket::LateNineteenth);
        assert_eq!(question.genre_options.len(), 4);
        assert_eq!(question.era_options.len(), 4);
        assert_eq!(question.region_options.len(), 4);
        assert!(question.era_options.contains(&EraBucket::LateNineteenth));
        let redacted = question.redacted();
        let debug = format!("{redacted:?}");
        assert!(!debug.contains("SECRET_ALIAS_XYZ"));
        assert!(!debug.contains("Impression, Sunrise"));
        assert!(!debug.contains("correct_genre"));
    }

    fn art(id: &str, genre: &str, year: i32) -> TaggedArt {
        TaggedArt {
            id: id.into(),
            genre: genre.into(),
            year,
        }
    }
}
