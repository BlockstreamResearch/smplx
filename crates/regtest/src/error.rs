use std::io;

use smplx_sdk::provider::RpcError;
use smplx_sdk::wallet::WalletError;

#[derive(thiserror::Error, Debug)]
pub enum RegtestError {
    #[error(transparent)]
    Rpc(#[from] RpcError),

    #[error(transparent)]
    Wallet(#[from] WalletError),

    #[error("Failed to terminate electrs")]
    ElectrsTermination(),

    #[error("Regtest can fund at most {max} bitcoins on Bitcoin, got {bitcoins}")]
    TooManyBitcoins { bitcoins: u64, max: u64 },

    #[error("Failed to deserialize config: '{0}'")]
    ConfigDeserialize(#[from] toml::de::Error),

    #[error("io error occurred: '{0}'")]
    Io(#[from] io::Error),
}
