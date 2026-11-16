//! Immutable-style coin and shard journal.
//!
//! The balance of a currency is the sum of its entries. Callers append with
//! [`post`]; they never edit a row. A repeated idempotency key does not move
//! the balance.

use crate::error::DomainError;

/// The only two currencies. Energy is not a currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Currency {
    Coins,
    Shards,
}

/// One journal row. `amount` may be negative (a spend).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    pub idempotency_key: String,
    pub currency: Currency,
    pub amount: i64,
    /// Machine label such as `"quiz"` or `"pack"`. The domain does not interpret it.
    pub reason: String,
}

impl LedgerEntry {
    pub fn new(
        idempotency_key: impl Into<String>,
        currency: Currency,
        amount: i64,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            idempotency_key: idempotency_key.into(),
            currency,
            amount,
            reason: reason.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostOutcome {
    /// The row was appended.
    Applied,
    /// This key was already in the journal. The vec is unchanged.
    AlreadyApplied,
}

/// Sum of `currency` across `entries`.
///
/// Overflow saturates at `i64::MAX` / `i64::MIN` instead of panicking. Real
/// balances are far inside that range.
pub fn balance(entries: &[LedgerEntry], currency: Currency) -> i64 {
    entries
        .iter()
        .filter(|entry| entry.currency == currency)
        .fold(0i64, |acc, entry| acc.saturating_add(entry.amount))
}

/// Append `entry` unless its idempotency key is already present.
///
/// A second post with the same key is a success ([`PostOutcome::AlreadyApplied`])
/// and does not change the balance, even if the amount or currency differs.
/// The key is unique across both currencies. An empty key is an error.
pub fn post(entries: &mut Vec<LedgerEntry>, entry: LedgerEntry) -> Result<PostOutcome, DomainError> {
    if entry.idempotency_key.is_empty() {
        return Err(DomainError::EmptyIdempotencyKey);
    }
    if entries
        .iter()
        .any(|existing| existing.idempotency_key == entry.idempotency_key)
    {
        return Ok(PostOutcome::AlreadyApplied);
    }
    entries.push(entry);
    Ok(PostOutcome::Applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balance_is_the_sum_per_currency() {
        let entries = vec![
            LedgerEntry::new("a", Currency::Coins, 30, "daily"),
            LedgerEntry::new("b", Currency::Coins, -10, "pack"),
            LedgerEntry::new("c", Currency::Shards, 5, "dup"),
            LedgerEntry::new("d", Currency::Shards, -2, "craft"),
        ];
        assert_eq!(balance(&entries, Currency::Coins), 20);
        assert_eq!(balance(&entries, Currency::Shards), 3);
        assert_eq!(balance(&[], Currency::Coins), 0);
    }

    #[test]
    fn second_post_with_the_same_key_does_not_move_the_balance() {
        let mut entries = Vec::new();
        let first = post(
            &mut entries,
            LedgerEntry::new("quiz-1", Currency::Coins, 8, "quiz"),
        )
        .unwrap();
        assert_eq!(first, PostOutcome::Applied);
        assert_eq!(balance(&entries, Currency::Coins), 8);

        let again = post(
            &mut entries,
            LedgerEntry::new("quiz-1", Currency::Coins, 8, "quiz"),
        )
        .unwrap();
        assert_eq!(again, PostOutcome::AlreadyApplied);
        assert_eq!(entries.len(), 1);
        assert_eq!(balance(&entries, Currency::Coins), 8);

        let conflicting = post(
            &mut entries,
            LedgerEntry::new("quiz-1", Currency::Shards, 100, "other"),
        )
        .unwrap();
        assert_eq!(conflicting, PostOutcome::AlreadyApplied);
        assert_eq!(balance(&entries, Currency::Coins), 8);
        assert_eq!(balance(&entries, Currency::Shards), 0);
    }

    #[test]
    fn spends_may_be_negative() {
        let mut entries = vec![LedgerEntry::new("grant", Currency::Coins, 100, "onboarding")];
        post(
            &mut entries,
            LedgerEntry::new("pack-1", Currency::Coins, -100, "pack"),
        )
        .unwrap();
        assert_eq!(balance(&entries, Currency::Coins), 0);
    }

    #[test]
    fn empty_key_is_rejected() {
        let mut entries = Vec::new();
        let err = post(
            &mut entries,
            LedgerEntry::new("", Currency::Coins, 1, "x"),
        )
        .unwrap_err();
        assert_eq!(err, DomainError::EmptyIdempotencyKey);
        assert!(entries.is_empty());
    }
}
