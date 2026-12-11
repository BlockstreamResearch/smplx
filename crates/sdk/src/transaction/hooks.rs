use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::target::Target;

use super::core::{FinalInput, FinalTransaction};
use super::error::{FinalTransactionError, PartialInputError, UtxoError};

/// Where transactions differ between targets: the model types, fee amounts, the balance rule, the
/// fee output and the PST.
#[doc(hidden)]
pub trait TransactionHooks {
    /// The outpoint of `utxo`.
    fn utxo_outpoint(utxo: &Self::Utxo) -> Self::OutPoint
    where
        Self: Target;

    /// The amount of `utxo`.
    ///
    /// # Errors
    /// Returns a `UtxoError` if the amount is unknown.
    fn utxo_amount(utxo: &Self::Utxo) -> Result<u64, UtxoError>
    where
        Self: Target;

    /// The transaction `outpoint` refers to.
    fn outpoint_txid(outpoint: Self::OutPoint) -> Self::Txid
    where
        Self: Target;

    /// An input spending `utxo`.
    fn utxo_input(utxo: Self::Utxo) -> Self::PartialInput
    where
        Self: Target;

    /// The outpoint `input` spends.
    fn input_outpoint(input: &Self::PartialInput) -> Self::OutPoint
    where
        Self: Target;

    /// The path of the key that signs `input`, relative to the account path.
    fn input_derivation_path(input: &Self::PartialInput) -> Option<&DerivationPath>
    where
        Self: Target;

    /// An output paying `amount` of the fee currency on `network` to `to`.
    fn payment_output(to: Self::Script, amount: u64, network: &Self::Network) -> Self::PartialOutput
    where
        Self: Target;

    /// The amount `output` pays, to change in place.
    fn output_amount_mut(output: &mut Self::PartialOutput) -> &mut u64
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

    /// Checks that the asset and amount of each input of `tx` are known.
    ///
    /// # Errors
    /// Returns a `PartialInputError` for the first input that fails.
    fn check_inputs(tx: &FinalTransaction<Self>) -> Result<(), PartialInputError>
    where
        Self: Target;

    /// Appends the fee output of `tx`, paying `amount` on `network`, on targets that have one.
    fn add_fee_output(tx: &mut FinalTransaction<Self>, amount: u64, network: &Self::Network)
    where
        Self: Target;

    /// Sets the amount of the fee output of `tx`, on targets that have one.
    fn set_fee(tx: &mut FinalTransaction<Self>, fee: u64)
    where
        Self: Target;

    /// The unsigned PST of `tx`, blinded on Elements.
    ///
    /// # Errors
    /// Returns a `FinalTransactionError` if `tx` can't be converted.
    fn extract_pst(tx: &FinalTransaction<Self>) -> Result<Self::Pst, FinalTransactionError>
    where
        Self: Target;

    /// Sets the final witness of input `input_index` of `pst`.
    fn set_final_witness(pst: &mut Self::Pst, input_index: usize, stack: Vec<Vec<u8>>)
    where
        Self: Target;

    /// The transaction of a finalized `pst`.
    ///
    /// # Errors
    /// Returns a `FinalTransactionError` if the transaction can't be extracted.
    fn extract_tx(pst: &Self::Pst) -> Result<Self::Transaction, FinalTransactionError>
    where
        Self: Target;

    /// The weight of `tx` that fees are priced on.
    fn fee_weight(tx: &Self::Transaction) -> usize
    where
        Self: Target;
}
