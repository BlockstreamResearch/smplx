use std::io;

use smplx_sdk::provider::{NetworkConvertError, ProviderError};
use smplx_sdk::target::TargetKind;

use smplx_regtest::error::RegtestError;

/// An error from setting up or running a Simplex test.
#[derive(thiserror::Error, Debug)]
pub enum TestError {
    /// The internal regtest failed.
    #[error(transparent)]
    Regtest(#[from] RegtestError),

    /// A node or Esplora request failed.
    #[error(transparent)]
    Provider(#[from] ProviderError),

    /// The test config isn't valid.
    #[error("Failed to deserialize config: '{0}'")]
    ConfigDeserialize(#[from] toml::de::Error),

    /// The test config file can't be read or written.
    #[error("io error occurred: '{0}'")]
    Io(#[from] io::Error),

    /// The config names a network the target doesn't have.
    #[error(transparent)]
    BadNetworkName(#[from] NetworkConvertError),

    /// A [`NetworkUtils`](crate::NetworkUtils) call failed.
    #[error("Network utils failed: '{0}'")]
    NetworkUtilsExecution(#[from] NetworkUtilsError),

    /// The `simplex` CLI that wrote the config is older than this crate, so the config may lack settings.
    #[error(
        "The simplex CLI ({}) is older than smplx-test {test}. Update the CLI with `simplexup`",
        cli.as_deref().unwrap_or("before 0.4.0")
    )]
    OutdatedCli {
        /// The CLI's version, unset before 0.4.0.
        cli: Option<String>,
        /// This crate's version.
        test: &'static str,
    },

    /// The test takes a context of another target than the project's.
    #[error("The project targets {config}, but the test takes a {test} context")]
    TargetMismatch {
        /// The project's target.
        config: TargetKind,
        /// The test's target.
        test: TargetKind,
    },

    /// The test setup is broken, not the contract.
    #[error("The test setup is broken: {0}")]
    Setup(String),
}

/// An error from [`NetworkUtils`](crate::NetworkUtils).
#[derive(thiserror::Error, Debug)]
pub enum NetworkUtilsError {
    /// A node or Esplora request failed.
    #[error(transparent)]
    Provider(#[from] ProviderError),

    /// Esplora didn't reach the mined height in time.
    #[error("Network sync failed: '{0}'")]
    UnsuccessfulSync(String),
}
