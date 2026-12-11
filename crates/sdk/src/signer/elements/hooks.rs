use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::secp256k1_zkp::ecdsa;

use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::DerivationPath;
use elements_miniscript::elements::sighash::SighashCache;

use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::signer::hooks::SignerHooks;
use crate::target::Elements;

impl SignerHooks for Elements {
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
}
