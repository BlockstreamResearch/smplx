use crate::target::Target;

use super::core::{FinalInput, FinalTransaction};
use super::error::FinalTransactionError;

/// Where transactions differ between targets: outpoints, fee amounts and the balance rule.
#[doc(hidden)]
pub trait TransactionHooks {
    /// The outpoint `input` spends.
    fn input_outpoint(input: &Self::PartialInput) -> Self::OutPoint
    where
        Self: Target;

    /// The amount `input` brings in to pay the fee on `network`.
    ///
    /// # Errors
    /// Returns a `FinalTransactionError` if the amount is unknown.
    fn input_fee_amount(
        input: &FinalInput<Self>,
        input_index: usize,
        network: &Self::Network,
    ) -> Result<u64, FinalTransactionError>
    where
        Self: Target;

    /// The amount `output` takes from what pays the fee on `network`.
    fn output_fee_amount(output: &Self::PartialOutput, network: &Self::Network) -> u64
    where
        Self: Target;

    /// Whether `tx` balances, as [`FinalTransaction::is_balanced`] describes.
    ///
    /// # Errors
    /// Returns a `FinalTransactionError` if an input's amount is unknown.
    fn is_balanced(tx: &FinalTransaction<Self>) -> Result<bool, FinalTransactionError>
    where
        Self: Target;
}
