use std::str::FromStr;

use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::secp256k1::ecdsa;
use simplicityhl::simplicity::bitcoin::sighash::SighashCache;
use simplicityhl::simplicity::bitcoin::{Address, CompressedPublicKey, Network, Psbt, PublicKey};

use crate::bitcoin::BitcoinNetwork;
use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::signer::hooks::SignerHooks;
use crate::target::Bitcoin;

impl SignerHooks for Bitcoin {
    type MasterBlindingKey = ();

    fn master_blinding_key(_seed: &[u8]) {}

    /// Every `BitcoinNetwork` is a test network, so the account is BIP84's `m/84h/1h/0h`.
    fn account_path(_network: &BitcoinNetwork) -> DerivationPath {
        DerivationPath::from_str("m/84h/1h/0h").expect("the account path is valid")
    }

    fn address(public_key: &PublicKey, network: &BitcoinNetwork) -> Address {
        let public_key = CompressedPublicKey::try_from(*public_key).expect("derived keys are compressed");

        Address::p2wpkh(&public_key, Network::from(*network))
    }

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

#[cfg(test)]
mod tests {
    use crate::bitcoin::{BitcoinNetwork, Signer};
    use crate::utils::TEST_MNEMONIC;

    #[test]
    fn address_is_the_bip84_test_network_address() {
        let signer = Signer::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Signet);

        assert_eq!(
            signer.get_address().to_string(),
            "tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl"
        );
    }
}
