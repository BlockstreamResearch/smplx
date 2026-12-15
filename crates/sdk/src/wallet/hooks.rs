use crate::target::Target;
use crate::transaction::DraftTransaction;

use super::core::Wallet;
use super::error::WalletError;

/// Where wallets differ between targets: the UTXOs that fund a transaction, and the change.
#[doc(hidden)]
pub trait WalletHooks {
    /// Every UTXO of the wallet's address.
    ///
    /// # Errors
    /// Returns a `WalletError` if querying the provider fails.
    #[cfg(feature = "provider")]
    fn fetch_utxos(wallet: &Wallet<Self>) -> Result<Vec<Self::Utxo>, WalletError>
    where
        Self: Target;

    /// The wallet's UTXOs that can pay the fee of `dt`.
    ///
    /// # Errors
    /// Returns a `WalletError` if querying the provider fails.
    #[cfg(feature = "provider")]
    fn funding_utxos(wallet: &Wallet<Self>, dt: &DraftTransaction<Self>) -> Result<Vec<Self::Utxo>, WalletError>
    where
        Self: Target;

    /// The weight of a native input with its signature, as counted in the fee weight.
    fn native_input_weight() -> usize;

    /// The change output of `dt`, paying a placeholder amount.
    ///
    /// # Errors
    /// Returns a `WalletError` if no change output can balance `dt`.
    fn change_output(wallet: &Wallet<Self>, dt: &DraftTransaction<Self>) -> Result<Self::PartialOutput, WalletError>
    where
        Self: Target;

    /// The smallest amount `change` may pay.
    fn change_minimum(change: &Self::PartialOutput) -> u64
    where
        Self: Target;

    /// Whether the change output at `change_index` must stay even when it is too small.
    fn change_needed(dt: &DraftTransaction<Self>, change_index: usize) -> bool
    where
        Self: Target;

    /// Checks that `dt` can pay its whole surplus as the fee, with no change output.
    ///
    /// # Errors
    /// Returns a `WalletError` if `dt` needs a change output.
    fn check_strict_fee(dt: &DraftTransaction<Self>) -> Result<(), WalletError>
    where
        Self: Target;

    /// Checks that nodes accept the shape of the completed `dt`.
    ///
    /// # Errors
    /// Returns a `WalletError` if `dt` has no outputs or is too small to relay.
    fn check_completed(dt: &DraftTransaction<Self>) -> Result<(), WalletError>
    where
        Self: Target;
}
