use std::fmt::{self, Debug, Display};
use std::hash::Hash;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use simplicityhl::ast::JetHinter;
use simplicityhl::simplicity::bitcoin::NetworkKind;
use simplicityhl::simplicity::jet::JetEnvironment;

use crate::provider::NetworkConvertError;
use crate::transaction::hooks::{PartialInputHooks, PartialOutputHooks};
use crate::transaction::traits::{
    AddressTrait, LockTimeTrait, PartialInputTrait, PartialOutputTrait, SequenceTrait, UtxoTrait,
};

use super::bitcoin::Bitcoin;
use super::elements::Elements;
use super::error::TargetError;

/// The kind of chain a project targets, as named in `Simplex.toml`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    /// Elements and Liquid.
    #[default]
    Elements,
    /// Bitcoin with Simplicity enabled.
    Bitcoin,
}

impl TargetKind {
    /// The jets `SimplicityHL` programs compile against on this target.
    #[must_use]
    pub fn jet_hinter(self) -> Box<dyn JetHinter> {
        match self {
            Self::Elements => Elements::jet_hinter(),
            Self::Bitcoin => Bitcoin::jet_hinter(),
        }
    }
}

/// The name in `Simplex.toml`: `elements` or `bitcoin`.
impl Display for TargetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Elements => f.write_str("elements"),
            Self::Bitcoin => f.write_str("bitcoin"),
        }
    }
}

/// Parses the name in `Simplex.toml`: `elements` or `bitcoin`.
impl FromStr for TargetKind {
    type Err = TargetError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "elements" => Ok(Self::Elements),
            "bitcoin" => Ok(Self::Bitcoin),
            other => Err(TargetError::UnknownTarget(other.to_string())),
        }
    }
}

/// A chain the sdk builds, signs and broadcasts transactions for.
///
/// Generic types such as [`Program`](crate::program::Program) and
/// [`Wallet`](crate::wallet::Wallet) take the target as a parameter. The per-target model types,
/// such as [`elements::PartialOutput`](crate::elements::PartialOutput), are named through the
/// associated types.
pub trait Target: sealed::TargetHooks + Copy + Debug + Default + Send + Sync + 'static {
    /// The runtime value of this target.
    const KIND: TargetKind;

    // Generic `FinalTransaction::new` and `FinalTransaction::sequence` need these values, and
    // neither library's `LockTime` implements `Default`. They can't be hidden in
    // `TransactionHooks`: a constant there would need `where Self: Target` to name
    // `Self::LockTime`, which is the unstable `generic_const_items` feature
    // (https://github.com/rust-lang/rust/issues/113521).
    /// The zero locktime of a new transaction.
    const ZERO_LOCKTIME: Self::LockTime;
    /// `Sequence::MAX`, the final sequence, which disables the locktime.
    const FINAL_SEQUENCE: Self::Sequence;
    /// `Sequence::ENABLE_LOCKTIME_NO_RBF`, which enforces the locktime without signalling
    /// replace-by-fee.
    const LOCKTIME_SEQUENCE: Self::Sequence;

    /// The smallest surplus `Wallet::finalize_strict` accepts, and on Elements the smallest
    /// blinded change output the wallet creates.
    const MIN_FEE: u64;
    /// The smallest explicit output the chain relays by default. On Elements 22 sats, the limit
    /// for P2PKH and P2SH (14 for P2WPKH, 15 for P2TR). On Bitcoin 330 sats, the P2TR limit.
    const DUST_THRESHOLD: u64;
    /// The fee rate, in sats/kvb, that `ProviderTrait::fetch_fee_rate` returns when the provider
    /// doesn't report any estimate: the default minimum relay fee rate of the chain's node. On
    /// Elements 100 sats/kvb, on Bitcoin 1,000.
    const DEFAULT_FEE_RATE: f32;
    /// Whether outputs carry assets: `true` on Elements, `false` on Bitcoin.
    const HAS_ASSETS: bool;

    /// The networks of the chain.
    type Network: Copy + Debug + Eq + Hash + FromStr<Err = NetworkConvertError> + Into<NetworkKind> + Send + Sync;
    /// A transaction.
    type Transaction: Clone + Debug;
    /// A block.
    type Block: Clone + Debug;
    /// A transaction ID.
    type Txid: Copy + Debug + Display + Eq + Hash;
    /// A transaction output reference.
    type OutPoint: Copy + Debug + Default + Display + Eq + Hash;
    /// A transaction output.
    type TxOut: Clone + Debug;
    /// A script.
    type Script: Clone + Debug + Eq;
    /// An address.
    type Address: Clone + Debug + Display + AddressTrait<Self>;
    /// An input sequence.
    type Sequence: Copy + Debug + Eq + SequenceTrait;
    /// A transaction locktime.
    type LockTime: Copy + Debug + Eq + LockTimeTrait;
    /// A partially signed transaction.
    type Pst: Clone + Debug;
    /// The environment Simplicity programs run in.
    type Env: JetEnvironment;

    /// An unspent output.
    type Utxo: Clone + Debug + UtxoTrait<Self>;
    /// An input under construction.
    type PartialInput: Clone + Debug + PartialInputTrait<Self> + PartialInputHooks<Self>;
    /// An output under construction.
    type PartialOutput: Clone + Debug + PartialOutputTrait<Self> + PartialOutputHooks<Self>;
    /// Where the wallet sends the change.
    type ChangeOutput: Clone + Debug;
    /// An asset issuance carried by an input.
    type IssuanceInput: Clone + Debug;

    /// The jets `SimplicityHL` programs compile against.
    fn jet_hinter() -> Box<dyn JetHinter>;
}

pub(crate) mod sealed {
    use crate::program::hooks::ProgramHooks;
    use crate::provider::hooks::ProviderHooks;
    use crate::signer::hooks::SignerHooks;
    use crate::transaction::hooks::TransactionHooks;
    use crate::wallet::hooks::WalletHooks;

    #[doc(hidden)]
    pub trait TargetHooks: ProgramHooks + TransactionHooks + SignerHooks + WalletHooks + ProviderHooks {}
}
