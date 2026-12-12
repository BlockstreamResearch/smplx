use std::io;

use smplx_sdk::provider::{NetworkConvertError, ProviderError};
use smplx_sdk::target::TargetKind;

use smplx_regtest::error::RegtestError;

#[derive(thiserror::Error, Debug)]
pub enum TestError {
    #[error(transparent)]
    Regtest(#[from] RegtestError),

    #[error(transparent)]
    Provider(#[from] ProviderError),

    #[error("Failed to deserialize config: '{0}'")]
    ConfigDeserialize(#[from] toml::de::Error),

    #[error("io error occurred: '{0}'")]
    Io(#[from] io::Error),

    #[error(transparent)]
    BadNetworkName(#[from] NetworkConvertError),

    #[error("Network utils failed: '{0}'")]
    NetworkUtilsExecution(#[from] NetworkUtilsError),

    #[error("The project targets {config}, but the test takes a {test} context")]
    TargetMismatch { config: TargetKind, test: TargetKind },

    #[error("The test setup is broken: {0}")]
    Setup(String),
}

#[derive(thiserror::Error, Debug)]
pub enum NetworkUtilsError {
    #[error(transparent)]
    Provider(#[from] ProviderError),

    #[error("Network sync failed: '{0}'")]
    UnsuccessfulSync(String),
}
