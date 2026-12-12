use std::path::PathBuf;

use smplx_build::error::{DependencyValidationError, TomlEditError};
use smplx_sdk::provider::NetworkConvertError;
use smplx_sdk::target::TargetKind;

#[derive(thiserror::Error, Debug)]
pub enum ConfigError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),

    #[error(transparent)]
    TomlEdit(#[from] TomlEditError),

    #[error(transparent)]
    Dependency(#[from] DependencyValidationError),

    #[error(transparent)]
    BadNetworkName(#[from] NetworkConvertError),

    #[error("Network name should be `{expected}` when RPC is specified, got: {network}")]
    NetworkNameUnmatched { expected: &'static str, network: String },

    #[error("`target` belongs in `[project]`, not in `[test]`")]
    TargetInTest,

    #[error("Network `{network}` isn't on the project's target, {target:?}")]
    NetworkNotOnTarget { network: String, target: TargetKind },

    #[error("`bitcoins` is {bitcoins}, but regtest can fund at most {max} on Bitcoin")]
    TooManyBitcoins { bitcoins: u64, max: u64 },

    #[error("Unable to deserialize config: {0}")]
    UnableToDeserialize(toml::de::Error),

    #[error("Unable to get env variable: {0}")]
    UnableToGetEnv(#[from] std::env::VarError),

    #[error("Path isn't a file: '{0}'")]
    PathIsNotFile(PathBuf),

    #[error("Path doesn't exist: '{0}'")]
    PathNotExists(PathBuf),

    #[error("Failed to determine the current directory: {0}")]
    CurrentDir(std::io::Error),

    #[error("Failed to find `Simplex.toml` in current and parent directories")]
    FailedToFindConfig,

    #[error("The config-path must be a path to a Simplex.toml file, got: '{}'", .0.display())]
    InvalidConfigPath(PathBuf),
}
