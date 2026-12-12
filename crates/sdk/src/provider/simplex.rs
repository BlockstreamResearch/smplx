use std::collections::HashMap;

use bitcoincore_rpc::Auth;

use crate::target::Target;
use crate::transaction::TxReceipt;

use super::core::ProviderTrait;
use super::error::ProviderError;
use super::{EsploraProvider, NodeRpc};

/// A provider for a regtest node: an [`EsploraProvider`] for queries and a [`NodeRpc`] that mines
/// blocks.
///
/// Every method forwards to `esplora`, except that `broadcast_transaction` also mines one block
/// and waits for the transaction to confirm. So each broadcast advances the height by one. Use it
/// only against a regtest node.
#[derive(Debug)]
pub struct SimplexProvider<T: Target> {
    /// The Esplora provider for handling REST API queries.
    pub esplora: EsploraProvider<T>,
    /// The node RPC client for direct node operations and wallet interaction.
    pub rpc: NodeRpc<T>,
}

impl<T: Target> SimplexProvider<T> {
    /// Creates a provider from the Esplora URL, the node's RPC URL and credentials, and the network.
    ///
    /// # Panics
    /// Panics if the node doesn't answer the RPC client's first request.
    #[must_use]
    pub fn new(esplora_url: String, rpc_url: String, auth: Auth, network: T::Network) -> Self {
        let rpc = NodeRpc::new(rpc_url, auth).unwrap_or_else(|error| panic!("Cannot reach the node: {error}"));

        Self {
            esplora: EsploraProvider::new(esplora_url, network),
            rpc,
        }
    }
}

impl<T: Target> ProviderTrait<T> for SimplexProvider<T>
where
    EsploraProvider<T>: ProviderTrait<T>,
{
    fn get_network(&self) -> &T::Network {
        self.esplora.get_network()
    }

    fn broadcast_transaction(&self, tx: &T::Transaction) -> Result<TxReceipt<'_, T>, ProviderError> {
        let tx_receipt = self.esplora.broadcast_transaction(tx)?;

        self.rpc.generate_blocks(1)?;
        self.esplora.wait(tx_receipt.as_ref())?;

        Ok(TxReceipt::new(self, tx_receipt.txid()))
    }

    fn wait(&self, txid: &T::Txid) -> Result<(), ProviderError> {
        self.esplora.wait(txid)
    }

    fn fetch_tip_height(&self) -> Result<u32, ProviderError> {
        self.esplora.fetch_tip_height()
    }

    fn fetch_tip_block_hash(&self) -> Result<String, ProviderError> {
        self.esplora.fetch_tip_block_hash()
    }

    fn fetch_tip_timestamp(&self) -> Result<u64, ProviderError> {
        self.esplora.fetch_tip_timestamp()
    }

    fn fetch_block_hash_at_height(&self, block_height: u32) -> Result<String, ProviderError> {
        self.esplora.fetch_block_hash_at_height(block_height)
    }

    fn fetch_block_txids(&self, block_hash: &str) -> Result<Vec<T::Txid>, ProviderError> {
        self.esplora.fetch_block_txids(block_hash)
    }

    fn fetch_block(&self, block_hash: &str) -> Result<T::Block, ProviderError> {
        self.esplora.fetch_block(block_hash)
    }

    fn fetch_transaction(&self, txid: &T::Txid) -> Result<T::Transaction, ProviderError> {
        self.esplora.fetch_transaction(txid)
    }

    fn fetch_address_utxos(&self, address: &T::Address) -> Result<Vec<T::Utxo>, ProviderError> {
        self.esplora.fetch_address_utxos(address)
    }

    fn fetch_scripthash_utxos(&self, script: &T::Script) -> Result<Vec<T::Utxo>, ProviderError> {
        self.esplora.fetch_scripthash_utxos(script)
    }

    fn fetch_fee_estimates(&self) -> Result<HashMap<String, f64>, ProviderError> {
        self.esplora.fetch_fee_estimates()
    }
}
