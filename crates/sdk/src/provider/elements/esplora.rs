use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::str::FromStr;
use std::time::Duration;

use serde::Deserialize;

use simplicityhl::elements::encode;
use simplicityhl::elements::{Address, AssetId, Block, BlockHash, OutPoint, Script, Transaction, Txid};

use crate::provider::{EsploraProvider, ProviderError, ProviderTrait};
use crate::target::Elements;
use crate::transaction::TxReceipt;
use crate::transaction::elements::UTXO;
use crate::utils::hash_script;

use super::ElementsNetwork;

#[derive(Deserialize)]
struct EsploraUtxo {
    txid: String,
    vout: u32,
    value: Option<u64>,
    asset: Option<String>,
}

impl ProviderTrait<Elements> for EsploraProvider<Elements> {
    fn get_network(&self) -> &ElementsNetwork {
        &self.network
    }

    fn broadcast_transaction(&self, tx: &Transaction) -> Result<TxReceipt<'_, Elements>, ProviderError> {
        let body = self.post_transaction(encode::serialize_hex(tx))?;
        let returned = Txid::from_str(&body).map_err(|e| ProviderError::InvalidTxid(e.to_string()))?;

        if returned != tx.txid() {
            return Err(ProviderError::UnexpectedTxid {
                expected: tx.txid().to_string(),
                returned: returned.to_string(),
            });
        }

        Ok(TxReceipt::new(self, returned))
    }

    fn wait(&self, txid: &Txid) -> Result<(), ProviderError> {
        let poll = match self.network {
            ElementsNetwork::ElementsRegtest { .. } => Duration::from_millis(100),
            _ => Duration::from_secs(10),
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

        if transaction.txid() != *txid {
            return Err(ProviderError::UnexpectedTxid {
                expected: txid.to_string(),
                returned: transaction.txid().to_string(),
            });
        }

        Ok(transaction)
    }

    fn fetch_address_utxos(&self, address: &Address) -> Result<Vec<UTXO>, ProviderError> {
        let utxos: Vec<EsploraUtxo> = self.get_json(&format!("/address/{address}/utxo"))?;

        self.to_utxos(&utxos, &address.script_pubkey())
    }

    fn fetch_scripthash_utxos(&self, script: &Script) -> Result<Vec<UTXO>, ProviderError> {
        let scripthash = hex::encode(hash_script(script));
        let utxos: Vec<EsploraUtxo> = self.get_json(&format!("/scripthash/{scripthash}/utxo"))?;

        self.to_utxos(&utxos, script)
    }

    fn fetch_fee_estimates(&self) -> Result<HashMap<String, f64>, ProviderError> {
        self.get_json("/fee-estimates")
    }
}

impl EsploraProvider<Elements> {
    /// The UTXOs of `utxos`, all locked by `script`. Explicit ones are built from the response alone.
    /// Confidential ones need their transaction for the nonce and range proof.
    fn to_utxos(&self, utxos: &[EsploraUtxo], script: &Script) -> Result<Vec<UTXO>, ProviderError> {
        let mut transactions: HashMap<Txid, Transaction> = HashMap::new();

        utxos
            .iter()
            .map(|utxo| {
                let txid = Txid::from_str(&utxo.txid).map_err(|e| ProviderError::InvalidTxid(e.to_string()))?;
                let outpoint = OutPoint::new(txid, utxo.vout);

                if let (Some(value), Some(asset)) = (utxo.value, &utxo.asset) {
                    let asset = AssetId::from_str(asset).map_err(|e| ProviderError::Deserialize(e.to_string()))?;

                    return Ok(UTXO::explicit(outpoint, script.clone(), value, asset));
                }

                if let Entry::Vacant(entry) = transactions.entry(txid) {
                    entry.insert(self.fetch_transaction(&txid)?);
                }

                let txout = transactions[&txid]
                    .output
                    .get(utxo.vout as usize)
                    .ok_or(ProviderError::BadResponse)?;

                if txout.script_pubkey != *script {
                    return Err(ProviderError::UnexpectedScript(outpoint.to_string()));
                }

                Ok(UTXO {
                    outpoint,
                    txout: txout.clone(),
                    secrets: None,
                })
            })
            .collect()
    }
}
