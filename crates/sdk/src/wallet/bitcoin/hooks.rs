#[cfg(feature = "provider")]
use crate::bitcoin::UTXO;
use crate::bitcoin::{FinalTransaction, PartialOutput};
use crate::target::{Bitcoin, Target};
use crate::wallet::core::Wallet;
use crate::wallet::error::WalletError;
use crate::wallet::hooks::WalletHooks;

// The rest of the Bitcoin wallet is the next part of step 2e. Until then, completing a transaction
// on a `Wallet<Bitcoin>` reaches these `todo!`s. Signing with `sign_tx` already works.
impl WalletHooks for Bitcoin {
    #[cfg(feature = "provider")]
    fn fetch_utxos(_wallet: &Wallet<Bitcoin>) -> Result<Vec<UTXO>, WalletError> {
        todo!("Bitcoin wallet")
    }

    #[cfg(feature = "provider")]
    fn funding_utxos(_wallet: &Wallet<Bitcoin>, _tx: &FinalTransaction) -> Result<Vec<UTXO>, WalletError> {
        todo!("Bitcoin wallet")
    }

    fn native_input_weight() -> usize {
        todo!("Bitcoin wallet")
    }

    fn change_output(_wallet: &Wallet<Bitcoin>, _tx: &FinalTransaction) -> Result<PartialOutput, WalletError> {
        todo!("Bitcoin wallet")
    }

    fn change_minimum(_change: &PartialOutput) -> u64 {
        Bitcoin::DUST_THRESHOLD
    }

    fn change_needed(_tx: &FinalTransaction, _change_index: usize) -> bool {
        false
    }

    fn check_strict_fee(_tx: &FinalTransaction) -> Result<(), WalletError> {
        Ok(())
    }
}
