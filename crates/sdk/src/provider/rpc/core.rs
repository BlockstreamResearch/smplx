use std::marker::PhantomData;

use bitcoincore_rpc::{Auth, Client, RpcApi};

use serde_json::Value;

use crate::target::Target;

use super::error::RpcError;

/// A lightweight wrapper around the standard `bitcoincore_rpc` `Client` for a node of target `T`.
#[derive(Debug)]
pub struct NodeRpc<T: Target> {
    /// The underlying JSON-RPC client connected to the node.
    pub inner: Client,
    /// The authentication credentials used.
    pub auth: Auth,
    /// The URL endpoint of the node.
    pub url: String,
    target: PhantomData<T>,
}

impl<T: Target> NodeRpc<T> {
    /// Creates a new `NodeRpc` client.
    ///
    /// # Errors
    /// Returns an `RpcError` if it fails to initialize the connection or if a liveness `ping` fails.
    pub fn new(url: String, auth: Auth) -> Result<Self, RpcError> {
        let inner = Client::new(url.as_str(), auth.clone())?;
        inner.ping()?;

        Ok(Self {
            inner,
            auth,
            url,
            target: PhantomData,
        })
    }

    /// Instructs the node to rescan the block chain for missed wallet transactions, from `start`
    /// to `stop`. `None` means the genesis block for `start` and the tip for `stop`.
    ///
    /// # Errors
    /// Returns an `RpcError` if the node fails the RPC call.
    pub fn rescan_blockchain(&self, start: Option<u64>, stop: Option<u64>) -> Result<(), RpcError> {
        const METHOD: &str = "rescanblockchain";

        // Arguments are positional, so a stop height needs the start before it, `null` for the default
        let args: Vec<Value> = match (start, stop) {
            (start, Some(stop)) => vec![start.into(), stop.into()],
            (Some(start), None) => vec![start.into()],
            (None, None) => Vec::new(),
        };

        self.inner.call::<Value>(METHOD, &args)?;

        Ok(())
    }

    /// Mines a specified number of new blocks mapping generated rewards to a newly generated wallet address.
    ///
    /// # Errors
    /// Returns an `RpcError` if generating the address or calling the `generatetoaddress` RPC command fails.
    pub fn generate_blocks(&self, block_num: u64) -> Result<(), RpcError> {
        const METHOD: &str = "generatetoaddress";

        let address = self.new_address("")?;
        self.inner.call::<Value>(METHOD, &[block_num.into(), address.into()])?;

        Ok(())
    }

    /// The number of transactions waiting in the node's mempool.
    ///
    /// # Errors
    /// Returns an `RpcError` if the `getmempoolinfo` call fails or its result has no `size`.
    pub fn mempool_size(&self) -> Result<u64, RpcError> {
        const METHOD: &str = "getmempoolinfo";

        self.inner
            .call::<Value>(METHOD, &[])?
            .get("size")
            .and_then(Value::as_u64)
            .ok_or_else(|| RpcError::UnexpectedReturn(METHOD.into()))
    }

    /// Retrieves the current block chain tip height.
    ///
    /// # Errors
    /// Returns an `RpcError` if the node call fails or yields a JSON structure that does not map successfully to a `u64`.
    pub fn height(&self) -> Result<u64, RpcError> {
        const METHOD: &str = "getblockcount";

        self.inner
            .call::<Value>(METHOD, &[])?
            .as_u64()
            .ok_or_else(|| RpcError::UnexpectedReturn(METHOD.into()))
    }

    /// Retrieves the hash of the block chain tip, as the node prints the hash.
    ///
    /// # Errors
    /// Returns an `RpcError` if the `getbestblockhash` call fails or doesn't return a string.
    pub fn best_block_hash(&self) -> Result<String, RpcError> {
        const METHOD: &str = "getbestblockhash";

        self.inner
            .call::<Value>(METHOD, &[])?
            .as_str()
            .map(ToOwned::to_owned)
            .ok_or_else(|| RpcError::UnexpectedReturn(METHOD.into()))
    }

    /// A new bech32 address of the node's wallet, as the node prints the address.
    ///
    /// # Errors
    /// Returns an `RpcError` if the `getnewaddress` call fails or doesn't return a string.
    pub(super) fn new_address(&self, label: &str) -> Result<String, RpcError> {
        const METHOD: &str = "getnewaddress";

        self.inner
            .call::<Value>(METHOD, &[label.into(), "bech32".into()])?
            .as_str()
            .map(ToOwned::to_owned)
            .ok_or_else(|| RpcError::UnexpectedReturn(METHOD.into()))
    }
}
