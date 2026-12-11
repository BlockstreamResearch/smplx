use std::str::FromStr;

use simplicityhl::elements::Address;

use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::DerivationPath;
use elements_miniscript::slip77::MasterBlindingKey;

use crate::descriptor::hooks::DescriptorHooks;
use crate::elements::ElementsNetwork;
use crate::target::Elements;

impl DescriptorHooks for Elements {
    type MasterBlindingKey = MasterBlindingKey;

    fn master_blinding_key(seed: &[u8]) -> MasterBlindingKey {
        MasterBlindingKey::from_seed(seed)
    }

    /// The account path, `m/84h/1776h/0h` on mainnet and `m/84h/1h/0h` elsewhere.
    fn account_path(network: &ElementsNetwork) -> DerivationPath {
        let coin_type = if network.is_mainnet() { 1776 } else { 1 };

        DerivationPath::from_str(&format!("m/84h/{coin_type}h/0h")).expect("the account path is valid")
    }

    fn address(public_key: &PublicKey, network: &ElementsNetwork) -> Address {
        Address::p2wpkh(public_key, None, network.address_params())
    }
}
