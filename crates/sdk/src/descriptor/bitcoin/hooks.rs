use std::str::FromStr;

use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::{Address, CompressedPublicKey, Network, PublicKey};

use crate::bitcoin::BitcoinNetwork;
use crate::descriptor::hooks::DescriptorHooks;
use crate::target::Bitcoin;

impl DescriptorHooks for Bitcoin {
    type MasterBlindingKey = ();

    fn master_blinding_key(_seed: &[u8]) {}

    /// The BIP84 account path for test networks, `m/84h/1h/0h`, since every Bitcoin network is one.
    fn account_path(_network: &BitcoinNetwork) -> DerivationPath {
        DerivationPath::from_str("m/84h/1h/0h").expect("the account path is valid")
    }

    fn address(public_key: &PublicKey, network: &BitcoinNetwork) -> Address {
        let public_key = CompressedPublicKey::try_from(*public_key).expect("derived keys are compressed");

        Address::p2wpkh(&public_key, Network::from(*network))
    }
}
