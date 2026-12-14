use bip39::{Mnemonic, WordCount};

use simplicityhl::elements::{AssetEntropy, AssetId, ContractHash, OutPoint, encode};
use simplicityhl::simplicity::Cost;
use simplicityhl::simplicity::bitcoin::Amount;
use simplicityhl::simplicity::bitcoin::secp256k1;
use simplicityhl::simplicity::hashes::{HashEngine, sha256};

use crate::program::ProgramError;
use crate::target::Target;

/// The weight units a Simplicity spend gets on top of its serialized witness stack:
/// `VALIDATION_WEIGHT_OFFSET` in the node.
const VALIDATION_WEIGHT_OFFSET: u64 = 50;

/// The BIP39 test mnemonic that the sdk's tests derive their keys from.
#[cfg(test)]
pub(crate) const TEST_MNEMONIC: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Generates a random mnemonic with 12 words.
///
/// # Panics
/// Panics if the underlying mnemonic generation fails (e.g. invalid word count configuration).
#[must_use]
pub fn random_mnemonic() -> String {
    let mnemonic = Mnemonic::generate(WordCount::Words12).expect("word count should be valid");

    mnemonic.to_string()
}

/// The fixed Taproot internal key that [`Program`](crate::program::Program) uses by default,
/// which nobody has the private key for.
///
/// # Panics
/// Panics if the hardcoded byte slice is not exactly 32 bytes or cannot be parsed into a valid `XOnlyPublicKey` (which should never happen statically).
#[must_use]
pub fn tr_unspendable_key() -> secp256k1::XOnlyPublicKey {
    secp256k1::XOnlyPublicKey::from_slice(&[
        0x50, 0x92, 0x9b, 0x74, 0xc1, 0xa0, 0x49, 0x54, 0xb7, 0x8b, 0x4b, 0x60, 0x35, 0xe9, 0x7a, 0x5e, 0x07, 0x8a,
        0x5a, 0x0f, 0x28, 0xec, 0x96, 0xd5, 0x47, 0xbf, 0xee, 0x9a, 0xce, 0x80, 0x3a, 0xc0,
    ])
    .expect("key should be valid")
}

/// The entropy of an asset issued by the input spending `outpoint`, with contract hash `entropy`.
#[must_use]
pub fn asset_entropy(outpoint: &OutPoint, entropy: [u8; 32]) -> AssetEntropy {
    let contract_hash = ContractHash::from_byte_array(entropy);
    AssetId::generate_asset_entropy(*outpoint, contract_hash)
}

/// Computes the BIP-340 tagged hash `sha256(sha256(tag) || sha256(tag) || data)`.
#[must_use]
pub fn tagged_hash(tag: &str, data: &[u8]) -> sha256::Hash {
    let tag = sha256::Hash::hash(tag.as_bytes());

    let mut eng = sha256::Hash::engine();
    eng.input(tag.as_byte_array());
    eng.input(tag.as_byte_array());
    eng.input(data);

    sha256::Hash::from_engine(eng)
}

/// `tagged_hash("TapData", data)`, the hash of a storage slot's hidden leaf in a program's
/// Taproot tree.
#[must_use]
pub fn tap_data_hash(data: &[u8]) -> sha256::Hash {
    tagged_hash("TapData", data)
}

/// The SHA-256 hash of a script's bytes, the `scripthash` that Esplora indexes outputs by.
#[must_use]
pub fn hash_script(script: &[u8]) -> [u8; 32] {
    sha256::Hash::hash(script).to_byte_array()
}

/// Converts Satoshi amount into BTC.
#[must_use]
pub fn sat2btc(sat: u64) -> f64 {
    Amount::from_sat(sat).to_btc()
}

/// Converts a whole number of coins into satoshis.
#[must_use]
pub fn btc2sat(btc: u64) -> u64 {
    Amount::from_int_btc(btc).to_sat()
}

/// Makes a Simplicity input's witness stack pay for the program's execution cost on target `T`.
///
/// Consensus accepts the spend only if the static cost of the pruned program (in milli weight units)
/// is at most 1000 times the serialized witness stack size plus 50. When the cost exceeds this
/// budget, Bitcoin puts the shortest all-zero padding item that covers the cost at the bottom of
/// `stack`, and Elements returns an error.
///
/// Pass the pruned program's `bounds().cost` and the witness stack the input will carry,
/// `[witness, program, cmr, control_block]`.
///
/// # Errors
/// Returns `ProgramError::InsufficientBudget` on Elements if the cost exceeds the witness budget,
/// and `ProgramError::CostAboveConsensusMax` on Bitcoin if the cost exceeds the consensus maximum.
pub fn fit_budget<T: Target>(cost: Cost, stack: &mut Vec<Vec<u8>>) -> Result<(), ProgramError> {
    if cost.is_budget_valid(stack) {
        return Ok(());
    }

    T::pad_witness_stack(cost, stack)
}

/// The witness budget of `stack`, in weight units: its serialized size plus `VALIDATION_WEIGHT_OFFSET`.
#[allow(clippy::ptr_arg)] // `encode::serialize` needs `Vec<Vec<u8>>` for the consensus encoding of a stack
pub(crate) fn witness_budget_wu(stack: &Vec<Vec<u8>>) -> u64 {
    encode::serialize(stack).len() as u64 + VALIDATION_WEIGHT_OFFSET
}

#[cfg(test)]
mod tests {
    use simplicityhl::elements::encode;
    use simplicityhl::simplicity::bitcoin::Weight;

    use crate::target::Elements;

    use super::*;

    #[test]
    fn generates_mnemonic() {
        let _ = random_mnemonic();
    }

    #[test]
    fn tagged_hash_doubles_the_tag_digest() {
        let data = [0x42_u8; 32];
        let tag_digest = sha256::Hash::hash(b"OracleNetworkV1/Price").to_byte_array();
        let preimage = [tag_digest.as_slice(), &tag_digest, &data].concat();

        assert_eq!(
            tagged_hash("OracleNetworkV1/Price", &data),
            sha256::Hash::hash(&preimage)
        );
    }

    #[test]
    fn tap_data_hash_is_tagged_with_tap_data() {
        let data = b"payload";

        assert_eq!(tap_data_hash(data), tagged_hash("TapData", data));
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn asset_entropy_and_unit_conversions_are_deterministic() {
        // Elements Core 0.17 reference vector (also in rust-elements issuance tests).
        let outpoint = "05a047c98e82a848dee94efcf32462b065198bebf2404d201ba2e06db30b28f4:0"
            .parse()
            .unwrap();

        assert_eq!(
            asset_entropy(&outpoint, [0; 32]).to_string(),
            "746f447f691323502cad2ef646f932613d37a83aeaa2133185b316648df4b70a"
        );
        assert_eq!(sat2btc(123), 0.000_001_23);
        assert_eq!(btc2sat(1), 100_000_000);
    }

    /// A four-item stack shaped like `[witness, program, cmr, control_block]`.
    /// It serializes to 472 bytes.
    fn sample_stack() -> Vec<Vec<u8>> {
        vec![vec![0x00; 100], vec![0x01; 300], vec![0x02; 32], vec![0x03; 33]]
    }

    #[test]
    fn budget_is_the_serialized_stack_plus_fifty() {
        let mut stack = sample_stack();
        assert_eq!(encode::serialize(&stack).len(), 472);

        assert!(fit_budget::<Elements>(Cost::from_milliweight(522_000), &mut stack).is_ok());
    }

    #[test]
    fn one_milliweight_over_the_budget_is_rejected_with_its_deficit() {
        let err = fit_budget::<Elements>(Cost::from_milliweight(522_001), &mut sample_stack()).unwrap_err();

        assert!(
            matches!(
                err,
                ProgramError::InsufficientBudget {
                    cost_wu: 523,
                    budget_wu: 522,
                    stack_bytes: 472,
                    deficit_wu: 1,
                }
            ),
            "{err:?}"
        );
    }

    #[test]
    fn budget_check_agrees_with_weight_rounding() {
        for milliweight in [0, 1, 521_999, 522_000, 522_001, 522_999, 523_000, 523_001, u32::MAX] {
            let cost = Cost::from_milliweight(milliweight);
            let fits = Weight::from(cost).to_wu() <= 522;

            assert_eq!(
                fit_budget::<Elements>(cost, &mut sample_stack()).is_ok(),
                fits,
                "{milliweight} mWU"
            );
        }
    }
}
