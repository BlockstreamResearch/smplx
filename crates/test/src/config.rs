use std::fs;
use std::fs::OpenOptions;
use std::io::Read;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use smplx_regtest::RegtestConfig;
use smplx_sdk::global::Verbosity;

use super::error::TestError;

/// The environment variable that `simplex test` sets to the path of the test configuration file
/// it writes. `#[simplex::test]`, `#[simplex::unit]` and `#[simplex::fuzz]` tests read it, and
/// panic with ``Failed to run this test, required to use `simplex test` `` when it isn't set, as
/// under plain `cargo test`.
pub const TEST_ENV_NAME: &str = "SIMPLEX_TEST_ENV";

/// The default signer's mnemonic when `[test] mnemonic` isn't set: the widely published BIP 39
/// test mnemonic. Anyone can spend funds sent to its addresses, so use it only on regtest.
pub const DEFAULT_TEST_MNEMONIC: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// The default for `[test] bitcoins`, in whole bitcoins, not sats.
pub const DEFAULT_BITCOINS: u64 = 10_000_000;

/// The `[test]` section of `Simplex.toml`.
///
/// `simplex test` writes it to `target/simplex/simplex_test_config.toml` and passes that path to
/// the tests in [`TEST_ENV_NAME`]. Every field is optional in the file.
///
/// Where a test runs depends on [`esplora`](Self::esplora) and [`rpc`](Self::rpc):
///
/// | `[test.esplora]` | `[test.rpc]` | Network |
/// | --- | --- | --- |
/// | not set | ignored | A new regtest node that Simplex starts for each test and stops afterward |
/// | set | set | The regtest node at `[test.rpc] url`, indexed by the Esplora instance at `[test.esplora] url` |
/// | set | not set | The Esplora instance at `[test.esplora] url`, on `[test.esplora] network`, with no node RPC |
///
/// A test can mine blocks with
/// [`TestContext::get_network_utils`](crate::TestContext::get_network_utils) only in the first
/// case.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TestConfig {
    /// The mnemonic of the default signer, which
    /// [`TestContext::get_default_signer`](crate::TestContext::get_default_signer) returns.
    /// Defaults to [`DEFAULT_TEST_MNEMONIC`].
    pub mnemonic: String,
    /// How much the default signer receives, in whole bitcoins, on a regtest node that Simplex
    /// starts. Defaults to [`DEFAULT_BITCOINS`]. Not used with an external network.
    pub bitcoins: u64,
    /// An external Esplora instance to use instead of starting a regtest node. See [`TestConfig`]
    /// for how it combines with [`rpc`](Self::rpc).
    pub esplora: Option<EsploraConfig>,
    /// The RPC interface of an external regtest node. Used only together with
    /// [`esplora`](Self::esplora).
    pub rpc: Option<RpcConfig>,
    /// Settings for `#[simplex::fuzz]` tests.
    pub fuzz: Option<FuzzConfig>,
    /// How much the tests log about program execution. `simplex test -v` raises it.
    pub verbosity: Verbosity,
}

/// The `[test.esplora]` section of `Simplex.toml`: an external Esplora instance for the tests.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct EsploraConfig {
    /// The Esplora API's base URL, such as `http://localhost:3000`.
    pub url: String,
    /// The network the Esplora instance indexes: `Liquid`, `LiquidTestnet` or `ElementsRegtest`.
    /// Ignored when `[test.rpc]` is also set: Simplex then assumes regtest.
    pub network: String,
}

/// The `[test.rpc]` section of `Simplex.toml`: the RPC interface of an external regtest node.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct RpcConfig {
    /// The node's RPC URL, such as `http://localhost:18443`.
    pub url: String,
    /// The RPC user name.
    pub username: String,
    /// The RPC password.
    pub password: String,
}

/// The `[test.fuzz]` section of `Simplex.toml`: settings for `#[simplex::fuzz]` tests.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct FuzzConfig {
    /// How many cases each fuzz test generates. Defaults to proptest's default: 256, or the value
    /// of the `PROPTEST_CASES` environment variable if it's set.
    pub cases: Option<u32>,
    /// A fixed seed, to make runs repeatable. Random by default.
    pub seed: Option<u64>,
    /// The network whose parameters the fuzz test's transactions use: `Liquid`, `LiquidTestnet`
    /// or `ElementsRegtest`. Defaults to `ElementsRegtest`. Fuzz tests don't connect to any
    /// network.
    pub network: Option<String>,
}

impl TestConfig {
    /// Reads a test configuration from a TOML file, such as the one `simplex test` writes.
    ///
    /// # Errors
    ///
    /// Returns [`TestError::Io`] if the file can't be read, and [`TestError::ConfigDeserialize`]
    /// if it isn't a valid test configuration.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, TestError> {
        let mut content = String::new();
        let mut file = OpenOptions::new().read(true).open(path)?;

        file.read_to_string(&mut content)?;

        Ok(toml::from_str(&content)?)
    }

    /// Returns the settings for a regtest node that Simplex starts for a test: this
    /// configuration's mnemonic and amount, with ports assigned automatically and the node's
    /// cookie used for authentication.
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

    /// Writes this configuration to `path` as TOML, creating any missing parent directories and
    /// replacing an existing file.
    ///
    /// # Errors
    ///
    /// Returns [`TestError::Io`] if a directory or the file can't be created or written.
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
