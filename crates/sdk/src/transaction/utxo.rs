use crate::target::Target;

use super::error::UtxoError;

/// An unspent output on target `T`, for code generic over the target.
pub trait Utxo<T: Target>: Sized {
    /// A UTXO of `amount` with an explicit amount, locked by `script`. On Elements the asset is
    /// the policy asset of `network`.
    fn explicit(outpoint: T::OutPoint, script: T::Script, amount: u64, network: &T::Network) -> Self;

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
