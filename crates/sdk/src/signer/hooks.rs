use simplicityhl::elements::secp256k1_zkp::ecdsa;

use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::target::Target;

use super::core::Signer;
use super::error::SignerError;

/// Where signers differ between targets: the master blinding key, the account path, the address
/// and native signatures.
#[doc(hidden)]
pub trait SignerHooks {
    /// The key the signer derives its blinding keys from: the SLIP-77 master blinding key on
    /// Elements.
    type MasterBlindingKey: Clone + Send + Sync;

    /// The master blinding key derived from `seed`.
    fn master_blinding_key(seed: &[u8]) -> Self::MasterBlindingKey;

    /// The account path of the keys on `network`.
    fn account_path(network: &Self::Network) -> DerivationPath
    where
        Self: Target;

    /// The address `public_key` owns.
    fn address(public_key: &PublicKey, network: &Self::Network) -> Self::Address
    where
        Self: Target;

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
