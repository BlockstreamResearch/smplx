use crate::target::Elements;

/// A [`Program`](crate::program::Program) on Elements.
pub type Program = crate::program::Program<Elements>;
/// A [`ProgramInput`](crate::transaction::ProgramInput) on Elements.
pub type ProgramInput = crate::transaction::ProgramInput<Elements>;
/// An [`UnverifiedEnv`](crate::program::UnverifiedEnv) on Elements.
pub type UnverifiedEnv<'env> = crate::program::UnverifiedEnv<'env, Elements>;
/// A [`FinalTransaction`](crate::transaction::FinalTransaction) on Elements.
pub type FinalTransaction = crate::transaction::FinalTransaction<Elements>;
/// A [`FinalInput`](crate::transaction::FinalInput) on Elements.
pub type FinalInput = crate::transaction::FinalInput<Elements>;
/// A [`TxReceipt`](crate::transaction::TxReceipt) on Elements.
pub type TxReceipt<'a> = crate::transaction::TxReceipt<'a, Elements>;
/// A [`Descriptor`](crate::descriptor::Descriptor) on Elements.
pub type Descriptor = crate::descriptor::Descriptor<Elements>;
/// A [`Signer`](crate::signer::Signer) on Elements.
pub type Signer = crate::signer::Signer<Elements>;
/// A [`Wallet`](crate::wallet::Wallet) on Elements.
pub type Wallet = crate::wallet::Wallet<Elements>;
/// An [`EsploraProvider`](crate::provider::EsploraProvider) on Elements.
#[cfg(feature = "provider")]
pub type EsploraProvider = crate::provider::EsploraProvider<Elements>;
/// A [`SimplexProvider`](crate::provider::SimplexProvider) on Elements.
#[cfg(feature = "provider")]
pub type SimplexProvider = crate::provider::SimplexProvider<Elements>;
/// A [`NodeRpc`](crate::provider::NodeRpc) for an Elements node.
#[cfg(feature = "provider")]
pub type ElementsRpc = crate::provider::NodeRpc<Elements>;
