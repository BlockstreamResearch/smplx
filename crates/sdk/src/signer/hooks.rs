use simplicityhl::elements::secp256k1_zkp::ecdsa;

use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::target::Target;
use crate::transaction::FinalTransaction;

use super::core::Signer;
use super::error::SignerError;

/// Where signers differ between targets: keys and addresses, the UTXOs that fund a transaction,
/// native signatures, and the change.
#[doc(hidden)]
pub trait SignerHooks {
    /// What the signer keeps beside its keys: the blinding key on Elements.
    type Blinding: Send + Sync;

    /// The account path of the signer's keys on `network`.
    fn account_path(network: &Self::Network) -> DerivationPath
    where
        Self: Target;

    /// The signer's address, which `public_key` owns.
    fn address(public_key: &PublicKey, network: &Self::Network) -> Self::Address
    where
        Self: Target;

    /// The blinding data of `address`, derived from `seed`.
    fn blinding(seed: &[u8], address: &Self::Address, network: &Self::Network) -> Self::Blinding
    where
        Self: Target;

    /// Every UTXO of the signer's address.
    ///
    /// # Errors
    /// Returns a `SignerError` if querying the provider fails.
    #[cfg(feature = "provider")]
    fn fetch_utxos(signer: &Signer<Self>) -> Result<Vec<Self::Utxo>, SignerError>
    where
        Self: Target;

    /// The signer's UTXOs that can pay the fee of `tx`.
    ///
    /// # Errors
    /// Returns a `SignerError` if querying the provider fails.
    #[cfg(feature = "provider")]
    fn funding_utxos(signer: &Signer<Self>, tx: &FinalTransaction<Self>) -> Result<Vec<Self::Utxo>, SignerError>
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

    /// The weight of a native input with its signature, as the fee weight counts it.
    fn native_input_weight() -> usize;

    /// The change output of `tx`, paying a placeholder amount.
    ///
    /// # Errors
    /// Returns a `SignerError` if no change output can balance `tx`.
    fn change_output(signer: &Signer<Self>, tx: &FinalTransaction<Self>) -> Result<Self::PartialOutput, SignerError>
    where
        Self: Target;

    /// The smallest amount `change` may pay.
    fn change_minimum(change: &Self::PartialOutput) -> u64
    where
        Self: Target;

    /// Whether the change output at `change_index` must stay even when it is too small.
    fn change_needed(tx: &FinalTransaction<Self>, change_index: usize) -> bool
    where
        Self: Target;

    /// Checks that `tx` can pay its whole surplus as the fee, with no change output.
    ///
    /// # Errors
    /// Returns a `SignerError` if `tx` needs a change output.
    fn check_strict_fee(tx: &FinalTransaction<Self>) -> Result<(), SignerError>
    where
        Self: Target;
}
