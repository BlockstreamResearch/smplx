use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::{Address, PublicKey};

use crate::bitcoin::BitcoinNetwork;
use crate::descriptor::hooks::DescriptorHooks;
use crate::target::Bitcoin;

// The Bitcoin descriptor is step 2e. Until then, nothing reaches these hooks: a `Signer<Bitcoin>`
// can't be built without `address`.
impl DescriptorHooks for Bitcoin {
    type MasterBlindingKey = ();

    fn master_blinding_key(_seed: &[u8]) {}

    fn account_path(_network: &BitcoinNetwork) -> DerivationPath {
        todo!("Bitcoin descriptor")
    }

    fn address(_public_key: &PublicKey, _network: &BitcoinNetwork) -> Address {
        todo!("Bitcoin descriptor")
    }
}
