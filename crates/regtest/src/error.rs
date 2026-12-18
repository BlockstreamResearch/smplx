use std::io;

use smplx_sdk::provider::RpcError;
use smplx_sdk::target::TargetKind;
use smplx_sdk::wallet::WalletError;

#[derive(thiserror::Error, Debug)]
pub enum RegtestError {
    #[error(transparent)]
    Rpc(#[from] RpcError),

    #[error(transparent)]
    Wallet(#[from] WalletError),

    #[error("Failed to terminate electrs")]
    ElectrsTermination,

    #[error("Failed to start waterfalls: '{0}'")]
    WaterfallsStart(io::Error),

    #[error("Waterfalls doesn't support the {0} regtest")]
    WaterfallsUnsupported(TargetKind),

    #[error("Waterfalls exited with {status}, its log ends with:\n{log}")]
    WaterfallsExited { status: String, log: String },

    #[error("Waterfalls didn't index the node tip {tip_hash} within 10 seconds, its log ends with:\n{log}")]
    WaterfallsSync { tip_hash: String, log: String },

    #[error("Regtest can fund at most {max} bitcoins on Bitcoin, got {bitcoins}")]
    TooManyBitcoins { bitcoins: u64, max: u64 },

    #[error("Failed to deserialize config: '{0}'")]
    ConfigDeserialize(#[from] toml::de::Error),

    #[error("io error occurred: '{0}'")]
    Io(#[from] io::Error),
}
