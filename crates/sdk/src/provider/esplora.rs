use std::fmt::Display;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use ureq::http::{Response, StatusCode};
use ureq::{Agent, Body};

use crate::target::Target;

use super::core::{DEFAULT_CONFIRMATION_ATTEMPTS, DEFAULT_ESPLORA_TIMEOUT_SECS};
use super::error::ProviderError;

/// A provider that talks to an Esplora REST API, such as
/// `https://blockstream.info/liquidtestnet/api`.
///
/// Each request times out after `timeout`. The provider doesn't retry a failed request.
///
/// Requests go over pooled keep-alive connections, so consecutive requests to the same Esplora
/// skip the TCP and TLS handshakes.
#[derive(Debug)]
pub struct EsploraProvider<T: Target> {
    /// The base URL of the Esplora REST API, without a trailing slash.
    pub esplora_url: String,
    /// The network the API serves.
    pub network: T::Network,
    /// The timeout of each request. Default: [`DEFAULT_ESPLORA_TIMEOUT_SECS`].
    pub timeout: Duration,
    /// How many times `wait` polls for a confirmation before giving up. Default:
    /// [`DEFAULT_CONFIRMATION_ATTEMPTS`].
    ///
    /// `wait` polls every 100 ms on regtest and every 10 seconds on other networks, so by default
    /// it gives up after about 1 second or about 90 seconds.
    pub confirmation_attempts: u32,
    /// The HTTP client, which keeps the connection pool.
    pub(super) agent: Agent,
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
    /// timeout and confirmation attempts.
    #[must_use]
    pub fn new(url: String, network: T::Network) -> Self {
        Self {
            esplora_url: url,
            network,
            timeout: Duration::from_secs(DEFAULT_ESPLORA_TIMEOUT_SECS),
            confirmation_attempts: DEFAULT_CONFIRMATION_ATTEMPTS,
            agent: Agent::config_builder()
                // Esplora's error statuses carry information: 404 while a transaction isn't
                // indexed yet, and the node's reason with a rejected broadcast.
                .http_status_as_error(false)
                // ureq would otherwise route requests through `HTTP_PROXY` and the like, even to a
                // local regtest Esplora unless `NO_PROXY` lists it.
                .proxy(None)
                .build()
                .new_agent(),
        }
    }

    /// Posts the hex of a transaction to `/tx`, returning the txid the API answers with.
    pub(super) fn post_transaction(&self, tx_hex: String) -> Result<String, ProviderError> {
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

        Ok(body)
    }

    /// Polls the status of `txid` every `poll` until the transaction confirms, at most
    /// `confirmation_attempts` times.
    pub(super) fn wait_confirmed(&self, txid: &impl Display, poll: Duration) -> Result<(), ProviderError> {
        let path = format!("/tx/{txid}/status");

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

            std::thread::sleep(poll);
        }

        Err(ProviderError::Confirmation)
    }

    /// The height of the chain tip.
    pub(super) fn tip_height(&self) -> Result<u32, ProviderError> {
        self.get_text("/blocks/tip/height")?
            .parse()
            .map_err(|e: std::num::ParseIntError| ProviderError::Deserialize(e.to_string()))
    }

    /// The timestamp of the block with `block_hash`.
    pub(super) fn block_timestamp(&self, block_hash: &str) -> Result<u64, ProviderError> {
        let block: EsploraBlock = self.get_json(&format!("/block/{block_hash}"))?;

        Ok(block.timestamp)
    }

    /// Sends a GET to `path` under the Esplora URL, whatever the response status.
    pub(super) fn request(&self, path: &str) -> Result<Response<Body>, ProviderError> {
        self.agent
            .get(format!("{}{path}", self.esplora_url))
            .config()
            .timeout_global(Some(self.timeout))
            .build()
            .call()
            .map_err(|e| ProviderError::Request(e.to_string()))
    }

    /// Sends a GET to `path`, failing unless the response status is 200.
    pub(super) fn get(&self, path: &str) -> Result<Response<Body>, ProviderError> {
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

    pub(super) fn get_text(&self, path: &str) -> Result<String, ProviderError> {
        let text = self
            .get(path)?
            .body_mut()
            .read_to_string()
            .map_err(|e| ProviderError::Deserialize(e.to_string()))?;

        Ok(text.trim().to_owned())
    }

    pub(super) fn get_json<R: DeserializeOwned>(&self, path: &str) -> Result<R, ProviderError> {
        self.get(path)?
            .body_mut()
            .read_json()
            .map_err(|e| ProviderError::Deserialize(e.to_string()))
    }

    /// The body of a 200 response to a GET of `path`, up to 10 MiB, which holds any Liquid or
    /// Bitcoin block.
    pub(super) fn get_bytes(&self, path: &str) -> Result<Vec<u8>, ProviderError> {
        self.get(path)?
            .body_mut()
            .read_to_vec()
            .map_err(|e| ProviderError::Deserialize(e.to_string()))
    }
}
