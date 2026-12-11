use std::str::FromStr;

use simplicityhl::elements::secp256k1_zkp::{All, Keypair, Secp256k1, ecdsa, schnorr};
use simplicityhl::simplicity::bitcoin::XOnlyPublicKey;

use elements_miniscript::bitcoin::bip32::{ChildNumber, DerivationPath, Xpriv};
use elements_miniscript::bitcoin::{PrivateKey, PublicKey};

use crate::program::ProgramTrait;
#[cfg(feature = "provider")]
use crate::provider::ProviderTrait;
use crate::target::Target;
use crate::transaction::SigMessage;

use super::error::SignerError;

/// The amount the signer gives the change and fee outputs while it measures a transaction's
/// weight.
pub const PLACEHOLDER_FEE: u64 = 1;

/// The two signatures a [`Signer`] makes: Schnorr for a program input, ECDSA for a native one.
///
/// [`Signer::sign_witnesses`] and [`Signer::sign_tx`] make the same signatures for every input
/// that needs one. Call these methods directly to sign a PSET built some other way.
pub trait SignerTrait<T: Target> {
    /// Signs, with Schnorr, the message `message` derives from the Simplicity `sighash_all` of
    /// input `input_index`, using the key at `derivation_path`. Pass `&SigMessage::Sighash` to
    /// sign `sighash_all` itself.
    ///
    /// This is Simplicity's `sighash_all`, the value a contract reads with `jet::sig_all_hash()`,
    /// not a BIP-341 sighash.
    ///
    /// # Errors
    /// Returns `SignerError::Program` if the input doesn't spend `program`'s address or the
    /// transaction can't be extracted, and `SignerError::InvalidDerivationPath` for a malformed
    /// `derivation_path`.
    fn sign_program(
        &self,
        pst: &T::Pst,
        program: &dyn ProgramTrait<T>,
        input_index: usize,
        network: &T::Network,
        derivation_path: Option<&DerivationPath>,
        message: &SigMessage,
    ) -> Result<schnorr::Signature, SignerError>;

    /// Signs input `input_index` as a P2WPKH input with a low-R ECDSA signature over its
    /// `SIGHASH_ALL` message, using the key at `derivation_path`. Returns the public key and
    /// the signature for the input's witness.
    ///
    /// # Errors
    /// Returns `SignerError::KeyMismatch` if the spent output is P2WPKH but locked to another key,
    /// `SignerError::InvalidDerivationPath` for a malformed `derivation_path`, and
    /// `SignerError::SighashConstruction` or `SignerError::TxExtraction` if the PSET is incomplete.
    fn sign_input(
        &self,
        pst: &T::Pst,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<(PublicKey, ecdsa::Signature), SignerError>;
}

/// A wallet that completes, signs and broadcasts [`FinalTransaction`](crate::transaction::FinalTransaction)s.
///
/// The keys derive from a BIP-39 mnemonic with an empty passphrase. The account path is
/// `m/84h/1776h/0h` on Liquid mainnet and `m/84h/1h/0h` on other networks. The wallet has one
/// address, the P2WPKH address at `0/0` under the account, with a SLIP-77 blinding key.
/// [`PartialInput::with_derivation_path`](crate::elements::PartialInput::with_derivation_path)
/// can sign an input with another key, but the signer only finds and spends its own funds at
/// that one address.
///
/// Without the `provider` feature the signer has no blockchain access: it can assemble,
/// blind, sign and finalize a transaction it is handed, but it cannot discover UTXOs,
/// look up a fee rate, or broadcast.
///
/// # Completing a transaction
///
/// The methods differ in what they add to the transaction:
///
/// | Method | Adds wallet inputs | Fetches a fee rate | Adds change and fee outputs | Broadcasts |
/// | --- | --- | --- | --- | --- |
/// | `send` | yes | yes | yes | yes |
/// | `broadcast` | yes | yes | yes | yes |
/// | `finalize` | yes | yes | yes | no |
/// | [`finalize_strict`](Signer::finalize_strict) | no | no | yes | no |
/// | [`finalize_strict_fee`](Signer::finalize_strict_fee) | no | no | only the fee output | no |
/// | [`sign_tx`](Signer::sign_tx) | no | no | no | no |
/// | [`sign_witnesses`](Signer::sign_witnesses) | no | no | no | no |
///
/// Each `finalize*` method has an `estimate*` counterpart that completes the transaction the same
/// way and returns its fee without signing: `estimate`, [`estimate_strict`](Signer::estimate_strict)
/// and [`estimate_strict_fee`](Signer::estimate_strict_fee), which needs no key.
///
/// Fee rates are in sats/kvb. Every method except `sign_witnesses` runs each program input
/// locally, so a contract that rejects the spend fails with
/// `ProgramError::ProgramExecution` before anything is broadcast.
///
/// # Fees and change
///
/// `finalize`, `finalize_strict` and their estimates append a change output and then a fee
/// output, which has an empty script. The change goes to the transaction's
/// [`change`](crate::transaction::FinalTransaction::change) target, or to the signer's own address, blinded, if it
/// has none. The signer measures the weight with placeholder signatures, sets the fee for that
/// weight, pays the rest of the policy-asset surplus as change, and signs. Measuring runs every
/// program input with its signature checks passing, so a placeholder prunes a program as the real
/// signature does. `finalize_strict_fee` appends only a fee output, which pays the whole surplus.
///
/// Change below [`MIN_FEE`](crate::constants::MIN_FEE) (blinded) or [`DUST_THRESHOLD`](crate::constants::DUST_THRESHOLD) (explicit) is dropped, and the whole
/// surplus becomes the fee. Blinded change is kept when it is the only blinded output of a
/// transaction that spends a confidential input, or when the transaction doesn't spend any
/// confidential input and exactly one other output is blinded.
/// `finalize_strict_fee` has no change to keep, so it refuses that second transaction instead.
///
/// Change is paid only in the policy asset. Every other asset must already balance.
pub struct Signer<T: Target> {
    #[cfg(feature = "provider")]
    pub(super) provider: Option<Box<dyn ProviderTrait<T>>>,
    pub(super) network: T::Network,
    pub(super) secp: Secp256k1<All>,
    /// The account key at `m/84h/{coin}h/0h`, derived once from the seed.
    pub(super) account_xprv: Xpriv,
    /// The signing key at the default path `0/0` under the account.
    pub(super) default_key: PrivateKey,
    pub(super) address: T::Address,
    pub(super) blinding: T::Blinding,
}

impl<T: Target> Signer<T> {
    /// Returns the network used to derive keys and finalize transactions.
    #[must_use]
    pub const fn get_network(&self) -> &T::Network {
        &self.network
    }

    /// Returns a reference to the active configured network provider.
    ///
    /// # Errors
    /// Returns `ProviderUnavailable` when the signer was built without one.
    #[cfg(feature = "provider")]
    pub fn get_provider(&self) -> Result<&dyn ProviderTrait<T>, SignerError> {
        self.provider.as_deref().ok_or(SignerError::ProviderUnavailable)
    }

    /// The wallet's P2WPKH address, at `0/0` under the account, without a blinding key.
    #[must_use]
    pub fn get_address(&self) -> T::Address {
        self.address.clone()
    }

    /// The x-only public key at the default path, for a contract that checks the signer's
    /// Schnorr signatures.
    #[must_use]
    pub fn get_schnorr_public_key(&self) -> XOnlyPublicKey {
        let private_key = self.get_private_key();
        let keypair = Keypair::from_secret_key(&self.secp, &private_key.inner);

        keypair.x_only_public_key().0
    }

    /// The public key at the default path, for ECDSA.
    #[must_use]
    pub fn get_ecdsa_public_key(&self) -> PublicKey {
        self.get_private_key().public_key(&self.secp)
    }

    /// Exposes the wallet's signing private key at the default path.
    #[must_use]
    pub fn get_private_key(&self) -> PrivateKey {
        self.default_key
    }

    /// The private key at a path relative to the account path. `None` is the default path,
    /// `0/0`.
    ///
    /// # Errors
    /// Returns `SignerError::InvalidDerivationPath` if the path doesn't have exactly two unhardened
    /// steps, such as `0/5`.
    pub fn get_private_key_at(&self, relative: Option<&DerivationPath>) -> Result<PrivateKey, SignerError> {
        match relative {
            Some(path) => {
                Self::check_derivation_path(path)?;

                Ok(Self::derive_key(&self.secp, &self.account_xprv, path))
            }
            None => Ok(self.default_key),
        }
    }

    /// Checks that `path` has exactly two unhardened steps, such as `0/5`, as the paths of
    /// [`Signer::get_private_key_at`] and `PartialInput::derivation_path` must.
    ///
    /// # Errors
    /// Returns `SignerError::InvalidDerivationPath` otherwise.
    pub fn check_derivation_path(path: &DerivationPath) -> Result<(), SignerError> {
        match path.as_ref() {
            [ChildNumber::Normal { .. }, ChildNumber::Normal { .. }] => Ok(()),
            _ => Err(SignerError::InvalidDerivationPath(path.clone())),
        }
    }

    /// The default signing path under the account.
    pub(super) fn default_path() -> DerivationPath {
        DerivationPath::from_str("0/0").expect("the default path is valid")
    }

    /// # Panics
    /// Panics if `path` cannot be derived from `account_xprv`.
    pub(super) fn derive_key(secp: &Secp256k1<All>, account_xprv: &Xpriv, path: &DerivationPath) -> PrivateKey {
        let derived = account_xprv
            .derive_priv(secp, path)
            .unwrap_or_else(|error| panic!("Cannot derive a key at `{path}`: {error}"));

        PrivateKey::new(derived.private_key, derived.network)
    }
}
