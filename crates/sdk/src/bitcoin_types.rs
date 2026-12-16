pub use simplicityhl::simplicity::bitcoin::absolute::LockTime;
pub use simplicityhl::simplicity::bitcoin::{Address, OutPoint, ScriptBuf, Sequence, Txid};

pub use crate::provider::bitcoin::BitcoinNetwork;
pub use crate::target::Bitcoin;
pub use crate::transaction::bitcoin::{ChangeOutput, PartialInput, PartialOutput, Utxo};

/// A [`Program`](crate::program::Program) on Bitcoin.
pub type Program = crate::program::Program<Bitcoin>;
/// A [`ProgramInput`](crate::transaction::ProgramInput) on Bitcoin.
pub type ProgramInput = crate::transaction::ProgramInput<Bitcoin>;
/// An [`UnverifiedEnv`](crate::program::UnverifiedEnv) on Bitcoin.
pub type UnverifiedEnv<'env> = crate::program::UnverifiedEnv<'env, Bitcoin>;
/// A [`DraftTransaction`](crate::transaction::DraftTransaction) on Bitcoin.
pub type DraftTransaction = crate::transaction::DraftTransaction<Bitcoin>;
/// A [`DraftInput`](crate::transaction::DraftInput) on Bitcoin.
pub type DraftInput = crate::transaction::DraftInput<Bitcoin>;
/// A [`PreparedTransaction`](crate::transaction::PreparedTransaction) on Bitcoin.
pub type PreparedTransaction = crate::transaction::PreparedTransaction<Bitcoin>;
/// A [`TxReceipt`](crate::transaction::TxReceipt) on Bitcoin.
pub type TxReceipt<'a> = crate::transaction::TxReceipt<'a, Bitcoin>;
/// A [`Signer`](crate::signer::Signer) on Bitcoin.
pub type Signer = crate::signer::Signer<Bitcoin>;
/// A [`Wallet`](crate::wallet::Wallet) on Bitcoin.
pub type Wallet = crate::wallet::Wallet<Bitcoin>;
/// An [`EsploraProvider`](crate::provider::EsploraProvider) on Bitcoin.
#[cfg(feature = "provider")]
pub type EsploraProvider = crate::provider::EsploraProvider<Bitcoin>;
/// A [`SimplexProvider`](crate::provider::SimplexProvider) on Bitcoin.
#[cfg(feature = "provider")]
pub type SimplexProvider = crate::provider::SimplexProvider<Bitcoin>;
/// A [`NodeRpc`](crate::provider::NodeRpc) for a Bitcoin node.
#[cfg(feature = "provider")]
pub type BitcoinRpc = crate::provider::NodeRpc<Bitcoin>;
