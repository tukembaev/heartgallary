/// How hard the next question should be, and how many quiz coins it pays.
///
/// The target band is the configured accuracy window (55–75% by default).
/// See [`crate::questions::difficulty_hint`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Difficulty {
    /// Below the band. More, farther distractors. Pays `quiz_min`.
    Easier,
    /// Inside the band. Pays the integer midpoint of min and max.
    Steady,
    /// Above the band. Fewer, closer distractors, and a typed author is preferred.
    /// Pays `quiz_max`.
    Harder,
}
