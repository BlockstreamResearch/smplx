use std::str::FromStr;

use simplicityhl::elements::Address;
use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::secp256k1_zkp::ecdsa;

use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::DerivationPath;
use elements_miniscript::elements::sighash::SighashCache;
use elements_miniscript::slip77::MasterBlindingKey;

use crate::elements::ElementsNetwork;
use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::signer::hooks::SignerHooks;
use crate::target::Elements;

impl SignerHooks for Elements {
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

#[cfg(test)]
mod tests {
    use crate::elements::{ElementsNetwork, Signer};
    use crate::utils::TEST_MNEMONIC;

    #[test]
    fn address_is_the_bip84_test_network_address() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, ElementsNetwork::LiquidTestnet);

        assert_eq!(
            signer.get_address().to_string(),
            "tex1q6rz28mcfaxtmd6v789l9rrlrusdprr9p634wu8"
        );
    }
}
