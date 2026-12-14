use std::borrow::Borrow;

use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::psbt::PsbtSighashType;
use simplicityhl::simplicity::bitcoin::secp256k1::ecdsa;
use simplicityhl::simplicity::bitcoin::sighash::SighashCache;
use simplicityhl::simplicity::bitcoin::{EcdsaSighashType, Psbt, PublicKey, ScriptBuf, Transaction};

use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::target::Bitcoin;

impl Signer<Bitcoin> {
    pub(super) fn sign_input_with(
        &self,
        pst: &Psbt,
        sighash_cache: &mut SighashCache<impl Borrow<Transaction>>,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<(PublicKey, ecdsa::Signature), SignerError> {
        let private_key = self.get_private_key_at(derivation_path)?;
        let public_key = private_key.public_key(&self.secp);

        let key_script = ScriptBuf::new_p2wpkh(&public_key.wpubkey_hash().expect("the key is compressed"));

        // Before the sighash, which panics on an input with a malformed `non_witness_utxo`
        if pst.inputs.get(input_index).is_some_and(|input| {
            input
                .witness_utxo
                .as_ref()
                .is_none_or(|utxo| utxo.script_pubkey != key_script)
        }) {
            return Err(SignerError::KeyMismatch(input_index));
        }

        if pst.inputs.get(input_index).is_some_and(|input| {
            input
                .sighash_type
                .is_some_and(|sighash_type| sighash_type != PsbtSighashType::from(EcdsaSighashType::All))
        }) {
            return Err(SignerError::UnsupportedSighashType(input_index));
        }

        let (message, _) = pst
            .sighash_ecdsa(input_index, sighash_cache)
            .map_err(|e| SignerError::SighashConstruction(e.to_string()))?;

        let signature = self.secp.sign_ecdsa_low_r(&message, &private_key.inner);

        Ok((public_key, signature))
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use simplicityhl::simplicity::bitcoin::absolute::LockTime;
    use simplicityhl::simplicity::bitcoin::hashes::Hash;
    use simplicityhl::simplicity::bitcoin::secp256k1::{Message, SECP256K1};
    use simplicityhl::simplicity::bitcoin::transaction::Version;
    use simplicityhl::simplicity::bitcoin::{Amount, OutPoint, Txid};

    use crate::bitcoin::{BitcoinNetwork, FinalTransaction, PartialInput, PartialOutput, Signer, Utxo};

    use crate::utils::TEST_MNEMONIC;

    use super::*;

    fn spend(signer: &Signer) -> Psbt {
        let utxo = Utxo::new(
            OutPoint::new(Txid::from_byte_array([0x01; 32]), 0),
            signer.get_address().script_pubkey(),
            100_000,
        );
        let mut ft = FinalTransaction::new();

        ft.add_input(PartialInput::new(utxo), None);
        ft.add_output(PartialOutput::new(ScriptBuf::new(), 99_000));

        ft.extract_psbt()
    }

    #[test]
    fn native_input_signature_is_over_the_bip143_sighash() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);
        let psbt = spend(&signer);

        let (public_key, signature) = signer.sign_input(&psbt, 0, None).unwrap();

        let sighash = SighashCache::new(&psbt.unsigned_tx)
            .p2wpkh_signature_hash(
                0,
                &signer.get_address().script_pubkey(),
                Amount::from_sat(100_000),
                EcdsaSighashType::All,
            )
            .unwrap();

        assert_eq!(public_key, signer.get_ecdsa_public_key());
        assert!(
            SECP256K1
                .verify_ecdsa(&Message::from(sighash), &signature, &public_key.inner)
                .is_ok()
        );
    }

    #[test]
    fn input_without_witness_utxo_is_a_key_mismatch() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);
        let mut psbt = spend(&signer);

        psbt.inputs[0].witness_utxo = None;
        psbt.inputs[0].non_witness_utxo = Some(Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: Vec::new(),
            output: Vec::new(),
        });

        assert!(matches!(
            signer.sign_input(&psbt, 0, None),
            Err(SignerError::KeyMismatch(0))
        ));
    }

    #[test]
    fn sighash_type_other_than_all_is_rejected() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);
        let mut psbt = spend(&signer);

        psbt.inputs[0].sighash_type = Some(PsbtSighashType::from(EcdsaSighashType::NonePlusAnyoneCanPay));

        assert!(matches!(
            signer.sign_input(&psbt, 0, None),
            Err(SignerError::UnsupportedSighashType(0))
        ));

        psbt.inputs[0].sighash_type = Some(PsbtSighashType::from(EcdsaSighashType::All));

        assert!(signer.sign_input(&psbt, 0, None).is_ok());
    }

    #[test]
    fn wrong_derivation_path_is_a_key_mismatch() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);
        let psbt = spend(&signer);
        let path = DerivationPath::from_str("0/7").unwrap();

        assert!(matches!(
            signer.sign_input(&psbt, 0, Some(&path)),
            Err(SignerError::KeyMismatch(0))
        ));
    }
}
