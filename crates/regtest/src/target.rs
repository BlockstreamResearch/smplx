use smplx_sdk::provider::NodeRpc;
use smplx_sdk::target::Target;

use crate::error::RegtestError;

/// What a target's regtest needs: the node pair to start and the way to fund the wallet.
pub trait RegtestTarget: Target {
    /// The node binary, looked up on `PATH`.
    const NODE_BIN: &'static str;
    /// The Esplora indexer binary, looked up on `PATH`.
    const ELECTRS_BIN: &'static str;
    /// Whether the indexer takes `--zmq-addr`.
    const ELECTRS_ZMQ: bool;
    /// The Waterfalls network of the regtest chain, `None` if Waterfalls can't index the chain.
    const WATERFALLS_NETWORK: Option<&'static str>;
    /// The regtest chain name the node and the indexer share.
    const CHAIN: &'static str;
    /// The node arguments of this target, without the RPC, ZMQ and data directory ones.
    const NODE_ARGS: &'static [&'static str];

    /// The network of the regtest chain.
    fn regtest_network() -> Self::Network;

    /// Sends `bitcoins` from the node's wallet to `address` and confirms the transaction.
    ///
    /// # Errors
    /// Returns a `RegtestError` if an RPC call fails or the chain can't fund `bitcoins`.
    fn fund(rpc: &NodeRpc<Self>, address: &Self::Address, bitcoins: u64) -> Result<(), RegtestError>;
}
