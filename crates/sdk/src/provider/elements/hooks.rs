#[cfg(feature = "provider")]
use std::collections::HashMap;
#[cfg(feature = "provider")]
use std::collections::hash_map::Entry;
use std::str::FromStr;
use std::time::Duration;

#[cfg(feature = "provider")]
use serde::Deserialize;

#[cfg(feature = "provider")]
use simplicityhl::elements::Script;
use simplicityhl::elements::encode;
#[cfg(feature = "provider")]
use simplicityhl::elements::{AssetId, OutPoint};
use simplicityhl::elements::{Block, BlockHash, Transaction, Txid};

use crate::provider::ProviderError;
use crate::provider::hooks::ProviderHooks;
#[cfg(feature = "provider")]
use crate::provider::{EsploraProvider, ProviderTrait};
use crate::target::Elements;
#[cfg(feature = "provider")]
use crate::transaction::elements::Utxo;

use super::ElementsNetwork;

#[cfg(feature = "provider")]
#[derive(Deserialize)]
struct EsploraUtxo {
    txid: String,
    vout: u32,
    value: Option<u64>,
    asset: Option<String>,
}

impl ProviderHooks for Elements {
    type BlockHash = BlockHash;

    fn confirmation_poll(network: &ElementsNetwork) -> Duration {
        match network {
            ElementsNetwork::ElementsRegtest { .. } => Duration::from_millis(100),
            _ => Duration::from_secs(10),
        }
    }

    fn confirmation_timeout(network: &ElementsNetwork) -> Duration {
        match network {
            // Electrs indexes a regtest block in about 100 ms, but takes seconds on a loaded machine
            ElementsNetwork::ElementsRegtest { .. } => Duration::from_secs(10),
            // A block comes every minute
            _ => Duration::from_secs(90),
        }
    }

    fn serialize_transaction(tx: &Transaction) -> String {
        encode::serialize_hex(tx)
    }

    fn deserialize_transaction(raw: &[u8]) -> Result<Transaction, ProviderError> {
        encode::deserialize(raw).map_err(|e| ProviderError::Deserialize(e.to_string()))
    }

    fn deserialize_block(raw: &[u8]) -> Result<Block, ProviderError> {
        encode::deserialize(raw).map_err(|e| ProviderError::Deserialize(e.to_string()))
    }

    fn txid(tx: &Transaction) -> Txid {
        tx.txid()
    }

    fn block_hash(block: &Block) -> BlockHash {
        block.block_hash()
    }

    fn parse_txid(txid: &str) -> Result<Txid, ProviderError> {
        Txid::from_str(txid).map_err(|e| ProviderError::InvalidTxid(e.to_string()))
    }

    fn parse_block_hash(block_hash: &str) -> Result<BlockHash, ProviderError> {
        BlockHash::from_str(block_hash).map_err(|e| ProviderError::InvalidBlockHash(e.to_string()))
    }

    /// Explicit UTXOs are built from the listing alone. Confidential ones need their transaction
    /// for the nonce and range proof.
    #[cfg(feature = "provider")]
    fn esplora_utxos(
        provider: &EsploraProvider<Elements>,
        path: &str,
        script: &Script,
    ) -> Result<Vec<Utxo>, ProviderError> {
        let utxos: Vec<EsploraUtxo> = provider.get_json(path)?;
        let mut transactions: HashMap<Txid, Transaction> = HashMap::new();

        utxos
            .iter()
            .map(|utxo| {
                let txid = Self::parse_txid(&utxo.txid)?;
                let outpoint = OutPoint::new(txid, utxo.vout);

                if let (Some(value), Some(asset)) = (utxo.value, &utxo.asset) {
                    let asset = AssetId::from_str(asset).map_err(|e| ProviderError::Deserialize(e.to_string()))?;

                    return Ok(Utxo::explicit(outpoint, script.clone(), value, asset));
                }

                if let Entry::Vacant(entry) = transactions.entry(txid) {
                    entry.insert(provider.fetch_transaction(&txid)?);
                }

                let txout = transactions[&txid]
                    .output
                    .get(utxo.vout as usize)
                    .ok_or(ProviderError::BadResponse)?;

                if txout.script_pubkey != *script {
                    return Err(ProviderError::UnexpectedScript(outpoint.to_string()));
                }

                Ok(Utxo {
                    outpoint,
                    txout: txout.clone(),
                    secrets: None,
                })
            })
            .collect()
    }
}
