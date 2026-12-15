use crate::target::Target;

use super::core::DraftTransaction;
use super::error::{DraftTransactionError, PartialInputError};

/// Where transactions differ between targets: the balance rule, the input check, the fee output
/// and the PST.
#[doc(hidden)]
pub trait TransactionHooks {
    /// Whether `dt` balances, as [`DraftTransaction::is_balanced`] describes.
    ///
    /// # Errors
    /// Returns a `DraftTransactionError` if an input's amount is unknown.
    fn is_balanced(dt: &DraftTransaction<Self>) -> Result<bool, DraftTransactionError>
    where
        Self: Target;

    /// Checks that the asset and amount of each input of `dt` are known.
    ///
    /// # Errors
    /// Returns a `PartialInputError` for the first input that fails.
    fn check_inputs(dt: &DraftTransaction<Self>) -> Result<(), PartialInputError>
    where
        Self: Target;

    /// Appends the fee output of `dt`, paying `amount` on `network`, on targets that have one.
    fn add_fee_output(dt: &mut DraftTransaction<Self>, amount: u64, network: &Self::Network)
    where
        Self: Target;

    /// Sets the amount of the fee output of `dt`, on targets that have one.
    fn set_fee(dt: &mut DraftTransaction<Self>, fee: u64)
    where
        Self: Target;

    /// The unsigned PST of `dt`, blinded on Elements.
    ///
    /// # Errors
    /// Returns a `DraftTransactionError` if `dt` can't be converted.
    fn extract_pst(dt: &DraftTransaction<Self>) -> Result<Self::Pst, DraftTransactionError>
    where
        Self: Target;

    /// Sets the final witness of input `input_index` of `pst`.
    fn set_final_witness(pst: &mut Self::Pst, input_index: usize, stack: Vec<Vec<u8>>)
    where
        Self: Target;

    /// The transaction of a finalized `pst`.
    ///
    /// # Errors
    /// Returns a `DraftTransactionError` if the transaction can't be extracted.
    fn extract_tx(pst: &Self::Pst) -> Result<Self::Transaction, DraftTransactionError>
    where
        Self: Target;

    /// The weight of `tx` that fees are priced on.
    fn fee_weight(tx: &Self::Transaction) -> usize
    where
        Self: Target;
}

/// What the wallet reads from a target's partial input.
#[doc(hidden)]
#[allow(unreachable_pub)]
pub trait PartialInputHooks<T: Target> {
    /// The amount this input brings in to pay the fee on `network`, `None` when the amount is
    /// unknown.
    fn fee_amount(&self, network: &T::Network) -> Option<u64>;
}

/// What the wallet reads from a target's partial output.
#[doc(hidden)]
#[allow(unreachable_pub)]
pub trait PartialOutputHooks<T: Target> {
    /// The amount this output takes from what pays the fee on `network`.
    fn fee_amount(&self, network: &T::Network) -> u64;
}
