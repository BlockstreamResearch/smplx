use std::ops::Deref;

use simplicityhl::elements::Address;
use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::secp256k1_zkp::ecdsa;
use simplicityhl::elements::{Script, Transaction};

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
        let message = pst
            .sighash_msg(input_index, sighash_cache, None, self.network.genesis_block_hash())
            .map_err(|e| SignerError::SighashConstruction(e.to_string()))?
            .to_secp_msg();

        let private_key = self.get_private_key_at(derivation_path)?;
        let public_key = private_key.public_key(&self.secp);

        let key_script = Script::new_v0_wpkh(&public_key.wpubkey_hash().expect("the key is compressed"));

        if pst.inputs()[input_index]
            .witness_utxo
            .as_ref()
            .is_none_or(|utxo| utxo.script_pubkey != key_script)
        {
            return Err(SignerError::KeyMismatch(input_index));
        }

        let signature = self.secp.sign_ecdsa_low_r(&message, &private_key.inner);

        Ok((public_key, signature))
    }
}
