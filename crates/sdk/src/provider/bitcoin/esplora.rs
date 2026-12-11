use std::collections::HashMap;
use std::str::FromStr;
use std::time::Duration;

use serde::Deserialize;

use simplicityhl::simplicity::bitcoin::consensus::encode;
use simplicityhl::simplicity::bitcoin::hashes::{Hash, sha256};
use simplicityhl::simplicity::bitcoin::{Address, Block, BlockHash, OutPoint, ScriptBuf, Transaction, Txid};

use crate::provider::{EsploraProvider, ProviderError, ProviderTrait};
use crate::target::Bitcoin;
use crate::transaction::TxReceipt;
use crate::transaction::bitcoin::UTXO;

use super::BitcoinNetwork;

#[derive(Deserialize)]
struct EsploraUtxo {
    txid: Txid,
    vout: u32,
    value: u64,
}

impl ProviderTrait<Bitcoin> for EsploraProvider<Bitcoin> {
    fn get_network(&self) -> &BitcoinNetwork {
        &self.network
    }

    fn broadcast_transaction(&self, tx: &Transaction) -> Result<TxReceipt<'_, Bitcoin>, ProviderError> {
        let body = self.post_transaction(encode::serialize_hex(tx))?;
        let returned = Txid::from_str(&body).map_err(|e| ProviderError::InvalidTxid(e.to_string()))?;

        if returned != tx.compute_txid() {
            return Err(ProviderError::UnexpectedTxid {
                expected: tx.compute_txid().to_string(),
                returned: returned.to_string(),
            });
        }

        Ok(TxReceipt::new(self, returned))
    }

    fn wait(&self, txid: &Txid) -> Result<(), ProviderError> {
        let poll = match self.network {
            BitcoinNetwork::Regtest => Duration::from_millis(100),
            BitcoinNetwork::Signet => Duration::from_secs(10),
        };

        self.wait_confirmed(txid, poll)
    }

    fn fetch_tip_height(&self) -> Result<u32, ProviderError> {
        self.tip_height()
    }

    fn fetch_tip_block_hash(&self) -> Result<String, ProviderError> {
        self.get_text("/blocks/tip/hash")
    }

    fn fetch_tip_timestamp(&self) -> Result<u64, ProviderError> {
        self.block_timestamp(&self.fetch_tip_block_hash()?)
    }

    fn fetch_block_hash_at_height(&self, block_height: u32) -> Result<String, ProviderError> {
        self.get_text(&format!("/block-height/{block_height}"))
    }

    fn fetch_block_txids(&self, block_hash: &str) -> Result<Vec<Txid>, ProviderError> {
        self.get_json(&format!("/block/{block_hash}/txids"))
    }

    fn fetch_block(&self, block_hash: &str) -> Result<Block, ProviderError> {
        let expected = BlockHash::from_str(block_hash).map_err(|e| ProviderError::InvalidBlockHash(e.to_string()))?;

        let raw = self.get_bytes(&format!("/block/{expected}/raw"))?;
        let block: Block = encode::deserialize(&raw).map_err(|e| ProviderError::Deserialize(e.to_string()))?;

        if block.block_hash() != expected {
            return Err(ProviderError::UnexpectedBlockHash {
                expected: expected.to_string(),
                returned: block.block_hash().to_string(),
            });
        }

        Ok(block)
    }

    fn fetch_transaction(&self, txid: &Txid) -> Result<Transaction, ProviderError> {
        let raw = self.get_bytes(&format!("/tx/{txid}/raw"))?;
        let transaction: Transaction =
            encode::deserialize(&raw).map_err(|e| ProviderError::Deserialize(e.to_string()))?;

        if transaction.compute_txid() != *txid {
            return Err(ProviderError::UnexpectedTxid {
                expected: txid.to_string(),
                returned: transaction.compute_txid().to_string(),
            });
        }

        Ok(transaction)
    }

    fn fetch_address_utxos(&self, address: &Address) -> Result<Vec<UTXO>, ProviderError> {
        let utxos: Vec<EsploraUtxo> = self.get_json(&format!("/address/{address}/utxo"))?;

        Ok(Self::to_utxos(utxos, &address.script_pubkey()))
    }

    fn fetch_scripthash_utxos(&self, script: &ScriptBuf) -> Result<Vec<UTXO>, ProviderError> {
        let scripthash = sha256::Hash::hash(script.as_bytes()).to_byte_array();
        let utxos: Vec<EsploraUtxo> = self.get_json(&format!("/scripthash/{}/utxo", hex::encode(scripthash)))?;

        Ok(Self::to_utxos(utxos, script))
    }

    fn fetch_fee_estimates(&self) -> Result<HashMap<String, f64>, ProviderError> {
        self.get_json("/fee-estimates")
    }
}

impl EsploraProvider<Bitcoin> {
    /// The UTXOs of `utxos`, all locked by `script`. Bitcoin UTXOs need nothing beyond the response.
    fn to_utxos(utxos: Vec<EsploraUtxo>, script: &ScriptBuf) -> Vec<UTXO> {
        utxos
            .into_iter()
            .map(|utxo| UTXO::new(OutPoint::new(utxo.txid, utxo.vout), script.clone(), utxo.value))
            .collect()
    }
}
