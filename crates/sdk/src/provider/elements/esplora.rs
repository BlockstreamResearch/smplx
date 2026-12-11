use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::str::FromStr;
use std::time::Duration;

use serde::Deserialize;

use ureq::http::StatusCode;

use simplicityhl::elements::encode;
use simplicityhl::elements::{Address, AssetId, Block, BlockHash, OutPoint, Script, Transaction, Txid};

use crate::provider::esplora::{EsploraBlock, TxStatus};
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
        let tx_hex = encode::serialize_hex(tx);
        let url = format!("{}/tx", self.esplora_url);

        let mut response = self
            .agent
            .post(&url)
            .config()
            .timeout_global(Some(self.timeout))
            .build()
            .send(tx_hex)
            .map_err(|e| ProviderError::Request(e.to_string()))?;

        let status = response.status();
        let body = response
            .body_mut()
            .read_to_string()
            .unwrap_or_default()
            .trim()
            .to_owned();

        if !status.is_success() {
            return Err(ProviderError::BroadcastRejected {
                status: status.as_u16(),
                url,
                message: body,
            });
        }

        let returned = Txid::from_str(&body).map_err(|e| ProviderError::InvalidTxid(e.to_string()))?;

        if returned != tx.txid() {
            return Err(ProviderError::UnexpectedTxid {
                expected: tx.txid(),
                returned,
            });
        }

        Ok(TxReceipt::new(self, returned))
    }

    fn wait(&self, txid: &Txid) -> Result<(), ProviderError> {
        let path = format!("/tx/{txid}/status");

        let confirmation_poll = match self.network {
            ElementsNetwork::ElementsRegtest { .. } => Duration::from_millis(100),
            _ => Duration::from_secs(10),
        };

        for _ in 0..self.confirmation_attempts {
            let mut response = self.request(&path)?;

            // Esplora answers 404 for a transaction it hasn't indexed yet
            if response.status() == StatusCode::OK {
                let status: TxStatus = response
                    .body_mut()
                    .read_json()
                    .map_err(|e| ProviderError::Deserialize(e.to_string()))?;

                if status.confirmed {
                    return Ok(());
                }
            } else {
                // Read the error body to the end, so that the connection goes back to the pool.
                let _ = response.body_mut().read_to_vec();
            }

            std::thread::sleep(confirmation_poll);
        }

        Err(ProviderError::Confirmation)
    }

    fn fetch_tip_height(&self) -> Result<u32, ProviderError> {
        self.get_text("/blocks/tip/height")?
            .parse()
            .map_err(|e: std::num::ParseIntError| ProviderError::Deserialize(e.to_string()))
    }

    fn fetch_tip_block_hash(&self) -> Result<String, ProviderError> {
        self.get_text("/blocks/tip/hash")
    }

    fn fetch_tip_timestamp(&self) -> Result<u64, ProviderError> {
        let tip_hash = self.fetch_tip_block_hash()?;
        let block: EsploraBlock = self.get_json(&format!("/block/{tip_hash}"))?;

        Ok(block.timestamp)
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
                expected,
                returned: block.block_hash(),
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
                expected: *txid,
                returned: transaction.txid(),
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
                    return Err(ProviderError::UnexpectedScript(outpoint));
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
