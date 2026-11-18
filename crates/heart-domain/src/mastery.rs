//! Card mastery and the hidden 1 / 3 / 7 / 21 day schedule.
//!
//! `today` is a civil day number, not a timestamp. Any numbering works as long
//! as one calendar day is one integer. Intervals are added to that number.
//!
//! Levels:
//! - **Seen** — the card was acquired.
//! - **Recognized** — a correct answer on two different days.
//! - **Known** — correct reviews at the 3-day and 7-day steps (interval indexes
//!   1 and 2), plus at least one correct answer that was not genre-only.
//! - **Master** — a correct review at the 21-day step, the encyclopedia page
//!   was read, and both author and title were typed correctly.
//!
//! Only one correct credit counts per card per calendar day. A second correct
//! answer that day does not move the interval or the day counter; it can still
//! latch author, title, or a non-genre format. A wrong review drops one level,
//! never below Seen, and steps back one interval. Early answers (before the
//! due day) count toward Recognized but do not satisfy a spaced step. A late
//! answer (`today >= due`) does.

use serde::Deserialize;

use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MasteryLevel {
    Seen,
    /// «Узнал» — a correct answer on two different days.
    Recognized,
    /// «Знаю» — the Known gate.
    Known,
    /// «Мастер».
    Master,
}

/// What the player answered. Genre-only does not open the Known gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnswerFormat {
    Genre,
    Era,
    Region,
    Author,
    Title,
    OlderYounger,
    OddOneOut,
}

impl AnswerFormat {
    pub fn is_genre_only(self) -> bool {
        matches!(self, AnswerFormat::Genre)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Review {
    pub format: AnswerFormat,
    /// Author typed on this attempt, including as a bonus on another format.
    pub typed_author: bool,
    /// Title typed on this attempt.
    pub typed_title: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasteryEvent {
    Acquired,
    Correct(Review),
    Wrong,
    ReadEncyclopedia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasteryCard {
    pub acquired: bool,
    pub level: MasteryLevel,
    pub credited_days: u32,
    pub last_credit_day: Option<i64>,
    /// Index of the interval currently being waited out. `4` means all four
    /// steps have been passed.
    pub interval_index: u8,
    pub due_day: Option<i64>,
    /// `interval_passed[i]` is the spaced step `intervals_days[i]`.
    pub interval_passed: [bool; 4],
    /// A correct answer in a format other than genre-only, or a typed author
    /// or title on any format.
    pub other_format: bool,
    pub typed_author: bool,
    pub typed_title: bool,
    pub read_encyclopedia: bool,
}

impl MasteryCard {
    pub fn unseen() -> Self {
        Self {
            acquired: false,
            level: MasteryLevel::Seen,
            credited_days: 0,
            last_credit_day: None,
            interval_index: 0,
            due_day: None,
            interval_passed: [false; 4],
            other_format: false,
            typed_author: false,
            typed_title: false,
            read_encyclopedia: false,
        }
    }

    pub fn level_if_owned(self) -> Option<MasteryLevel> {
        self.acquired.then_some(self.level)
    }
}

/// Apply one event. The input card is not mutated; the returned card is the
/// new state. `today` is the player's calendar day.
pub fn apply_mastery(mut card: MasteryCard, event: MasteryEvent, today: i64, cfg: &Config) -> MasteryCard {
    match event {
        MasteryEvent::Acquired => acquire(card, today, cfg),
        MasteryEvent::ReadEncyclopedia => {
            card.read_encyclopedia = true;
            recompute(&mut card);
            card
        }
        MasteryEvent::Wrong => apply_wrong(card, today, cfg),
        MasteryEvent::Correct(review) => apply_correct(card, review, today, cfg),
    }
}

fn acquire(mut card: MasteryCard, today: i64, cfg: &Config) -> MasteryCard {
    if card.acquired {
        return card;
    }
    let read = card.read_encyclopedia;
    let typed_author = card.typed_author;
    let typed_title = card.typed_title;
    let other_format = card.other_format;
    card = MasteryCard::unseen();
    card.acquired = true;
    card.read_encyclopedia = read;
    card.typed_author = typed_author;
    card.typed_title = typed_title;
    card.other_format = other_format;
    card.interval_index = 0;
    schedule(&mut card, today, cfg);
    recompute(&mut card);
    card
}

fn apply_correct(mut card: MasteryCard, review: Review, today: i64, cfg: &Config) -> MasteryCard {
    if !card.acquired {
        card = acquire(card, today, cfg);
    }
    latch(&mut card, review);
    if card.last_credit_day == Some(today) {
        recompute(&mut card);
        return card;
    }
    card.credited_days = card.credited_days.saturating_add(1);
    card.last_credit_day = Some(today);
    let due = card.due_day;
    let on_time = due.is_none_or(|day| today >= day);
    if on_time && (card.interval_index as usize) < card.interval_passed.len() {
        let completed = card.interval_index as usize;
        card.interval_passed[completed] = true;
        card.interval_index = card.interval_index.saturating_add(1);
        schedule(&mut card, today, cfg);
    }
    recompute(&mut card);
    card
}

fn apply_wrong(mut card: MasteryCard, today: i64, cfg: &Config) -> MasteryCard {
    if !card.acquired {
        return card;
    }
    if card.level == MasteryLevel::Recognized && card.credited_days > 1 {
        card.credited_days = 1;
    }
    if card.interval_index > 0 {
        card.interval_index -= 1;
    }
    let from = card.interval_index as usize;
    for flag in card.interval_passed.iter_mut().skip(from) {
        *flag = false;
    }
    schedule(&mut card, today, cfg);
    recompute(&mut card);
    card
}

fn latch(card: &mut MasteryCard, review: Review) {
    if review.typed_author {
        card.typed_author = true;
    }
    if review.typed_title {
        card.typed_title = true;
    }
    if !review.format.is_genre_only() || review.typed_author || review.typed_title {
        card.other_format = true;
    }
}

fn schedule(card: &mut MasteryCard, today: i64, cfg: &Config) {
    let index = card.interval_index as usize;
    if let Some(days) = cfg.mastery.intervals_days.get(index) {
        card.due_day = Some(today.saturating_add(i64::from(*days)));
    } else {
        card.due_day = None;
    }
}

fn recompute(card: &mut MasteryCard) {
    if !card.acquired {
        return;
    }
    let recognized = card.credited_days >= 2;
    let known = recognized && card.interval_passed[1] && card.interval_passed[2] && card.other_format;
    let master = known
        && card.interval_passed[3]
        && card.read_encyclopedia
        && card.typed_author
        && card.typed_title;
    card.level = if master {
        MasteryLevel::Master
    } else if known {
        MasteryLevel::Known
    } else if recognized {
        MasteryLevel::Recognized
    } else {
        MasteryLevel::Seen
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_config_from_str;

    fn cfg() -> Config {
        load_config_from_str(include_str!("../tests/fixtures/economy.v1.yaml")).unwrap()
    }

    fn genre() -> MasteryEvent {
        MasteryEvent::Correct(Review {
            format: AnswerFormat::Genre,
            typed_author: false,
            typed_title: false,
        })
    }

    fn era() -> MasteryEvent {
        MasteryEvent::Correct(Review {
            format: AnswerFormat::Era,
            typed_author: false,
            typed_title: false,
        })
    }

    #[test]
    fn spacing_gates_and_genre_only_cannot_reach_known() {
        let cfg = cfg();
        let mut card = apply_mastery(MasteryCard::unseen(), MasteryEvent::Acquired, 0, &cfg);
        assert_eq!(card.level, MasteryLevel::Seen);
        assert_eq!(card.due_day, Some(1));

        card = apply_mastery(card, genre(), 0, &cfg);
        assert_eq!(card.credited_days, 1);
        assert_eq!(card.interval_index, 0, "same-day review is early");
        assert_eq!(card.level, MasteryLevel::Seen);

        card = apply_mastery(card, genre(), 1, &cfg);
        assert_eq!(card.credited_days, 2);
        assert_eq!(card.level, MasteryLevel::Recognized);
        assert_eq!(card.interval_index, 1);
        assert_eq!(card.due_day, Some(4));

        let again = apply_mastery(card, genre(), 1, &cfg);
        assert_eq!(again.credited_days, 2, "one credit per calendar day");
        assert_eq!(again.interval_index, 1);

        card = apply_mastery(card, genre(), 4, &cfg);
        assert!(card.interval_passed[1]);
        assert_eq!(card.due_day, Some(11));
        assert_eq!(card.level, MasteryLevel::Recognized);

        card = apply_mastery(card, genre(), 11, &cfg);
        assert!(card.interval_passed[2]);
        assert_eq!(card.due_day, Some(32));
        assert_eq!(
            card.level,
            MasteryLevel::Recognized,
            "genre-only reviews do not reach Known"
        );

        card = apply_mastery(card, era(), 32, &cfg);
        assert!(card.interval_passed[3]);
        assert!(card.other_format);
        assert_eq!(card.level, MasteryLevel::Known);
        assert!(card.due_day.is_none());
    }

    #[test]
    fn master_needs_the_21_day_review_encyclopedia_and_both_typed_names() {
        let cfg = cfg();
        let mut card = MasteryCard::unseen();
        card = apply_mastery(card, MasteryEvent::ReadEncyclopedia, 0, &cfg);
        card = apply_mastery(card, MasteryEvent::Acquired, 0, &cfg);
        assert!(card.read_encyclopedia);
        card = apply_mastery(card, era(), 1, &cfg);
        card = apply_mastery(card, era(), 4, &cfg);
        card = apply_mastery(card, era(), 11, &cfg);
        assert_eq!(card.level, MasteryLevel::Known);
        card = apply_mastery(
            card,
            MasteryEvent::Correct(Review {
                format: AnswerFormat::Author,
                typed_author: true,
                typed_title: true,
            }),
            32,
            &cfg,
        );
        assert_eq!(card.level, MasteryLevel::Master);

        let dropped = apply_mastery(card, MasteryEvent::Wrong, 40, &cfg);
        assert_eq!(dropped.level, MasteryLevel::Known);
        assert!(!dropped.interval_passed[3]);
        assert_eq!(dropped.interval_index, 3);
        assert_eq!(dropped.due_day, Some(61));
    }

    #[test]
    fn a_wrong_review_drops_one_level_and_one_interval() {
        let cfg = cfg();
        let mut card = apply_mastery(MasteryCard::unseen(), MasteryEvent::Acquired, 0, &cfg);
        card = apply_mastery(card, genre(), 0, &cfg);
        card = apply_mastery(card, genre(), 1, &cfg);
        assert_eq!(card.level, MasteryLevel::Recognized);
        assert_eq!(card.interval_index, 1);
        card = apply_mastery(card, MasteryEvent::Wrong, 2, &cfg);
        assert_eq!(card.level, MasteryLevel::Seen);
        assert_eq!(card.credited_days, 1);
        assert_eq!(card.interval_index, 0);

        let still = apply_mastery(card, MasteryEvent::Wrong, 3, &cfg);
        assert_eq!(still.level, MasteryLevel::Seen);
        assert_eq!(still.interval_index, 0);
        assert_eq!(apply_mastery(MasteryCard::unseen(), MasteryEvent::Wrong, 0, &cfg).acquired, false);
    }
}
