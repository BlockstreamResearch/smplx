use simplicityhl::elements::secp256k1_zkp::ecdsa;

use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::target::Target;

use super::core::Signer;
use super::error::SignerError;

/// Where signers differ between targets: native signatures.
#[doc(hidden)]
pub trait SignerHooks {
    /// The public key and ECDSA signature of each P2WPKH input in `inputs`, by index and
    /// derivation path, in order.
    ///
    /// # Errors
    /// Returns a `SignerError` if a sighash can't be computed or a key doesn't own its input.
    fn sign_native_inputs(
        signer: &Signer<Self>,
        pst: &Self::Pst,
        inputs: &[(usize, Option<&DerivationPath>)],
    ) -> Result<Vec<(PublicKey, ecdsa::Signature)>, SignerError>
    where
        Self: Target;
}
