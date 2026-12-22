use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde::de::DeserializeOwned;

use ureq::http::{Response, StatusCode, Uri};
use ureq::{Agent, Body};

use crate::target::Target;
use crate::transaction::{AddressTrait, ScriptTrait, TxReceipt};
use crate::utils::hash_script;

use super::core::{DEFAULT_ESPLORA_TIMEOUT_SECS, ProviderTrait};
use super::error::ProviderError;

/// A provider that talks to an Esplora REST API, such as
/// `https://blockstream.info/liquidtestnet/api`.
///
/// Each request times out after `timeout`. The provider doesn't retry a failed request.
///
/// Requests go over pooled keep-alive connections, so consecutive requests to the same Esplora
/// skip the TCP and TLS handshakes.
///
/// Requests use the proxy from `HTTPS_PROXY` and similar variables, unless `url` points to this machine.
#[derive(Debug)]
pub struct EsploraProvider<T: Target> {
    /// The base URL of the Esplora REST API, without a trailing slash.
    pub esplora_url: String,
    /// The network the API serves.
    pub network: T::Network,
    /// The timeout of each request. Default: [`DEFAULT_ESPLORA_TIMEOUT_SECS`].
    pub timeout: Duration,
    /// How long `wait` waits for a confirmation. Default: about 1.5 block intervals, so 15 minutes on
    /// Bitcoin signet and 90 seconds on Liquid. On regtest, 15 seconds on Bitcoin and 10 on
    /// Elements, so the indexer of a loaded machine can catch up.
    ///
    /// `wait` polls every 10 seconds on public networks, every second on Bitcoin regtest and every
    /// 100 ms on Elements regtest.
    pub confirmation_timeout: Duration,
    /// The HTTP client, which keeps the connection pool.
    agent: Agent,
}

#[derive(Deserialize)]
struct TxStatus {
    confirmed: bool,
}

#[derive(Deserialize)]
struct EsploraBlock {
    timestamp: u64,
}

impl<T: Target> EsploraProvider<T> {
    /// Creates a provider for the Esplora API at `url`, which serves `network`, with the default
    /// request and confirmation timeouts.
    #[must_use]
    pub fn new(url: String, network: T::Network) -> Self {
        let mut config = Agent::config_builder()
            // Esplora's error statuses carry information: 404 while a transaction isn't
            // indexed yet, and the node's reason with a rejected broadcast.
            .http_status_as_error(false);

        // A proxy can't reach a local regtest Esplora, and `NO_PROXY` may not list this machine
        if Self::is_loopback(&url) {
            config = config.proxy(None);
        }

        Self {
            esplora_url: url,
            network,
            timeout: Duration::from_secs(DEFAULT_ESPLORA_TIMEOUT_SECS),
            confirmation_timeout: T::confirmation_timeout(&network),
            agent: config.build().new_agent(),
        }
    }

    /// Parses the JSON body of a 200 response to a GET of `path`.
    pub(super) fn get_json<R: DeserializeOwned>(&self, path: &str) -> Result<R, ProviderError> {
        self.get(path)?
            .body_mut()
            .read_json()
            .map_err(|e| ProviderError::Deserialize(e.to_string()))
    }

    /// Whether the host of `url` is this machine.
    fn is_loopback(url: &str) -> bool {
        let Ok(uri) = url.parse::<Uri>() else {
            return false;
        };
        let host = uri.host().unwrap_or_default();
        let address = host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>();

        host.eq_ignore_ascii_case("localhost") || address.is_ok_and(|address| address.is_loopback())
    }

    /// Sends a GET to `path` under the Esplora URL, whatever the response status.
    fn request(&self, path: &str) -> Result<Response<Body>, ProviderError> {
        self.agent
            .get(format!("{}{path}", self.esplora_url))
            .config()
            .timeout_global(Some(self.timeout))
            .build()
            .call()
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    /// Sends a GET to `path`, failing unless the response status is 200.
    fn get(&self, path: &str) -> Result<Response<Body>, ProviderError> {
        let response = self.request(path)?;
        let status = response.status();

        if status != StatusCode::OK {
            return Err(ProviderError::Request(format!(
                "HTTP {}: {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or_default()
            )));
        }

        Ok(response)
    }

    fn get_text(&self, path: &str) -> Result<String, ProviderError> {
        let text = self
            .get(path)?
            .body_mut()
            .read_to_string()
            .map_err(|e| ProviderError::Deserialize(e.to_string()))?;

        Ok(text.trim().to_owned())
    }

    /// The body of a 200 response to a GET of `path`, up to 10 MiB, which holds any Liquid or
    /// Bitcoin block.
    fn get_bytes(&self, path: &str) -> Result<Vec<u8>, ProviderError> {
        self.get(path)?
            .body_mut()
            .read_to_vec()
            .map_err(|e| ProviderError::Deserialize(e.to_string()))
    }
}

impl<T: Target> ProviderTrait<T> for EsploraProvider<T> {
    fn get_network(&self) -> &T::Network {
        &self.network
    }

    fn broadcast_transaction(&self, tx: &T::Transaction) -> Result<TxReceipt<'_, T>, ProviderError> {
        let url = format!("{}/tx", self.esplora_url);

        let mut response = self
            .agent
            .post(&url)
            .config()
            .timeout_global(Some(self.timeout))
            .build()
            .send(T::serialize_transaction(tx))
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

        let expected = T::txid(tx);
        let returned = T::parse_txid(&body)?;

        if returned != expected {
            return Err(ProviderError::UnexpectedTxid {
                expected: expected.to_string(),
                returned: returned.to_string(),
            });
        }

        Ok(TxReceipt::new(self, returned))
    }

    fn wait(&self, txid: &T::Txid) -> Result<(), ProviderError> {
        let path = format!("/tx/{txid}/status");
        let poll = T::confirmation_poll(&self.network);
        let deadline = Instant::now() + self.confirmation_timeout;

        loop {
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

            if Instant::now() >= deadline {
                return Err(ProviderError::Confirmation);
            }

            std::thread::sleep(poll);
        }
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

    fn fetch_block_txids(&self, block_hash: &str) -> Result<Vec<T::Txid>, ProviderError> {
        let txids: Vec<String> = self.get_json(&format!("/block/{block_hash}/txids"))?;

        txids.iter().map(|txid| T::parse_txid(txid)).collect()
    }

    fn fetch_block(&self, block_hash: &str) -> Result<T::Block, ProviderError> {
        let expected = T::parse_block_hash(block_hash)?;

        let block = T::deserialize_block(&self.get_bytes(&format!("/block/{expected}/raw"))?)?;
        let returned = T::block_hash(&block);

        if returned != expected {
            return Err(ProviderError::UnexpectedBlockHash {
                expected: expected.to_string(),
                returned: returned.to_string(),
            });
        }

        Ok(block)
    }

    fn fetch_transaction(&self, txid: &T::Txid) -> Result<T::Transaction, ProviderError> {
        let transaction = T::deserialize_transaction(&self.get_bytes(&format!("/tx/{txid}/raw"))?)?;
        let returned = T::txid(&transaction);

        if returned != *txid {
            return Err(ProviderError::UnexpectedTxid {
                expected: txid.to_string(),
                returned: returned.to_string(),
            });
        }

        Ok(transaction)
    }

    fn fetch_address_utxos(&self, address: &T::Address) -> Result<Vec<T::Utxo>, ProviderError> {
        T::esplora_utxos(self, &format!("/address/{address}/utxo"), &address.script_pubkey())
    }

    fn fetch_scripthash_utxos(&self, script: &T::Script) -> Result<Vec<T::Utxo>, ProviderError> {
        let scripthash = hex::encode(hash_script(script.as_bytes()));

        T::esplora_utxos(self, &format!("/scripthash/{scripthash}/utxo"), script)
    }

    fn fetch_fee_estimates(&self) -> Result<HashMap<String, f64>, ProviderError> {
        self.get_json("/fee-estimates")
    }
}

#[cfg(test)]
mod tests {
    use crate::target::Elements;

    use super::*;

    #[test]
    fn only_local_urls_are_loopback() {
        for url in [
            "http://127.0.0.1:3000",
            "http://localhost:3000/api",
            "http://[::1]:3000",
        ] {
            assert!(EsploraProvider::<Elements>::is_loopback(url), "{url}");
        }

        for url in [
            "https://blockstream.info/liquidtestnet/api",
            "http://192.168.0.2:3000",
            "http://localhost.example.com",
            "http://127.0.0.1@example.com",
        ] {
            assert!(!EsploraProvider::<Elements>::is_loopback(url), "{url}");
        }
    }
}
