#[cfg(feature = "provider")]
use crate::elements::Utxo;
use crate::elements::{ChangeOutput, DraftTransaction, PartialOutput};
use crate::target::{Elements, Target};
use crate::wallet::core::{PLACEHOLDER_FEE, Wallet};
use crate::wallet::error::WalletError;
use crate::wallet::hooks::WalletHooks;

/// Discounted weight of a native input with its signature.
const NATIVE_INPUT_WEIGHT: usize = 274;

/// The smallest explicit output Elements relays by default: the limit for P2PKH and P2SH (14 for
/// P2WPKH, 15 for P2TR).
const DUST_THRESHOLD: u64 = 22;

impl WalletHooks for Elements {
    #[cfg(feature = "provider")]
    fn fetch_utxos(wallet: &Wallet<Elements>) -> Result<Vec<Utxo>, WalletError> {
        wallet.get_utxos_filter(&|_| true, &|_| true)
    }

    #[cfg(feature = "provider")]
    fn funding_utxos(wallet: &Wallet<Elements>, dt: &DraftTransaction) -> Result<Vec<Utxo>, WalletError> {
        let mut utxos = wallet.get_utxos_asset(wallet.get_network().policy_asset())?;

        // An explicit change target can't balance a confidential input unless another output is confidential
        if dt.change().is_some_and(|change| change.blinding_key.is_none()) && !dt.needs_blinding() {
            utxos.retain(Utxo::is_explicit);
        }

        Ok(utxos)
    }

    fn native_input_weight() -> usize {
        NATIVE_INPUT_WEIGHT
    }

    fn change_output(wallet: &Wallet<Elements>, dt: &DraftTransaction) -> Result<PartialOutput, WalletError> {
        // The caller supplies the change target
        let change = match dt.change() {
            Some(target) => target.clone(),
            None => ChangeOutput::new(wallet.get_address().script_pubkey())
                .with_blinding_key(wallet.get_blinding_public_key()),
        };

        // A confidential input with an explicit change target and no blinded
        // output cannot be balanced, which the node rejects with `bad-txns-in-ne-out`.
        if dt.has_confidential_input() && !dt.needs_blinding() && change.blinding_key.is_none() {
            return Err(WalletError::ConfidentialInputWithoutBlindedOutput);
        }

        let mut change_output = PartialOutput::new(
            change.script_pubkey,
            PLACEHOLDER_FEE,
            wallet.get_network().policy_asset(),
        );

        if let Some(blinding_key) = change.blinding_key {
            change_output = change_output.with_blinding_key(blinding_key);
        }

        Ok(change_output)
    }

    fn change_minimum(change: &PartialOutput) -> u64 {
        if change.blinding_key.is_some() {
            Elements::MIN_FEE
        } else {
            DUST_THRESHOLD
        }
    }

    fn change_needed(dt: &DraftTransaction, change_index: usize) -> bool {
        let blinded_without_change = dt
            .outputs()
            .iter()
            .enumerate()
            .filter(|(index, output)| *index != change_index && output.blinding_key.is_some())
            .count();

        // Explicit change can always be dropped.
        dt.outputs()[change_index].blinding_key.is_some()
            && if dt.has_confidential_input() {
                // Change is the only confidential output -> must stay
                blinded_without_change == 0
            } else {
                // There is another confidential output -> must stay to preserve privacy
                blinded_without_change == 1
            }
    }

    fn check_strict_fee(dt: &DraftTransaction) -> Result<(), WalletError> {
        let blinded_outputs = dt
            .outputs()
            .iter()
            .filter(|output| output.blinding_key.is_some())
            .count();

        if dt.has_confidential_input() && blinded_outputs == 0 {
            return Err(WalletError::ConfidentialInputWithoutBlindedOutput);
        }

        if !dt.has_confidential_input() && blinded_outputs == 1 {
            return Err(WalletError::SingleBlindedOutput);
        }

        Ok(())
    }

    /// Nothing to check, as the fee output keeps a completed transaction from being empty.
    fn check_completed(_dt: &DraftTransaction) -> Result<(), WalletError> {
        Ok(())
    }
}
