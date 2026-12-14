use std::ops::Deref;

use simplicityhl::elements::Address;
use simplicityhl::elements::pset::{PartiallySignedTransaction, PsbtSighashType};
use simplicityhl::elements::secp256k1_zkp::ecdsa;
use simplicityhl::elements::{EcdsaSighashType, Script, Transaction};

use elements_miniscript::bitcoin::bip32::DerivationPath;
use elements_miniscript::bitcoin::{PrivateKey, PublicKey};
use elements_miniscript::elements::sighash::SighashCache;
use elements_miniscript::psbt::PsbtExt;

use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::target::Elements;

impl Signer<Elements> {
    /// The address with its SLIP-77 blinding key. Funds sent here arrive confidential.
    #[must_use]
    pub fn get_confidential_address(&self) -> Address {
        self.address.to_confidential(self.get_blinding_public_key().inner)
    }

    /// The public key of [`Signer::get_blinding_private_key`].
    #[must_use]
    pub fn get_blinding_public_key(&self) -> PublicKey {
        self.get_blinding_private_key().public_key(&self.secp)
    }

    /// The private key that blinds and unblinds the address's outputs, derived from the master
    /// SLIP-77 key and the address's script. It can't spend.
    #[must_use]
    pub fn get_blinding_private_key(&self) -> PrivateKey {
        let key = self
            .master_blinding_key
            .blinding_private_key(&self.address.script_pubkey());

        PrivateKey::new(key, self.network)
    }

    pub(super) fn sign_input_with(
        &self,
        pst: &PartiallySignedTransaction,
        sighash_cache: &mut SighashCache<impl Deref<Target = Transaction>>,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<(PublicKey, ecdsa::Signature), SignerError> {
        let private_key = self.get_private_key_at(derivation_path)?;
        let public_key = private_key.public_key(&self.secp);

        let key_script = Script::new_v0_wpkh(&public_key.wpubkey_hash().expect("the key is compressed"));

        // Before the sighash, which panics on an input with a malformed `non_witness_utxo`
        if pst.inputs().get(input_index).is_some_and(|input| {
            input
                .witness_utxo
                .as_ref()
                .is_none_or(|utxo| utxo.script_pubkey != key_script)
        }) {
            return Err(SignerError::KeyMismatch(input_index));
        }

        if pst.inputs().get(input_index).is_some_and(|input| {
            input
                .sighash_type
                .is_some_and(|sighash_type| sighash_type != PsbtSighashType::from(EcdsaSighashType::All))
        }) {
            return Err(SignerError::UnsupportedSighashType(input_index));
        }

        Self::check_spent_outputs(pst)?;

        let message = pst
            .sighash_msg(input_index, sighash_cache, None, self.network.genesis_block_hash())
            .map_err(|e| SignerError::SighashConstruction(e.to_string()))?
            .to_secp_msg();

        let signature = self.secp.sign_ecdsa_low_r(&message, &private_key.inner);

        Ok((public_key, signature))
    }

    /// Checks that the `non_witness_utxo` of every input has the spent output. The sighash commits
    /// to every spent output, and elements-miniscript panics on a missing one.
    fn check_spent_outputs(pst: &PartiallySignedTransaction) -> Result<(), SignerError> {
        let malformed = pst.inputs().iter().position(|input| {
            input.witness_utxo.is_none()
                && input
                    .non_witness_utxo
                    .as_ref()
                    .is_some_and(|tx| tx.output.get(input.previous_output_index as usize).is_none())
        });

        match malformed {
            Some(index) => Err(SignerError::SighashConstruction(format!(
                "input {index} spends an output its `non_witness_utxo` doesn't have"
            ))),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::elements::{LockTime, OutPoint, Txid};

    use crate::elements::{ElementsNetwork, FinalTransaction, PartialInput, PartialOutput, Signer, Utxo};
    use crate::utils::TEST_MNEMONIC;

    use super::*;

    /// A PSET spending `vouts` outputs of the signer.
    fn spend(signer: &Signer, vouts: u32) -> PartiallySignedTransaction {
        let network = signer.get_network();
        let mut ft = FinalTransaction::new();

        for vout in 0..vouts {
            let utxo = Utxo::explicit(
                OutPoint::new(Txid::from_byte_array([0x01; 32]), vout),
                signer.get_address().script_pubkey(),
                100_000,
                network.policy_asset(),
            );

            ft.add_input(PartialInput::new(utxo), None);
        }

        ft.add_output(PartialOutput::new(Script::new(), 99_000, network.policy_asset()));

        ft.extract_pset().unwrap().0
    }

    /// Replaces the spent output of input `index` with a `non_witness_utxo` that has no outputs.
    fn malform(pst: &mut PartiallySignedTransaction, index: usize) {
        let input = &mut pst.inputs_mut()[index];

        input.witness_utxo = None;
        input.non_witness_utxo = Some(Transaction {
            version: 2,
            lock_time: LockTime::ZERO,
            input: Vec::new(),
            output: Vec::new(),
        });
    }

    #[test]
    fn input_without_witness_utxo_is_a_key_mismatch() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, ElementsNetwork::default_regtest());

        let mut pst = spend(&signer, 1);

        malform(&mut pst, 0);

        assert!(matches!(
            signer.sign_input(&pst, 0, None),
            Err(SignerError::KeyMismatch(0))
        ));
    }

    #[test]
    fn sighash_type_other_than_all_is_rejected() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, ElementsNetwork::default_regtest());
        let mut pst = spend(&signer, 1);

        pst.inputs_mut()[0].sighash_type = Some(PsbtSighashType::from(EcdsaSighashType::NonePlusAnyoneCanPay));

        assert!(matches!(
            signer.sign_input(&pst, 0, None),
            Err(SignerError::UnsupportedSighashType(0))
        ));

        pst.inputs_mut()[0].sighash_type = Some(PsbtSighashType::from(EcdsaSighashType::All));

        assert!(signer.sign_input(&pst, 0, None).is_ok());
    }

    #[test]
    fn malformed_other_input_is_an_error() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, ElementsNetwork::default_regtest());

        let mut pst = spend(&signer, 2);

        malform(&mut pst, 1);

        assert!(matches!(
            signer.sign_input(&pst, 0, None),
            Err(SignerError::SighashConstruction(_))
        ));
    }
}
