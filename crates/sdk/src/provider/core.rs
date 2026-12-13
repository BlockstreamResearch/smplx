use std::collections::HashMap;

#[cfg(feature = "provider")]
use bitcoincore_rpc::Auth;

use crate::target::Target;
use crate::transaction::TxReceipt;

use super::error::ProviderError;

/// The default timeout, in seconds, of each request an `EsploraProvider` makes.
pub const DEFAULT_ESPLORA_TIMEOUT_SECS: u64 = 10;
/// How many times `EsploraProvider::wait` polls for a confirmation by default.
pub const DEFAULT_CONFIRMATION_ATTEMPTS: u32 = 9;

/// The endpoints of a provider: an Esplora URL, and for a regtest node, its RPC URL and
/// credentials. The test framework builds its wallets' providers from these.
#[cfg(feature = "provider")]
#[derive(Debug, Clone)]
pub struct ProviderInfo {
    /// URL of the target Esplora REST service.
    pub esplora_url: String,
    /// URL of the node's JSON-RPC interface.
    pub rpc_url: Option<String>,
    /// Authentication settings (e.g. cookie or username/password) for the RPC backend.
    pub auth: Option<Auth>,
}

/// Access to a network of target `T`: broadcasting, confirmation, chain queries and UTXO lookups.
///
/// All methods block. `EsploraProvider` and `SimplexProvider` implement this trait with the
/// `provider` feature. The trait itself doesn't need the feature, so a host without the feature
/// can still implement the trait.
///
/// UTXOs come back as the chain has them: a confidential Elements output has `secrets: None`. A
/// [`Wallet`](crate::wallet::Wallet) unblinds its own outputs.
pub trait ProviderTrait<T: Target>: Send + Sync {
    /// The network this provider talks to.
    fn get_network(&self) -> &T::Network;

    /// Broadcasts `tx` and returns the transaction's receipt.
    ///
    /// # Errors
    /// Returns `ProviderError::BroadcastRejected` if the provider answers with an error status,
    /// as it does when the node refuses the transaction, and `ProviderError::Request` if the
    /// request fails.
    fn broadcast_transaction(&self, tx: &T::Transaction) -> Result<TxReceipt<'_, T>, ProviderError>;

    /// Blocks until transaction `txid` has one confirmation.
    ///
    /// # Errors
    /// Returns `ProviderError::Confirmation` if the transaction doesn't confirm before the
    /// provider stops waiting, and another `ProviderError` if a request fails.
    fn wait(&self, txid: &T::Txid) -> Result<(), ProviderError>;

    /// Retrieves the current block height of the network tip.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the backend request fails or the returned height cannot be parsed.
    fn fetch_tip_height(&self) -> Result<u32, ProviderError>;

    /// The hash of the tip block, as a hex string.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the backend request fails or the returned block hash cannot be parsed.
    fn fetch_tip_block_hash(&self) -> Result<String, ProviderError>;

    /// The timestamp of the tip block, in seconds since the Unix epoch.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the hash query, subsequent block query, or block parsing fails.
    fn fetch_tip_timestamp(&self) -> Result<u64, ProviderError>;

    /// The hash of the block at `block_height`, as a hex string.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the passed block height does not exist or the returned hash cannot be parsed.
    fn fetch_block_hash_at_height(&self, block_height: u32) -> Result<String, ProviderError>;

    /// The IDs of the transactions in the block with hex hash `block_hash`.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the passed block hash does not exist or the returned data cannot be parsed.
    fn fetch_block_txids(&self, block_hash: &str) -> Result<Vec<T::Txid>, ProviderError>;

    /// The block with hex hash `block_hash`, with all its transactions.
    ///
    /// # Errors
    /// Returns `ProviderError::InvalidBlockHash` if `block_hash` isn't a block hash,
    /// `ProviderError::UnexpectedBlockHash` if the provider answers with another block, and another
    /// `ProviderError` if the block doesn't exist, the request fails or the block can't be parsed.
    fn fetch_block(&self, block_hash: &str) -> Result<T::Block, ProviderError>;

    /// The transaction with ID `txid`.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the node fails to locate the transaction or serialization fails.
    fn fetch_transaction(&self, txid: &T::Txid) -> Result<T::Transaction, ProviderError>;

    /// The unspent outputs paying to `address`'s script, confidential ones not unblinded.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the backend request fails or if UTXO parsing fails.
    fn fetch_address_utxos(&self, address: &T::Address) -> Result<Vec<T::Utxo>, ProviderError>;

    /// The unspent outputs locked by `script`, confidential ones not unblinded.
    ///
    /// This finds the outputs a program controls, given its
    /// [`get_script_pubkey`](crate::program::Program::get_script_pubkey), which nobody holds a
    /// key for.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the backend request fails or if UTXO parsing fails.
    fn fetch_scripthash_utxos(&self, script: &T::Script) -> Result<Vec<T::Utxo>, ProviderError>;

    /// The provider's fee estimates: keys are confirmation targets in blocks, as strings, and
    /// values are fee rates in sat/vB.
    ///
    /// # Errors
    /// Returns a `ProviderError` if the REST request fails or the resulting mappings fail to parse cleanly.
    fn fetch_fee_estimates(&self) -> Result<HashMap<String, f64>, ProviderError>;

    /// The fee rate, in sats/kvb, for confirmation within `target_blocks`.
    ///
    /// Uses the estimate for `target_blocks` if there is one. Otherwise it looks only at the
    /// targets 1 to 25, 144, 504 and 1008: the smallest of them that is at least `target_blocks`
    /// and has an estimate, else the smallest that has one. Without any, it returns
    /// [`Target::DEFAULT_FEE_RATE`].
    ///
    /// # Errors
    /// Passes along `ProviderError` if `fetch_fee_estimates` fails.
    #[allow(clippy::cast_possible_truncation)]
    fn fetch_fee_rate(&self, target_blocks: u32) -> Result<f32, ProviderError> {
        const FALLBACK_TARGETS: [u32; 28] = [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 144, 504, 1008,
        ];

        let estimates = self.fetch_fee_estimates()?;

        let rate = std::iter::once(target_blocks)
            .chain(FALLBACK_TARGETS.into_iter().filter(|&target| target >= target_blocks))
            .chain(FALLBACK_TARGETS)
            .find_map(|target| estimates.get(&target.to_string()));

        // Converts sat/vB to sats/kvb
        Ok(rate.map_or(T::DEFAULT_FEE_RATE, |rate| (rate * 1000.0) as f32))
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::simplicity::bitcoin::{Address, Block, ScriptBuf, Transaction, Txid};

    use crate::bitcoin::{BitcoinNetwork, Utxo};
    use crate::target::Bitcoin;

    use super::*;

    struct StubProvider {
        fee_estimates: HashMap<String, f64>,
    }

    impl ProviderTrait<Bitcoin> for StubProvider {
        fn get_network(&self) -> &BitcoinNetwork {
            &BitcoinNetwork::Regtest
        }

        fn fetch_fee_estimates(&self) -> Result<HashMap<String, f64>, ProviderError> {
            Ok(self.fee_estimates.clone())
        }

        fn broadcast_transaction(&self, _: &Transaction) -> Result<TxReceipt<'_, Bitcoin>, ProviderError> {
            unimplemented!()
        }

        fn wait(&self, _: &Txid) -> Result<(), ProviderError> {
            unimplemented!()
        }

        fn fetch_tip_height(&self) -> Result<u32, ProviderError> {
            unimplemented!()
        }

        fn fetch_tip_block_hash(&self) -> Result<String, ProviderError> {
            unimplemented!()
        }

        fn fetch_tip_timestamp(&self) -> Result<u64, ProviderError> {
            unimplemented!()
        }

        fn fetch_block_hash_at_height(&self, _: u32) -> Result<String, ProviderError> {
            unimplemented!()
        }

        fn fetch_block_txids(&self, _: &str) -> Result<Vec<Txid>, ProviderError> {
            unimplemented!()
        }

        fn fetch_block(&self, _: &str) -> Result<Block, ProviderError> {
            unimplemented!()
        }

        fn fetch_transaction(&self, _: &Txid) -> Result<Transaction, ProviderError> {
            unimplemented!()
        }

        fn fetch_address_utxos(&self, _: &Address) -> Result<Vec<Utxo>, ProviderError> {
            unimplemented!()
        }

        fn fetch_scripthash_utxos(&self, _: &ScriptBuf) -> Result<Vec<Utxo>, ProviderError> {
            unimplemented!()
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn fee_rate_falls_back_to_the_next_target_then_the_smallest() {
        let provider = |estimates: &[(&str, f64)]| StubProvider {
            fee_estimates: estimates
                .iter()
                .map(|(target, rate)| ((*target).to_string(), *rate))
                .collect(),
        };
        let estimates = provider(&[("2", 3.0), ("144", 1.5)]);

        assert_eq!(estimates.fetch_fee_rate(2).unwrap(), 3000.0);
        assert_eq!(estimates.fetch_fee_rate(1).unwrap(), 3000.0);
        assert_eq!(estimates.fetch_fee_rate(30).unwrap(), 1500.0);
        assert_eq!(estimates.fetch_fee_rate(2000).unwrap(), 3000.0);
        assert_eq!(provider(&[]).fetch_fee_rate(1).unwrap(), Bitcoin::DEFAULT_FEE_RATE);
    }
}
