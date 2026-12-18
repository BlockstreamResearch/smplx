use std::str::FromStr;
use std::time::Duration;

#[cfg(feature = "provider")]
use serde::Deserialize;

use simplicityhl::simplicity::bitcoin::consensus::encode;
use simplicityhl::simplicity::bitcoin::{Block, BlockHash, Transaction, Txid};
#[cfg(feature = "provider")]
use simplicityhl::simplicity::bitcoin::{OutPoint, ScriptBuf};

#[cfg(feature = "provider")]
use crate::provider::EsploraProvider;
use crate::provider::ProviderError;
use crate::provider::hooks::ProviderHooks;
use crate::target::Bitcoin;
#[cfg(feature = "provider")]
use crate::transaction::bitcoin::Utxo;

use super::BitcoinNetwork;

#[cfg(feature = "provider")]
#[derive(Deserialize)]
struct EsploraUtxo {
    txid: String,
    vout: u32,
    value: u64,
}

impl ProviderHooks for Bitcoin {
    type BlockHash = BlockHash;

    fn confirmation_poll(network: &BitcoinNetwork) -> Duration {
        match network {
            // The regtest indexer polls the node for blocks every 5 seconds
            BitcoinNetwork::Regtest => Duration::from_secs(1),
            BitcoinNetwork::Signet => Duration::from_secs(10),
        }
    }

    fn confirmation_timeout(network: &BitcoinNetwork) -> Duration {
        match network {
            // Three polls of the indexer, which can miss one on a loaded machine
            BitcoinNetwork::Regtest => Duration::from_secs(15),
            // A block comes at least every 10 minutes
            BitcoinNetwork::Signet => Duration::from_mins(15),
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
        tx.compute_txid()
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

    /// Bitcoin UTXOs need nothing beyond the listing.
    #[cfg(feature = "provider")]
    fn esplora_utxos(
        provider: &EsploraProvider<Bitcoin>,
        path: &str,
        script: &ScriptBuf,
    ) -> Result<Vec<Utxo>, ProviderError> {
        let utxos: Vec<EsploraUtxo> = provider.get_json(path)?;

        utxos
            .into_iter()
            .map(|utxo| {
                let outpoint = OutPoint::new(Self::parse_txid(&utxo.txid)?, utxo.vout);

                Ok(Utxo::new(outpoint, script.clone(), utxo.value))
            })
            .collect()
    }
}
