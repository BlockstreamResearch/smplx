use std::fs;
use std::fs::OpenOptions;
use std::io::Read;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use smplx_regtest::RegtestConfig;
use smplx_sdk::global::Verbosity;
use smplx_sdk::target::TargetKind;

use super::error::TestError;

/// The environment variable `simplex test` sets to the path of the test config.
pub const TEST_ENV_NAME: &str = "SIMPLEX_TEST_ENV";
/// The default `[test] mnemonic`. The mnemonic is public, so use the default only on regtest.
pub const DEFAULT_TEST_MNEMONIC: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// The default `[test] bitcoins`.
pub const DEFAULT_BITCOINS: u64 = 5_000;

/// The `[test]` section of `Simplex.toml`, which `simplex test` passes to the tests.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TestConfig {
    /// The project's target, taken from `[project]`.
    pub target: TargetKind,
    /// The version of the `simplex` CLI that wrote the config. CLIs before 0.4.1 leave it unset.
    pub simplex_version: Option<String>,
    /// The mnemonic of the default wallet.
    pub mnemonic: String,
    /// The bitcoins the internal regtest sends to the default wallet.
    pub bitcoins: u64,
    /// An Esplora to test against instead of the internal regtest.
    pub esplora: Option<EsploraConfig>,
    /// The RPC of the regtest node behind [`esplora`](Self::esplora).
    pub rpc: Option<RpcConfig>,
    /// The fuzz test settings.
    pub fuzz: Option<FuzzConfig>,
    /// The Simplicity execution log level.
    pub verbosity: Verbosity,
}

/// The `[test.esplora]` section of `Simplex.toml`.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct EsploraConfig {
    /// The Esplora API URL.
    pub url: String,
    /// The Esplora network. Ignored with `[test.rpc]`, which is always regtest.
    pub network: String,
}

/// The `[test.rpc]` section of `Simplex.toml`.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct RpcConfig {
    /// The node RPC URL.
    pub url: String,
    /// The node RPC username.
    pub username: String,
    /// The node RPC password.
    pub password: String,
}

/// The `[test.fuzz]` section of `Simplex.toml`.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct FuzzConfig {
    /// The number of cases per fuzz test. Proptest's default when unset.
    pub cases: Option<u32>,
    /// The fuzzer seed. Random when unset.
    pub seed: Option<u64>,
    /// The network of the fuzz transactions. Regtest when unset.
    pub network: Option<String>,
}

impl TestConfig {
    /// Reads the config from the TOML file at `path`.
    ///
    /// # Errors
    /// Returns a [`TestError`] when the file can't be read or isn't a valid config.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, TestError> {
        let mut content = String::new();
        let mut file = OpenOptions::new().read(true).open(path)?;

        file.read_to_string(&mut content)?;

        Ok(toml::from_str(&content)?)
    }

    /// Returns the internal regtest config: the mnemonic and bitcoins, with automatic ports and cookie
    /// authentication.
    pub fn to_regtest_config(&self) -> RegtestConfig {
        RegtestConfig {
            mnemonic: self.mnemonic.clone(),
            bitcoins: self.bitcoins,
            rpc_port: None,
            esplora_port: None,
            rpc_user: None,
            rpc_password: None,
            ..RegtestConfig::default()
        }
    }

    /// Writes the config to `path` as TOML, creating the parent directories.
    ///
    /// # Errors
    /// Returns [`TestError::Io`] when the file can't be written.
    pub fn to_file(&self, path: &impl AsRef<Path>) -> Result<(), TestError> {
        if let Some(parent_dir) = path.as_ref().parent() {
            fs::create_dir_all(parent_dir)?;
        }

        let mut file = OpenOptions::new().create(true).write(true).truncate(true).open(path)?;

        file.write_all(toml::to_string_pretty(&self).unwrap().as_bytes())?;
        file.flush()?;

        Ok(())
    }
}

impl Default for TestConfig {
    fn default() -> Self {
        Self {
            target: TargetKind::default(),
            simplex_version: None,
            mnemonic: DEFAULT_TEST_MNEMONIC.to_string(),
            bitcoins: DEFAULT_BITCOINS,
            esplora: None,
            rpc: None,
            fuzz: None,
            verbosity: Verbosity::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_and_converts_to_regtest() {
        let path = std::env::temp_dir().join(format!("smplx-test-config-{}.toml", std::process::id()));
        let config = TestConfig {
            mnemonic: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
                .into(),
            bitcoins: 42,
            verbosity: Verbosity::Trace,
            esplora: Some(EsploraConfig {
                url: "http://localhost:3000".into(),
                network: "ElementsRegtest".into(),
            }),
            rpc: Some(RpcConfig {
                url: "http://localhost:18443".into(),
                username: "user".into(),
                password: "password".into(),
            }),
            ..Default::default()
        };

        config.to_file(&path).expect("test config should be written");
        let loaded = TestConfig::from_file(&path).expect("test config should be loaded");
        let regtest = loaded.to_regtest_config();

        assert_eq!(loaded.mnemonic, config.mnemonic);
        assert_eq!(loaded.bitcoins, config.bitcoins);
        assert_eq!(loaded.verbosity, Verbosity::Trace);
        let esplora = loaded.esplora.as_ref().unwrap();
        assert_eq!(esplora.url, "http://localhost:3000");
        assert_eq!(esplora.network, "ElementsRegtest");
        let rpc = loaded.rpc.as_ref().unwrap();
        assert_eq!(rpc.url, "http://localhost:18443");
        assert_eq!(rpc.username, "user");
        assert_eq!(rpc.password, "password");
        assert_eq!(regtest.mnemonic, config.mnemonic);
        assert_eq!(regtest.bitcoins, config.bitcoins);
        assert!(regtest.rpc_port.is_none());
        assert!(regtest.esplora_port.is_none());
        assert!(regtest.rpc_user.is_none());
        assert!(regtest.rpc_password.is_none());
        let _ = std::fs::remove_file(path);
    }
}
