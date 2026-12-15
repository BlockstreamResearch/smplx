pub use simplicityhl::elements::{Address, AssetId, LockTime, OutPoint, Script, Sequence, Txid};

pub use crate::provider::elements::{
    ElementsNetwork, LIQUID_MAINNET_GENESIS, LIQUID_POLICY_ASSET, LIQUID_REGTEST_GENESIS, LIQUID_REGTEST_POLICY_ASSET,
    LIQUID_TESTNET_GENESIS, LIQUID_TESTNET_POLICY_ASSET,
};
pub use crate::target::Elements;
pub use crate::transaction::elements::{
    ChangeOutput, IssuanceDetails, IssuanceInput, PartialInput, PartialOutput, Utxo,
};

/// A [`Program`](crate::program::Program) on Elements.
pub type Program = crate::program::Program<Elements>;
/// A [`ProgramInput`](crate::transaction::ProgramInput) on Elements.
pub type ProgramInput = crate::transaction::ProgramInput<Elements>;
/// An [`UnverifiedEnv`](crate::program::UnverifiedEnv) on Elements.
pub type UnverifiedEnv<'env> = crate::program::UnverifiedEnv<'env, Elements>;
/// A [`DraftTransaction`](crate::transaction::DraftTransaction) on Elements.
pub type DraftTransaction = crate::transaction::DraftTransaction<Elements>;
/// A [`DraftInput`](crate::transaction::DraftInput) on Elements.
pub type DraftInput = crate::transaction::DraftInput<Elements>;
/// A [`PreparedTransaction`](crate::transaction::PreparedTransaction) on Elements.
pub type PreparedTransaction = crate::transaction::PreparedTransaction<Elements>;
/// A [`TxReceipt`](crate::transaction::TxReceipt) on Elements.
pub type TxReceipt<'a> = crate::transaction::TxReceipt<'a, Elements>;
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
