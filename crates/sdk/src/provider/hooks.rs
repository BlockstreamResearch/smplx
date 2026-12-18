use std::fmt::Display;
use std::time::Duration;

#[cfg(feature = "provider")]
use crate::provider::EsploraProvider;
use crate::provider::ProviderError;
use crate::target::Target;

/// Where Esplora providers differ between targets: the consensus encoding, the confirmation
/// timing and the UTXO listing.
#[doc(hidden)]
pub trait ProviderHooks {
    /// A block hash.
    type BlockHash: Display + Eq;

    /// How often `wait` polls for a confirmation on `network`.
    fn confirmation_poll(network: &Self::Network) -> Duration
    where
        Self: Target;

    /// How long `wait` waits for a confirmation on `network` by default: about 1.5 block intervals,
    /// or on regtest, long enough for the indexer of a loaded machine.
    fn confirmation_timeout(network: &Self::Network) -> Duration
    where
        Self: Target;

    /// The consensus encoding of `tx`, in hex.
    fn serialize_transaction(tx: &Self::Transaction) -> String
    where
        Self: Target;

    /// The transaction with the consensus encoding `raw`.
    ///
    /// # Errors
    /// Returns `ProviderError::Deserialize` if `raw` isn't a transaction.
    fn deserialize_transaction(raw: &[u8]) -> Result<Self::Transaction, ProviderError>
    where
        Self: Target;

    /// The block with the consensus encoding `raw`.
    ///
    /// # Errors
    /// Returns `ProviderError::Deserialize` if `raw` isn't a block.
    fn deserialize_block(raw: &[u8]) -> Result<Self::Block, ProviderError>
    where
        Self: Target;

    /// The txid of `tx`.
    fn txid(tx: &Self::Transaction) -> Self::Txid
    where
        Self: Target;

    /// The hash of `block`.
    fn block_hash(block: &Self::Block) -> Self::BlockHash
    where
        Self: Target;

    /// Parses a txid from hex.
    ///
    /// # Errors
    /// Returns `ProviderError::InvalidTxid` if `txid` isn't one.
    fn parse_txid(txid: &str) -> Result<Self::Txid, ProviderError>
    where
        Self: Target;

    /// Parses a block hash from hex.
    ///
    /// # Errors
    /// Returns `ProviderError::InvalidBlockHash` if `block_hash` isn't one.
    fn parse_block_hash(block_hash: &str) -> Result<Self::BlockHash, ProviderError>;

    /// The UTXOs that the Esplora listing at `path` holds, all locked by `script`.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the request fails or the listing doesn't parse.
    #[cfg(feature = "provider")]
    fn esplora_utxos(
        provider: &EsploraProvider<Self>,
        path: &str,
        script: &Self::Script,
    ) -> Result<Vec<Self::Utxo>, ProviderError>
    where
        Self: Target;
}
