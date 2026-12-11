#[cfg(feature = "provider")]
use crate::bitcoin::UTXO;
use crate::bitcoin::{FinalTransaction, PartialOutput};
use crate::target::{Bitcoin, Target};
use crate::wallet::core::Wallet;
use crate::wallet::error::WalletError;
use crate::wallet::hooks::WalletHooks;

// The Bitcoin wallet is step 2e. Until then, nothing reaches these hooks: no `Signer<Bitcoin>` or
// `Wallet<Bitcoin>` can be built while `account_path` is a `todo!`.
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
