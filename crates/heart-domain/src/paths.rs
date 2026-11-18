//! Style-path gates, section shape, and attempt scoring.
//!
//! A lesson is free and is credited at once. Practice and the section exam
//! spend energy when the attempt starts. With too little energy the same
//! tasks run as training: no experience, no coins, and no artwork unlocks.
//! The next section opens when the exam is credited.

use crate::config::{Config, LessonCfg, PathCfg, ScoredCfg};

/// A point on the path. Older rows used topic, painting, artist, guide, and test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Lesson,
    Practice,
    Exam,
}

impl NodeKind {
    pub fn parse(raw: &str) -> Self {
        match raw {
            "practice" => Self::Practice,
            "exam" | "test" => Self::Exam,
            _ => Self::Lesson,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lesson => "lesson",
            Self::Practice => "practice",
            Self::Exam => "exam",
        }
    }

    pub fn economy(self, cfg: &PathCfg) -> NodeEconomy {
        match self {
            Self::Lesson => NodeEconomy {
                energy: cfg.lesson.energy,
                xp: cfg.lesson.xp,
                coins: cfg.lesson.coins,
                shards: cfg.lesson.shards,
                pass_percent: 0,
            },
            Self::Practice => scored(cfg.practice),
            Self::Exam => scored(cfg.exam),
        }
    }
}

fn scored(cfg: ScoredCfg) -> NodeEconomy {
    NodeEconomy {
        energy: cfg.energy,
        xp: cfg.xp,
        coins: cfg.coins,
        shards: cfg.shards,
        pass_percent: cfg.pass_percent,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeEconomy {
    pub energy: u32,
    pub xp: u32,
    pub coins: u32,
    pub shards: u32,
    pub pass_percent: u32,
}

/// How a lesson is written. Practice and exams leave this empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LessonFormat {
    Topic,
    Painting,
    Artist,
    Guide,
}

impl LessonFormat {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "topic" => Some(Self::Topic),
            "painting" => Some(Self::Painting),
            "artist" => Some(Self::Artist),
            "guide" => Some(Self::Guide),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Topic => "topic",
            Self::Painting => "painting",
            Self::Artist => "artist",
            Self::Guide => "guide",
        }
    }
}

/// Stored progress. `None` is the absence of a row. Reading used to be its own
/// state; those rows are credited without granting experience.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    None,
    Read,
    Credited,
}

impl Progress {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw {
            Some("read") => Self::Read,
            Some("credited") => Self::Credited,
            _ => Self::None,
        }
    }

    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Read => Some("read"),
            Self::Credited => Some("credited"),
        }
    }
}

/// A credited node opens the next point. A mere read does not.
pub fn is_passed(progress: Progress) -> bool {
    progress == Progress::Credited
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeStatus {
    Locked,
    Open,
    Read,
    Credited,
}

impl NodeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::Open => "open",
            Self::Read => "read",
            Self::Credited => "credited",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockReason {
    Section,
    Previous,
}

impl LockReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Section => "section",
            Self::Previous => "previous",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeSnap {
    pub kind: NodeKind,
    pub progress: Progress,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeGate {
    pub status: NodeStatus,
    pub lock: Option<LockReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionGate {
    pub unlocked: bool,
    pub nodes: Vec<NodeGate>,
}

/// Sections are in order. A section opens when the previous section's exam is
/// credited. Inside a section, a node opens when the previous node is credited.
pub fn gates(sections: &[Vec<NodeSnap>]) -> Vec<SectionGate> {
    let mut out = Vec::with_capacity(sections.len());
    let mut section_open = true;
    for nodes in sections {
        let mut prev_passed = true;
        let mut node_gates = Vec::with_capacity(nodes.len());
        for node in nodes {
            let reachable = section_open && prev_passed;
            let status = match node.progress {
                Progress::Credited => NodeStatus::Credited,
                Progress::Read if reachable => NodeStatus::Read,
                Progress::Read => NodeStatus::Locked,
                Progress::None if reachable => NodeStatus::Open,
                Progress::None => NodeStatus::Locked,
            };
            let lock = if status == NodeStatus::Locked {
                Some(if section_open {
                    LockReason::Previous
                } else {
                    LockReason::Section
                })
            } else {
                None
            };
            node_gates.push(NodeGate { status, lock });
            prev_passed = is_passed(node.progress);
        }
        out.push(SectionGate {
            unlocked: section_open,
            nodes: node_gates,
        });
        section_open = exam_passed(nodes);
    }
    out
}

fn exam_passed(nodes: &[NodeSnap]) -> bool {
    nodes
        .iter()
        .rev()
        .find(|node| node.kind == NodeKind::Exam)
        .is_some_and(|node| is_passed(node.progress))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionShapeError;

/// A section is one or more lesson/practice pairs and a closing exam.
/// `lesson, practice, lesson, practice, exam` is the short form.
/// `lesson, practice, lesson, practice, lesson, practice, exam` is the default.
pub fn validate_section(kinds: &[NodeKind]) -> Result<(), SectionShapeError> {
    if kinds.len() < 3 || kinds.len() % 2 == 0 {
        return Err(SectionShapeError);
    }
    let (exam, body) = kinds.split_last().unwrap();
    if *exam != NodeKind::Exam {
        return Err(SectionShapeError);
    }
    for pair in body.chunks(2) {
        if pair.len() != 2 || pair[0] != NodeKind::Lesson || pair[1] != NodeKind::Practice {
            return Err(SectionShapeError);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptMode {
    Ranked,
    Training,
}

impl AttemptMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ranked => "ranked",
            Self::Training => "training",
        }
    }

    pub fn parse(raw: &str) -> Self {
        if raw == "training" {
            Self::Training
        } else {
            Self::Ranked
        }
    }
}

/// Energy is spent at the start of a ranked attempt. Anything short of the
/// cost, including zero, is training and spends nothing.
pub fn attempt_mode(energy: u32, cost: u32) -> AttemptMode {
    if energy >= cost {
        AttemptMode::Ranked
    } else {
        AttemptMode::Training
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttemptGrade {
    pub percent: u32,
    pub stars: u8,
    pub passed: bool,
}

/// `correct` and `total` are the same unit. A reveal task can be worth a
/// fraction, so callers may pass points instead of whole questions.
pub fn grade_attempt(correct: u32, total: u32, pass_percent: u32) -> AttemptGrade {
    let percent = if total == 0 {
        0
    } else {
        ((u64::from(correct) * 100) / u64::from(total)).min(100) as u32
    };
    let passed = total > 0 && percent >= pass_percent.min(100);
    let stars = if !passed {
        0
    } else if percent >= 95 {
        3
    } else if percent >= 85 {
        2
    } else {
        1
    };
    AttemptGrade { percent, stars, passed }
}

/// Experience and coins for finishing a lesson. A second call pays nothing.
pub fn credit_lesson(already: bool, cfg: &LessonCfg) -> (u32, u32) {
    if already {
        (0, 0)
    } else {
        (cfg.xp, cfg.coins)
    }
}

pub fn threshold_reached(xp: u32, required: u32) -> bool {
    xp >= required
}

/// Coins and shards for finishing a path of `sections` sections.
///
/// Coins are `clamp(sections * coins_per_section, coins_min, coins_max)`.
/// Shards are the flat `paths.completion.shards` grant. Zero sections still
/// pays `coins_min`, because the clamp lifts a zero product.
pub fn completion_reward(sections: u32, cfg: &Config) -> (u32, u32) {
    let completion = cfg.paths.completion;
    let raw = sections.saturating_mul(completion.coins_per_section);
    let coins = raw.clamp(completion.coins_min, completion.coins_max);
    (coins, completion.shards)
}
