use crate::target::Bitcoin;

/// A [`Program`](crate::program::Program) on Bitcoin.
pub type Program = crate::program::Program<Bitcoin>;
/// A [`ProgramInput`](crate::transaction::ProgramInput) on Bitcoin.
pub type ProgramInput = crate::transaction::ProgramInput<Bitcoin>;
/// An [`UnverifiedEnv`](crate::program::UnverifiedEnv) on Bitcoin.
pub type UnverifiedEnv<'env> = crate::program::UnverifiedEnv<'env, Bitcoin>;
/// A [`FinalTransaction`](crate::transaction::FinalTransaction) on Bitcoin.
pub type FinalTransaction = crate::transaction::FinalTransaction<Bitcoin>;
/// A [`FinalInput`](crate::transaction::FinalInput) on Bitcoin.
pub type FinalInput = crate::transaction::FinalInput<Bitcoin>;
/// A [`TxReceipt`](crate::transaction::TxReceipt) on Bitcoin.
pub type TxReceipt<'a> = crate::transaction::TxReceipt<'a, Bitcoin>;
/// A [`Descriptor`](crate::descriptor::Descriptor) on Bitcoin.
pub type Descriptor = crate::descriptor::Descriptor<Bitcoin>;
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
