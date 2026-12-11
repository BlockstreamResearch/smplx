use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::target::Target;

/// Where descriptors differ between targets: the master blinding key, the account path and the
/// address.
#[doc(hidden)]
pub trait DescriptorHooks {
    /// The key the descriptor derives its blinding keys from: the SLIP-77 master blinding key on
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
}
