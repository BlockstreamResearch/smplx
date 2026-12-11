use std::ops::Deref;

use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::secp256k1_zkp::ecdsa;
use simplicityhl::elements::{Script, Transaction};

use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::DerivationPath;
use elements_miniscript::elements::sighash::SighashCache;
use elements_miniscript::psbt::PsbtExt;

use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::target::Elements;

impl Signer<Elements> {
    pub(super) fn sign_input_with(
        &self,
        pst: &PartiallySignedTransaction,
        sighash_cache: &mut SighashCache<impl Deref<Target = Transaction>>,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<(PublicKey, ecdsa::Signature), SignerError> {
        let message = pst
            .sighash_msg(
                input_index,
                sighash_cache,
                None,
                self.descriptor.get_network().genesis_block_hash(),
            )?
            .to_secp_msg();

        let private_key = self.get_private_key_at(derivation_path)?;
        let public_key = private_key.public_key(&self.secp);

        let script_pubkey = pst.inputs()[input_index]
            .witness_utxo
            .as_ref()
            .map(|utxo| &utxo.script_pubkey);

        if let Some(script_pubkey) = script_pubkey.filter(|script| script.is_v0_p2wpkh())
            && *script_pubkey != Script::new_v0_wpkh(&public_key.wpubkey_hash().expect("the key is compressed"))
        {
            return Err(SignerError::KeyMismatch(input_index));
        }

        let signature = self.secp.sign_ecdsa_low_r(&message, &private_key.inner);

        Ok((public_key, signature))
    }
}
