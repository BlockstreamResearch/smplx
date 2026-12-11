use std::str::FromStr;

use simplicityhl::elements::Address;
use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::secp256k1_zkp::ecdsa;
use simplicityhl::simplicity::bitcoin::secp256k1::SECP256K1;

use elements_miniscript::bitcoin::bip32::DerivationPath;
use elements_miniscript::bitcoin::{PrivateKey, PublicKey};
use elements_miniscript::elements::sighash::SighashCache;
use elements_miniscript::slip77::MasterBlindingKey;

#[cfg(feature = "provider")]
use crate::elements::UTXO;
use crate::elements::{ChangeOutput, ElementsNetwork, FinalTransaction, PartialOutput};
use crate::signer::core::{PLACEHOLDER_FEE, Signer};
use crate::signer::error::SignerError;
use crate::signer::hooks::SignerHooks;
use crate::target::{Elements, Target};

use super::core::Blinding;

/// Discounted weight of a native input with its signature.
const NATIVE_INPUT_WEIGHT: usize = 274;

impl SignerHooks for Elements {
    type Blinding = Blinding;

    /// The account path, `m/84h/1776h/0h` on mainnet and `m/84h/1h/0h` elsewhere.
    fn account_path(network: &ElementsNetwork) -> DerivationPath {
        let coin_type = if network.is_mainnet() { 1776 } else { 1 };

        DerivationPath::from_str(&format!("m/84h/{coin_type}h/0h")).expect("the account path is valid")
    }

    fn address(public_key: &PublicKey, network: &ElementsNetwork) -> Address {
        Address::p2wpkh(public_key, None, network.address_params())
    }

    fn blinding(seed: &[u8], address: &Address, network: &ElementsNetwork) -> Blinding {
        let blinding_key = MasterBlindingKey::from_seed(seed).blinding_private_key(&address.script_pubkey());
        let confidential_address = address.to_confidential(blinding_key.public_key(SECP256K1));

        Blinding {
            key: PrivateKey::new(blinding_key, *network),
            confidential_address,
        }
    }

    fn sign_native_inputs(
        signer: &Signer<Elements>,
        pst: &PartiallySignedTransaction,
        inputs: &[(usize, Option<&DerivationPath>)],
    ) -> Result<Vec<(PublicKey, ecdsa::Signature)>, SignerError> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }

        let tx = pst.extract_tx()?;
        let mut sighash_cache = SighashCache::new(&tx);

        inputs
            .iter()
            .map(|(input_index, derivation_path)| {
                signer.sign_input_with(pst, &mut sighash_cache, *input_index, *derivation_path)
            })
            .collect()
    }

    #[cfg(feature = "provider")]
    fn fetch_utxos(signer: &Signer<Elements>) -> Result<Vec<UTXO>, SignerError> {
        signer.get_utxos_filter(&|_| true, &|_| true)
    }

    #[cfg(feature = "provider")]
    fn funding_utxos(signer: &Signer<Elements>, tx: &FinalTransaction) -> Result<Vec<UTXO>, SignerError> {
        let mut utxos = signer.get_utxos_asset(signer.network.policy_asset())?;

        // An explicit change target can't balance a confidential input unless another output is confidential
        if tx.change().is_some_and(|change| change.blinding_key.is_none()) && !tx.needs_blinding() {
            utxos.retain(UTXO::is_explicit);
        }

        Ok(utxos)
    }

    fn native_input_weight() -> usize {
        NATIVE_INPUT_WEIGHT
    }

    fn change_output(signer: &Signer<Elements>, tx: &FinalTransaction) -> Result<PartialOutput, SignerError> {
        // The caller supplies the change target
        let change = match tx.change() {
            Some(target) => target.clone(),
            None => ChangeOutput::new(signer.get_address().script_pubkey())
                .with_blinding_key(signer.get_blinding_public_key()),
        };

        // A confidential input with an explicit change target and no blinded
        // output cannot be balanced, which the node rejects with `bad-txns-in-ne-out`.
        if tx.has_confidential_input() && !tx.needs_blinding() && change.blinding_key.is_none() {
            return Err(SignerError::ConfidentialInputWithoutBlindedOutput);
        }

        let mut change_output =
            PartialOutput::new(change.script_pubkey, PLACEHOLDER_FEE, signer.network.policy_asset());

        if let Some(blinding_key) = change.blinding_key {
            change_output = change_output.with_blinding_key(blinding_key);
        }

        Ok(change_output)
    }

    fn change_minimum(change: &PartialOutput) -> u64 {
        if change.blinding_key.is_some() {
            Elements::MIN_FEE
        } else {
            Elements::DUST_THRESHOLD
        }
    }

    fn change_needed(tx: &FinalTransaction, change_index: usize) -> bool {
        let blinded_without_change = tx
            .outputs()
            .iter()
            .enumerate()
            .filter(|(index, output)| *index != change_index && output.blinding_key.is_some())
            .count();

        // Explicit change can always be dropped.
        tx.outputs()[change_index].blinding_key.is_some()
            && if tx.has_confidential_input() {
                // Change is the only confidential output -> must stay
                blinded_without_change == 0
            } else {
                // There is another confidential output -> must stay to preserve privacy
                blinded_without_change == 1
            }
    }

    fn check_strict_fee(tx: &FinalTransaction) -> Result<(), SignerError> {
        let blinded_outputs = tx
            .outputs()
            .iter()
            .filter(|output| output.blinding_key.is_some())
            .count();

        if tx.has_confidential_input() && blinded_outputs == 0 {
            return Err(SignerError::ConfidentialInputWithoutBlindedOutput);
        }

        if !tx.has_confidential_input() && blinded_outputs == 1 {
            return Err(SignerError::SingleBlindedOutput);
        }

        Ok(())
    }
}
