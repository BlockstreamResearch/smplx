/// Errors that can occur when calling JSON-RPC methods on a Bitcoin Core or Elements node.
#[derive(thiserror::Error, Debug)]
pub enum RpcError {
    /// The RPC client failed, or the node answered with an error.
    #[error(transparent)]
    Rpc(#[from] bitcoincore_rpc::Error),

    /// The RPC call succeeded, but its result doesn't have the expected type or structure.
    #[error("Node RPC returned an unexpected value for call {0}")]
    UnexpectedReturn(String),
}
