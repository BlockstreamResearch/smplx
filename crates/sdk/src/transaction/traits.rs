use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::target::Target;
use crate::utils::hash_script;

use super::error::UtxoError;

/// A script on any target.
pub trait ScriptTrait: Sized {
    /// The script with `bytes` as its serialization.
    fn from_bytes(bytes: Vec<u8>) -> Self;

    /// The serialized script.
    fn as_bytes(&self) -> &[u8];
}

/// An address on target `T`.
pub trait AddressTrait<T: Target> {
    /// The script this address locks outputs with.
    fn script_pubkey(&self) -> T::Script;
}

/// A locktime on any target.
pub trait LockTimeTrait: Sized {
    /// The locktime a transaction encodes as `locktime`.
    fn from_consensus(locktime: u32) -> Self;

    /// The value a transaction encodes.
    fn to_consensus_u32(self) -> u32;
}

/// A sequence on any target.
pub trait SequenceTrait: Sized {
    /// The sequence a transaction encodes as `sequence`.
    fn from_consensus(sequence: u32) -> Self;

    /// The value a transaction encodes.
    fn to_consensus_u32(self) -> u32;
}

/// An unspent output on target `T`, for code generic over the target.
pub trait UtxoTrait<T: Target>: Sized {
    /// A UTXO of `amount` with an explicit amount, locked by `script`. On Elements the asset is
    /// the policy asset of `network`.
    fn explicit(outpoint: T::OutPoint, script: T::Script, amount: u64, network: &T::Network) -> Self;

    /// The outpoint of this UTXO.
    fn outpoint(&self) -> T::OutPoint;

    /// The transaction that created this UTXO.
    fn txid(&self) -> T::Txid;

    /// The amount of this UTXO.
    ///
    /// # Errors
    /// Returns a `UtxoError` if the amount is unknown.
    fn amount(&self) -> Result<u64, UtxoError>;

    /// An input spending this UTXO.
    fn into_input(self) -> T::PartialInput;
}

/// An input under construction on target `T`, for code generic over the target.
pub trait PartialInputTrait<T: Target>: Sized {
    /// The outpoint this input spends.
    fn outpoint(&self) -> T::OutPoint;

    /// The amount of the spent UTXO, `None` when it is unknown, as for a confidential Elements
    /// output without unblinding secrets.
    fn amount(&self) -> Option<u64>;

    /// The asset of the spent UTXO, `None` on a target without assets or when the asset is unknown.
    fn asset(&self) -> Option<[u8; 32]>;

    /// The script of the spent UTXO.
    fn script_pubkey(&self) -> &T::Script;

    /// The script of the spent UTXO, to change in place.
    fn script_pubkey_mut(&mut self) -> &mut T::Script;

    /// The SHA-256 hash of [`script_pubkey`](Self::script_pubkey).
    fn script_hash(&self) -> [u8; 32] {
        hash_script(self.script_pubkey().as_bytes())
    }

    /// The sequence of this input, `None` for the default.
    fn sequence(&self) -> Option<T::Sequence>;

    /// The path of the key that signs this input, relative to the account path.
    fn derivation_path(&self) -> Option<&DerivationPath>;

    /// Sets the sequence of this input.
    #[must_use]
    fn with_sequence(self, sequence: T::Sequence) -> Self;

    /// Sets the path of the key that signs this input.
    #[must_use]
    fn with_derivation_path(self, derivation_path: DerivationPath) -> Self;
}

/// An output under construction on target `T`, for code generic over the target.
pub trait PartialOutputTrait<T: Target>: Sized {
    /// An output paying `amount` to `script`. On Elements the asset is the policy asset of
    /// `network`.
    fn explicit(script: T::Script, amount: u64, network: &T::Network) -> Self;

    /// An unspendable output carrying `data`.
    fn new_metadata(data: &[u8]) -> Self;

    /// The script this output pays to.
    fn script_pubkey(&self) -> &T::Script;

    /// The script this output pays to, to change in place.
    fn script_pubkey_mut(&mut self) -> &mut T::Script;

    /// The SHA-256 hash of [`script_pubkey`](Self::script_pubkey).
    fn script_hash(&self) -> [u8; 32] {
        hash_script(self.script_pubkey().as_bytes())
    }

    /// The amount this output pays.
    fn amount(&self) -> u64;

    /// The amount this output pays, to change in place.
    fn amount_mut(&mut self) -> &mut u64;

    /// The asset this output pays in, `None` on a target without assets.
    fn asset(&self) -> Option<[u8; 32]>;

    /// Whether this output pays the fee.
    fn is_fee(&self) -> bool;

    /// The smallest amount this output can pay: 1 on Elements under a blinding key, since a range
    /// proof can't commit to 0.
    fn min_amount(&self) -> u64;
}
