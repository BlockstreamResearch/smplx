use std::io;

use smplx_sdk::provider::{NetworkConvertError, ProviderError};

use smplx_regtest::error::RegtestError;

/// An error setting up a [`TestContext`](crate::TestContext), reading or writing its
/// configuration, or running a program in a unit test.
#[derive(thiserror::Error, Debug)]
pub enum TestError {
    /// Starting or funding the regtest node failed.
    #[error(transparent)]
    Regtest(#[from] RegtestError),

    /// A request to the node or to Esplora failed.
    #[error(transparent)]
    Provider(#[from] ProviderError),

    /// The test configuration file isn't valid TOML for a [`TestConfig`](crate::TestConfig).
    #[error("Failed to deserialize config: '{0}'")]
    ConfigDeserialize(#[from] toml::de::Error),

    /// Reading or writing the test configuration file failed.
    #[error("io error occurred: '{0}'")]
    Io(#[from] io::Error),

    /// The configuration names a network that doesn't exist, in `[test.esplora] network` or
    /// `[test.fuzz] network`.
    #[error(transparent)]
    BadNetworkName(#[from] NetworkConvertError),

    /// A [`NetworkUtils`](crate::NetworkUtils) operation failed.
    #[error("Network utils failed: '{0}'")]
    NetworkUtilsExecution(#[from] NetworkUtilsError),

    /// A unit test couldn't run its program for a reason unrelated to the program's logic, such
    /// as a witness that doesn't fit the program or a transaction the signer can't sign.
    #[error("The test setup is broken: {0}")]
    Setup(String),
}

/// An error from [`NetworkUtils`](crate::NetworkUtils).
#[derive(thiserror::Error, Debug)]
pub enum NetworkUtilsError {
    /// A request to the node or to Esplora failed.
    #[error(transparent)]
    Provider(#[from] ProviderError),

    /// Esplora didn't index the new blocks in time. The message gives the height it reached and
    /// the height expected.
    #[error("Network sync failed: '{0}'")]
    UnsuccessfulSync(String),
}
