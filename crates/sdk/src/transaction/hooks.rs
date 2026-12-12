use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::target::Target;

use super::core::FinalTransaction;
use super::error::{FinalTransactionError, PartialInputError, UtxoError};

/// Where transactions differ between targets: the balance rule, the input check, the fee output
/// and the PST.
#[doc(hidden)]
pub trait TransactionHooks {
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

/// What generic code reads from a target's UTXO.
#[doc(hidden)]
pub trait UtxoHooks<T: Target> {
    /// The outpoint of this UTXO.
    fn outpoint(&self) -> T::OutPoint;

    /// The transaction that created this UTXO.
    fn txid(&self) -> T::Txid;

    /// The amount of this UTXO.
    ///
    /// # Errors
    /// Returns a `UtxoError` if the amount is unknown.
    fn amount(&self) -> Result<u64, UtxoError>;

    /// An input spending this UTXO.
    fn into_input(self) -> T::PartialInput;
}

/// What generic code reads from a target's partial input.
#[doc(hidden)]
pub trait PartialInputHooks<T: Target> {
    /// The outpoint this input spends.
    fn outpoint(&self) -> T::OutPoint;

    /// The path of the key that signs this input, relative to the account path.
    fn derivation_path(&self) -> Option<&DerivationPath>;

    /// The amount this input brings in to pay the fee on `network`, `None` when the amount is
    /// unknown.
    fn fee_amount(&self, network: &T::Network) -> Option<u64>;
}

/// What generic code builds and changes in a target's partial output.
#[doc(hidden)]
pub trait PartialOutputHooks<T: Target> {
    /// An output paying `amount` of the fee currency on `network` to `to`.
    fn new_payment(to: T::Script, amount: u64, network: &T::Network) -> Self;

    /// The amount this output takes from what pays the fee on `network`.
    fn fee_amount(&self, network: &T::Network) -> u64;

    /// The amount this output pays, to change in place.
    fn amount_mut(&mut self) -> &mut u64;
}
