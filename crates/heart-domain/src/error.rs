use crate::rarity::Rarity;
use thiserror::Error;

/// Recoverable domain failure. Resource grants are not errors: a repeated
/// ledger key is [`crate::PostOutcome::AlreadyApplied`], and spending the last
/// energy point is [`crate::EnergySpend::FreePractice`].
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("could not parse economy config: {0}")]
    ConfigParse(String),
    #[error("economy config is invalid: {0}")]
    ConfigInvalid(String),
    #[error("idempotency key must not be empty")]
    EmptyIdempotencyKey,
    #[error("card pool is empty")]
    EmptyPool,
    #[error("genre `{0}` has no cards")]
    EmptyGenre(String),
    #[error("genre pack requires a genre filter")]
    GenreRequired,
    #[error("unknown card `{0}`")]
    UnknownCard(String),
    #[error("no {rarity} card exists to satisfy a pack guarantee")]
    RarityUnavailable { rarity: Rarity },
    #[error("at most 3 hunt targets can be active")]
    TooManyHunts,
    #[error("duplicate hunt target `{0}`")]
    DuplicateHuntTarget(String),
    #[error("not enough distractors to build the question")]
    NotEnoughDistractors,
    #[error("the two artworks share a year, so neither is earlier")]
    SameYear,
    #[error("these artworks do not contain exactly one odd genre or era")]
    NotOddOneOut,
    #[error("genre and era point at different odd artworks")]
    AmbiguousOddOneOut,
    #[error("showcase holds at most 5 cards")]
    TooManySlots,
    #[error("showcase card `{0}` is equipped twice")]
    DuplicateShowcaseCard(String),
    #[error("only a legendary card may carry the unique bonus flag")]
    UniqueBonusRequiresLegendary,
}
