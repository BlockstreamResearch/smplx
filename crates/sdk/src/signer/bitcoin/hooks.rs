use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::secp256k1::ecdsa;
use simplicityhl::simplicity::bitcoin::sighash::SighashCache;
use simplicityhl::simplicity::bitcoin::{Psbt, PublicKey};

use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::signer::hooks::SignerHooks;
use crate::target::Bitcoin;

impl SignerHooks for Bitcoin {
    fn sign_native_inputs(
        signer: &Signer<Bitcoin>,
        pst: &Psbt,
        inputs: &[(usize, Option<&DerivationPath>)],
    ) -> Result<Vec<(PublicKey, ecdsa::Signature)>, SignerError> {
        let mut sighash_cache = SighashCache::new(&pst.unsigned_tx);

        inputs
            .iter()
            .map(|(input_index, derivation_path)| {
                signer.sign_input_with(pst, &mut sighash_cache, *input_index, *derivation_path)
            })
            .collect()
    }
}
