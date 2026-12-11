use std::str::FromStr;

use simplicityhl::simplicity::bitcoin::XOnlyPublicKey;
use simplicityhl::simplicity::bitcoin::secp256k1::SECP256K1;

use elements_miniscript::bitcoin::PublicKey;
use elements_miniscript::bitcoin::bip32::{ChildNumber, DerivationPath, Xpub};

use crate::signer::SignerError;
use crate::target::Target;

/// The public side of a signer's keys: its network, account xpub and, on Elements, its SLIP-77
/// master blinding key. It holds no private signing key.
///
/// The account path is `m/84h/1776h/0h` on Liquid mainnet and `m/84h/1h/0h` on other networks.
/// The address is the P2WPKH address of the key at the default path, `0/0` under the account.
pub struct Descriptor<T: Target> {
    pub(super) network: T::Network,
    pub(super) account_xpub: Xpub,
    pub(super) public_key: PublicKey,
    pub(super) address: T::Address,
    pub(super) master_blinding_key: T::MasterBlindingKey,
}

impl<T: Target> Descriptor<T> {
    /// The descriptor of `account_xpub` and `master_blinding_key` on `network`.
    ///
    /// # Panics
    /// Panics if the default path cannot be derived from the account key.
    pub(crate) fn new(account_xpub: Xpub, master_blinding_key: T::MasterBlindingKey, network: T::Network) -> Self {
        let public_key = Self::derive_public_key(&account_xpub, &Self::default_path());
        let address = T::address(&public_key, &network);

        Self {
            network,
            account_xpub,
            public_key,
            address,
            master_blinding_key,
        }
    }

    /// The network of the keys and the address.
    #[must_use]
    pub const fn get_network(&self) -> &T::Network {
        &self.network
    }

    /// The P2WPKH address of the key at the default path, without a blinding key.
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
        match relative {
            Some(path) => {
                Self::check_derivation_path(path)?;

                Ok(Self::derive_public_key(&self.account_xpub, path))
            }
            None => Ok(self.public_key),
        }
    }

    /// Checks that `path` has exactly two unhardened steps, such as `0/5`, as the paths of
    /// [`Descriptor::get_public_key_at`] and `PartialInput::derivation_path` must.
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
    /// Panics if `path` cannot be derived from `account_xpub`.
    fn derive_public_key(account_xpub: &Xpub, path: &DerivationPath) -> PublicKey {
        let derived = account_xpub
            .derive_pub(SECP256K1, path)
            .unwrap_or_else(|error| panic!("Cannot derive a public key at `{path}`: {error}"));

        PublicKey::new(derived.public_key)
    }
}
