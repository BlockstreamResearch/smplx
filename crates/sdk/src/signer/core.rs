use std::str::FromStr;

use bip39::Mnemonic;

use simplicityhl::elements::secp256k1_zkp::{All, Keypair, Message, Secp256k1, ecdsa, schnorr};
use simplicityhl::simplicity::bitcoin::XOnlyPublicKey;

use elements_miniscript::bitcoin::bip32::{ChildNumber, DerivationPath, Xpriv};
use elements_miniscript::bitcoin::{PrivateKey, PublicKey};

use crate::program::ProgramTrait;
use crate::target::Target;
use crate::transaction::SigMessage;

use super::error::SignerError;

/// The keys of a wallet, its address, and the two signatures it makes: Schnorr for a program
/// input, ECDSA for a native one.
///
/// The keys derive from a BIP-39 mnemonic with an empty passphrase, under a BIP84 account path:
/// `m/84h/1776h/0h` on Liquid mainnet and `m/84h/1h/0h` on every other network.
/// [`Wallet::sign_witnesses`](crate::wallet::Wallet::sign_witnesses) and
/// [`Wallet::sign_tx`](crate::wallet::Wallet::sign_tx) make these signatures for every input that
/// needs one. Call [`Signer::sign_program`] and [`Signer::sign_input`] directly to sign a PSET or
/// PSBT built some other way.
///
/// The address is the P2WPKH address of the key at the default path, `0/0` under the account.
pub struct Signer<T: Target> {
    pub(super) secp: Secp256k1<All>,
    pub(super) network: T::Network,
    /// The account key at `m/84h/{coin}h/0h`, derived once from the seed.
    pub(super) account_xprv: Xpriv,
    /// The signing key at the default path `0/0` under the account.
    pub(super) default_key: PrivateKey,
    /// The public key of `default_key`.
    pub(super) public_key: PublicKey,
    /// The P2WPKH address of `public_key`.
    pub(super) address: T::Address,
    /// The key the blinding keys derive from: the SLIP-77 master blinding key on Elements.
    pub(super) master_blinding_key: T::MasterBlindingKey,
}

impl<T: Target> Signer<T> {
    /// Creates a signer from a mnemonic on `network`.
    ///
    /// # Panics
    /// Panics if the mnemonic fails to parse, or if deriving the master private key fails.
    #[must_use]
    pub fn from_mnemonic(mnemonic: &str, network: T::Network) -> Self {
        let secp = Secp256k1::new();
        let mnemonic: Mnemonic = mnemonic
            .parse()
            .unwrap_or_else(|error: bip39::Error| panic!("{}", SignerError::Mnemonic(error.to_string())));

        let seed = mnemonic.to_seed("");
        let master_xprv = Xpriv::new_master(network, &seed).expect("a BIP-39 seed derives a master key");

        let account_path = T::account_path(&network);
        let account_xprv = master_xprv
            .derive_priv(&secp, &account_path)
            .expect("the account path derives from the master key");
        let default_key = Self::derive_key(&secp, &account_xprv, &Self::default_path());
        let public_key = default_key.public_key(&secp);
        let address = T::address(&public_key, &network);

        Self {
            secp,
            network,
            account_xprv,
            default_key,
            public_key,
            address,
            master_blinding_key: T::master_blinding_key(&seed),
        }
    }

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
    pub fn sign_program(
        &self,
        pst: &T::Pst,
        program: &dyn ProgramTrait<T>,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
        message: &SigMessage,
    ) -> Result<schnorr::Signature, SignerError> {
        let env = program.get_env(pst, input_index, &self.network)?;
        let msg = Message::from_digest(message.digest(T::sighash_all(&env)));

        let private_key = self.get_private_key_at(derivation_path)?;
        let keypair = Keypair::from_secret_key(&self.secp, &private_key.inner);

        Ok(self.secp.sign_schnorr(&msg, &keypair))
    }

    /// Signs input `input_index` as a P2WPKH input with a low-R ECDSA signature over its
    /// `SIGHASH_ALL` message, using the key at `derivation_path`. Returns the public key and
    /// the signature for the input's witness.
    ///
    /// # Errors
    /// Returns `SignerError::KeyMismatch` if the spent output isn't the P2WPKH output of the key,
    /// `SignerError::UnsupportedSighashType` if the input sets a sighash type other than
    /// `SIGHASH_ALL`, `SignerError::InvalidDerivationPath` for a malformed `derivation_path`, and
    /// `SignerError::SighashConstruction` or `SignerError::TxExtraction` if the PST is incomplete.
    pub fn sign_input(
        &self,
        pst: &T::Pst,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<(PublicKey, ecdsa::Signature), SignerError> {
        Ok(T::sign_native_inputs(self, pst, &[(input_index, derivation_path)])?.remove(0))
    }

    /// The network of the keys and the address.
    #[must_use]
    pub const fn get_network(&self) -> &T::Network {
        &self.network
    }

    /// The P2WPKH address of the key at the default path, unconfidential on Elements.
    #[must_use]
    pub fn get_address(&self) -> T::Address {
        self.address.clone()
    }

    /// The x-only public key at the default path, for a contract that checks the signer's
    /// Schnorr signatures.
    #[must_use]
    pub fn get_schnorr_public_key(&self) -> XOnlyPublicKey {
        self.public_key.inner.x_only_public_key().0
    }

    /// The public key at the default path, for ECDSA.
    #[must_use]
    pub const fn get_ecdsa_public_key(&self) -> PublicKey {
        self.public_key
    }

    /// The public key at a path relative to the account path. `None` is the default path, `0/0`.
    ///
    /// # Errors
    /// Returns `SignerError::InvalidDerivationPath` if the path doesn't have exactly two unhardened
    /// steps, such as `0/5`.
    pub fn get_public_key_at(&self, relative: Option<&DerivationPath>) -> Result<PublicKey, SignerError> {
        Ok(self.get_private_key_at(relative)?.public_key(&self.secp))
    }

    /// Exposes the signing private key at the default path.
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

    /// The default path under the account.
    pub(crate) fn default_path() -> DerivationPath {
        DerivationPath::from_str("0/0").expect("the default path is valid")
    }

    /// # Panics
    /// Panics if `path` cannot be derived from `account_xprv`.
    fn derive_key(secp: &Secp256k1<All>, account_xprv: &Xpriv, path: &DerivationPath) -> PrivateKey {
        let derived = account_xprv
            .derive_priv(secp, path)
            .unwrap_or_else(|error| panic!("Cannot derive a key at `{path}`: {error}"));

        PrivateKey::new(derived.private_key, derived.network)
    }
}
