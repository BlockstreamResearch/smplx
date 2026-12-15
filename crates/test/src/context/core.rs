use std::marker::PhantomData;
use std::path::PathBuf;
use std::str::FromStr;

use proptest::test_runner::{Config as ProptestConfig, FileFailurePersistence, RngSeed};

use semver::Version;

use electrsd::bitcoind::bitcoincore_rpc::Auth;

use simplicityhl::WitnessValues;

use smplx_regtest::client::RegtestClient;
use smplx_regtest::{Regtest, RegtestTarget};
use smplx_sdk::global::GlobalConfig;
use smplx_sdk::program::Program;
use smplx_sdk::program::logger::ProgramLogger;
use smplx_sdk::provider::{EsploraProvider, NodeRpc, ProviderInfo, ProviderTrait, SimplexProvider};
use smplx_sdk::target::Target;
use smplx_sdk::transaction::{DraftTransaction, ProgramInput, UtxoTrait};
use smplx_sdk::utils::random_mnemonic;
use smplx_sdk::wallet::Wallet;

use crate::config::TestConfig;
use crate::error::TestError;
use crate::execution::{Outcome, Rejection, SignedTransaction};
use crate::fuzz::{FuzzTarget, Scenario, SimplexFuzzEngine};
use crate::network_utils::NetworkUtils;

pub use sealed::ContextMode;

#[allow(unreachable_pub)]
mod sealed {
    use smplx_sdk::target::Target;

    /// The mode of a [`TestContext`](crate::TestContext). Only this crate implements the trait.
    pub trait ContextMode {
        /// The target the mode runs on.
        type Target: Target;
    }
}

/// A context that has read the config and hasn't picked a mode yet.
pub struct InitMode<T: Target> {
    target: PhantomData<T>,
}

/// Runs integration tests against a regtest node pair, or the configured Esplora and RPC.
///
/// The default wallet comes from the config's mnemonic and is funded on the internal regtest.
pub struct RegularMode<T: Target> {
    pub(super) wallet: Wallet<T>,
    pub(super) provider_info: ProviderInfo,
    pub(super) client: Option<RegtestClient>,
}

/// Runs fuzz tests locally, without a node.
///
/// The default wallet comes from the config's mnemonic and has no provider.
pub struct FuzzMode<T: Target> {
    pub(super) wallet: Wallet<T>,
    pub(super) proptest_config: ProptestConfig,
}

/// Runs programs locally for unit tests, without a node.
///
/// The default wallet comes from the config's mnemonic and has no provider. Programs always run on
/// regtest.
pub struct UnitMode<T: Target> {
    pub(super) wallet: Wallet<T>,
}

impl<T: Target> ContextMode for InitMode<T> {
    type Target = T;
}

impl<T: Target> ContextMode for RegularMode<T> {
    type Target = T;
}

impl<T: Target> ContextMode for FuzzMode<T> {
    type Target = T;
}

impl<T: Target> ContextMode for UnitMode<T> {
    type Target = T;
}

/// The context a Simplex test receives, in the mode of its attribute.
pub struct TestContext<Mode: ContextMode> {
    pub(super) config: TestConfig,
    pub(crate) mode: Mode,
}

impl<T: Target> TestContext<InitMode<T>> {
    /// Reads the config that `simplex test` wrote at `config_path`.
    ///
    /// # Errors
    /// Returns a [`TestError`] when the config can't be read, [`TestError::OutdatedCli`] when an
    /// older `simplex` wrote the config.
    pub fn new(config_path: PathBuf) -> Result<Self, TestError> {
        let config = TestConfig::from_file(&config_path)?;

        Self::check_simplex_version(config.simplex_version.as_deref())?;

        Self::from_config(config)
    }

    /// Takes a loaded config and sets the global verbosity from the config.
    ///
    /// # Errors
    /// Returns [`TestError::TargetMismatch`] when the project's target isn't the test's.
    pub fn from_config(config: TestConfig) -> Result<Self, TestError> {
        if config.target != T::KIND {
            return Err(TestError::TargetMismatch {
                config: config.target,
                test: T::KIND,
            });
        }

        // error is ignored because we assume that all tests use the same verbosity
        let _ = GlobalConfig::set_global_config(config.verbosity);

        Ok(Self {
            config,
            mode: InitMode { target: PhantomData },
        })
    }

    /// An older CLI may leave out settings this crate reads, such as the target.
    fn check_simplex_version(cli: Option<&str>) -> Result<(), TestError> {
        let test = env!("CARGO_PKG_VERSION");
        let test_version = Version::parse(test).expect("the crate version is semver");

        if cli
            .and_then(|cli| Version::parse(cli).ok())
            .is_some_and(|cli| cli >= test_version)
        {
            return Ok(());
        }

        Err(TestError::OutdatedCli {
            cli: cli.map(str::to_string),
            test,
        })
    }
}

impl<T: RegtestTarget> TestContext<InitMode<T>> {
    /// Switches to [`RegularMode`], starting the internal regtest unless the config names an
    /// Esplora.
    ///
    /// # Errors
    /// Returns a [`TestError`] when the regtest can't start or the config's network is unknown.
    pub fn regular(self) -> Result<TestContext<RegularMode<T>>, TestError> {
        let mode = RegularMode::setup(self.get_config())?;

        Ok(TestContext {
            config: self.config,
            mode,
        })
    }

    /// Switches to [`FuzzMode`]; no node is started.
    ///
    /// # Errors
    /// Returns [`TestError::BadNetworkName`] when `[test.fuzz]` names a network the target doesn't have.
    pub fn fuzz(
        self,
        test_name: &'static str,
        source_file: &'static str,
    ) -> Result<TestContext<FuzzMode<T>>, TestError> {
        let mode = FuzzMode::setup(self.get_config(), test_name, source_file)?;

        Ok(TestContext {
            config: self.config,
            mode,
        })
    }

    /// Switches to [`UnitMode`]; no node is started.
    #[must_use]
    pub fn unit(self) -> TestContext<UnitMode<T>> {
        let wallet = Wallet::from_mnemonic(self.config.mnemonic.as_str(), T::regtest_network());

        TestContext {
            config: self.config,
            mode: UnitMode { wallet },
        }
    }
}

impl<T: Target> TestContext<RegularMode<T>> {
    /// Creates a wallet from `mnemonic`, with a provider for this context's network.
    pub fn create_wallet(&self, mnemonic: &str) -> Wallet<T> {
        let provider_info = &self.mode.provider_info;

        let provider: Box<dyn ProviderTrait<T>> = match (&provider_info.rpc_url, &provider_info.auth) {
            // local regtest or external regtest
            (Some(rpc_url), Some(auth)) => Box::new(SimplexProvider::new(
                provider_info.esplora_url.clone(),
                rpc_url.clone(),
                auth.clone(),
                *self.get_network(),
            )),
            // external esplora
            _ => Box::new(EsploraProvider::new(
                provider_info.esplora_url.clone(),
                *self.get_network(),
            )),
        };

        Wallet::new(mnemonic, provider)
    }

    /// Creates a wallet from a random mnemonic, with a provider for this context's network.
    pub fn random_wallet(&self) -> Wallet<T> {
        self.create_wallet(random_mnemonic().as_str())
    }

    /// Returns the default wallet, created from the config.
    pub fn get_default_wallet(&self) -> &Wallet<T> {
        &self.mode.wallet
    }

    /// # Panics
    /// Panics when the wallet was built without a provider.
    pub fn get_default_provider(&self) -> &dyn ProviderTrait<T> {
        self.mode
            .wallet
            .get_provider()
            .expect("a test context always has a provider")
    }

    /// # Panics
    /// Panics when the wallet was built without a provider.
    pub fn get_network(&self) -> &T::Network {
        self.get_default_provider().get_network()
    }

    /// # Panics
    /// Panics when the context has no node RPC, as with an external Esplora.
    pub fn get_network_utils(&self) -> NetworkUtils<T> {
        let provider_info = &self.mode.provider_info;

        let (Some(rpc_url), Some(auth)) = (&provider_info.rpc_url, &provider_info.auth) else {
            panic!("Network utils need a regtest node with RPC access");
        };

        let rpc = NodeRpc::new(rpc_url.clone(), auth.clone()).expect("Failed to create rpc client for network utils");
        let esplora = EsploraProvider::new(provider_info.esplora_url.clone(), *self.get_network());

        NetworkUtils::new(rpc, esplora)
    }
}

impl<T: Target> TestContext<FuzzMode<T>> {
    /// Creates a wallet from `mnemonic`, without a provider.
    pub fn create_wallet(&self, mnemonic: &str) -> Wallet<T> {
        Wallet::from_mnemonic(mnemonic, *self.get_network())
    }

    /// Creates a random wallet from a random mnemonic.
    pub fn random_wallet(&self) -> Wallet<T> {
        self.create_wallet(random_mnemonic().as_str())
    }

    /// Returns the default wallet, created from the config.
    pub fn get_default_wallet(&self) -> &Wallet<T> {
        &self.mode.wallet
    }

    /// Returns the current network configuration.
    pub fn get_network(&self) -> &T::Network {
        self.mode.wallet.get_network()
    }

    /// Returns the current proptest configuration.
    pub fn get_fuzz_config(&self) -> &ProptestConfig {
        &self.mode.proptest_config
    }
}

impl<T: FuzzTarget> TestContext<FuzzMode<T>> {
    /// Builds a fuzz engine for `scenario` with this context's proptest configuration and a fresh
    /// copy of the default wallet, so it can be called repeatedly.
    pub fn engine(&self, scenario: Scenario<T>) -> SimplexFuzzEngine<T> {
        SimplexFuzzEngine::new(
            self.mode.proptest_config.clone(),
            self.create_wallet(self.config.mnemonic.as_str()),
            scenario,
        )
    }
}

impl<T: Target> TestContext<UnitMode<T>> {
    /// Creates a wallet from `mnemonic`, without a provider.
    pub fn create_wallet(&self, mnemonic: &str) -> Wallet<T> {
        Wallet::from_mnemonic(mnemonic, *self.get_network())
    }

    /// Creates a random wallet from a random mnemonic.
    pub fn random_wallet(&self) -> Wallet<T> {
        self.create_wallet(random_mnemonic().as_str())
    }

    /// Returns the default wallet, created from the config.
    pub fn get_default_wallet(&self) -> &Wallet<T> {
        &self.mode.wallet
    }

    /// Returns the network programs run on, always regtest.
    pub fn get_network(&self) -> &T::Network {
        self.mode.wallet.get_network()
    }

    /// Runs `program` with `witness`, spending one fake UTXO locked to the program in a
    /// transaction with no other inputs or outputs.
    ///
    /// # Errors
    /// Returns [`TestError::Setup`] when the failure comes from the test setup rather than the
    /// program, e.g. when the witness does not fit the program.
    pub fn run(
        &self,
        program: impl AsRef<Program<T>>,
        witness: impl Into<WitnessValues>,
    ) -> Result<Outcome, TestError> {
        let program = program.as_ref();
        let script = program.get_script_pubkey(self.get_network());
        let input = T::Utxo::explicit(T::OutPoint::default(), script, 0, self.get_network()).into_input();

        let mut transaction = DraftTransaction::new();
        transaction.add_program_input(input, ProgramInput::new(Box::new(program.clone()), witness), None);

        self.run_in(&transaction, 0)
    }

    /// Signs `transaction` with the default wallet and runs the program of input `index`.
    ///
    /// # Errors
    /// Returns [`TestError::Setup`] when the failure comes from the test setup rather than the
    /// program, e.g. when signing fails.
    ///
    /// # Panics
    /// Panics when input `index` does not exist or runs no program.
    pub fn run_in(&self, transaction: &DraftTransaction<T>, index: usize) -> Result<Outcome, TestError> {
        self.run_in_signed_by(transaction, index, self.get_default_wallet())
    }

    /// Signs `transaction` with `wallet` and runs the program of input `index`.
    ///
    /// # Errors
    /// Returns [`TestError::Setup`] when the failure comes from the test setup rather than the
    /// program, e.g. when signing fails.
    ///
    /// # Panics
    /// Panics when input `index` does not exist or runs no program.
    pub fn run_in_signed_by(
        &self,
        transaction: &DraftTransaction<T>,
        index: usize,
        wallet: &Wallet<T>,
    ) -> Result<Outcome, TestError> {
        let outcome = SignedTransaction::new(wallet, transaction).and_then(|signed| signed.run(index));

        ProgramLogger::flush_logs();

        outcome.map_err(|error| TestError::Setup(error.to_string()))
    }

    /// # Panics
    /// Panics unless `program` accepts `witness`.
    #[track_caller]
    pub fn accepts(&self, program: impl AsRef<Program<T>>, witness: impl Into<WitnessValues>) {
        let outcome = self.expect_run(program, witness);

        assert!(outcome.is_accepted(), "expected accepted, got {outcome}");
    }

    /// # Panics
    /// Panics unless `program` rejects `witness`, for any reason.
    #[track_caller]
    pub fn rejects(&self, program: impl AsRef<Program<T>>, witness: impl Into<WitnessValues>) {
        let outcome = self.expect_run(program, witness);

        assert!(!outcome.is_accepted(), "expected rejected, got {outcome}");
    }

    /// # Panics
    /// Panics unless `program` rejects `witness` for `rejection`.
    #[track_caller]
    pub fn rejects_with(
        &self,
        program: impl AsRef<Program<T>>,
        witness: impl Into<WitnessValues>,
        rejection: Rejection,
    ) {
        let outcome = self.expect_run(program, witness);

        assert_eq!(
            outcome,
            Outcome::Rejected(rejection),
            "expected rejected ({rejection}), got {outcome}"
        );
    }

    #[track_caller]
    fn expect_run(&self, program: impl AsRef<Program<T>>, witness: impl Into<WitnessValues>) -> Outcome {
        self.run(program, witness).unwrap_or_else(|error| panic!("{error}"))
    }
}

impl<M: ContextMode> TestContext<M> {
    /// Returns the test config.
    pub fn get_config(&self) -> &TestConfig {
        &self.config
    }
}

impl<T: RegtestTarget> RegularMode<T> {
    fn setup(config: &TestConfig) -> Result<Self, TestError> {
        let Some(esplora) = config.esplora.clone() else {
            // simplex inner network
            let (client, wallet) = Regtest::from_config::<T>(&config.to_regtest_config())?;

            return Ok(Self {
                wallet,
                provider_info: ProviderInfo {
                    esplora_url: client.esplora_url(),
                    rpc_url: Some(client.rpc_url()),
                    auth: Some(client.auth()),
                },
                client: Some(client),
            });
        };

        let (provider, provider_info): (Box<dyn ProviderTrait<T>>, ProviderInfo) = match config.rpc.clone() {
            // custom regtest case
            Some(rpc) => {
                let auth = Auth::UserPass(rpc.username, rpc.password);
                let provider =
                    SimplexProvider::new(esplora.url.clone(), rpc.url.clone(), auth.clone(), T::regtest_network());

                let provider_info = ProviderInfo {
                    esplora_url: esplora.url,
                    rpc_url: Some(rpc.url),
                    auth: Some(auth),
                };

                (Box::new(provider), provider_info)
            }
            // external esplora network
            None => {
                let network = esplora.network.parse::<T::Network>()?;
                let provider = EsploraProvider::new(esplora.url.clone(), network);

                let provider_info = ProviderInfo {
                    esplora_url: esplora.url,
                    rpc_url: None,
                    auth: None,
                };

                (Box::new(provider), provider_info)
            }
        };

        Ok(Self {
            wallet: Wallet::new(config.mnemonic.as_str(), provider),
            provider_info,
            client: None,
        })
    }
}

impl<T: Target> Drop for RegularMode<T> {
    fn drop(&mut self) {
        ProgramLogger::flush_logs();

        if let Some(client) = &mut self.client {
            let _ = client.kill();
        }
    }
}

impl<T: RegtestTarget> FuzzMode<T> {
    fn setup(config: &TestConfig, test_name: &'static str, source_file: &'static str) -> Result<Self, TestError> {
        const FUZZ_FAILURES_DIRECTORY_NAME: &str = "fuzz-failures";

        let mut proptest_config = ProptestConfig {
            verbose: config.verbosity as u32,
            test_name: Some(test_name),
            fork: false,
            max_shrink_iters: 0,
            source_file: Some(source_file),
            ..ProptestConfig::default()
        };

        if let Some(persistence) = proptest_config.failure_persistence.as_mut() {
            *persistence = Box::new(FileFailurePersistence::SourceParallel(FUZZ_FAILURES_DIRECTORY_NAME));
        }

        let mut network = T::regtest_network();

        if let Some(fuzz_config) = config.fuzz.as_ref() {
            if let Some(cases) = fuzz_config.cases {
                proptest_config.cases = cases;
            }

            if let Some(seed) = fuzz_config.seed {
                proptest_config.rng_seed = RngSeed::Fixed(seed);
            }

            if let Some(net) = fuzz_config.network.as_ref() {
                network = T::Network::from_str(net.as_str())?;
            }
        }

        let wallet = Wallet::from_mnemonic(config.mnemonic.as_str(), network);

        Ok(Self {
            proptest_config,
            wallet,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use smplx_sdk::elements::Elements;
    use smplx_sdk::provider::NetworkConvertError;
    use smplx_sdk::target::TargetKind;

    use super::*;

    #[test]
    fn invalid_network_returns_error() {
        let config = format!(
            r#"
            simplex_version = "{}"
            mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
            bitcoins = 10000

            [esplora]
            url = "http://localhost:3000"
            network = "InvalidNetwork"
        "#,
            env!("CARGO_PKG_VERSION")
        );

        let path = std::env::temp_dir().join("smplx_test_invalid_network.toml");
        fs::write(&path, config).unwrap();

        let result = TestContext::<InitMode<Elements>>::new(path.clone()).and_then(TestContext::regular);
        fs::remove_file(path).unwrap();
        let Err(e) = result else {
            panic!("expected BadNetworkName error")
        };
        assert!(
            matches!(e, TestError::BadNetworkName(NetworkConvertError::BadNetworkName(ref s)) if s == "InvalidNetwork"),
            "expected BadNetworkName, got: {e}"
        );
    }

    #[test]
    fn invalid_fuzz_network_returns_error() {
        let config = TestConfig {
            fuzz: Some(crate::config::FuzzConfig {
                network: Some("InvalidNetwork".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let result = TestContext::<InitMode<Elements>>::from_config(config)
            .unwrap()
            .fuzz("invalid_fuzz_network_returns_error", file!());
        let Err(e) = result else {
            panic!("expected BadNetworkName error")
        };
        assert!(
            matches!(e, TestError::BadNetworkName(NetworkConvertError::BadNetworkName(ref s)) if s == "InvalidNetwork"),
            "expected BadNetworkName, got: {e}"
        );
    }

    #[test]
    fn target_mismatch_returns_error() {
        let config = TestConfig {
            target: TargetKind::Bitcoin,
            ..Default::default()
        };

        let Err(e) = TestContext::<InitMode<Elements>>::from_config(config) else {
            panic!("expected TargetMismatch error")
        };
        assert!(
            matches!(
                e,
                TestError::TargetMismatch {
                    config: TargetKind::Bitcoin,
                    test: TargetKind::Elements
                }
            ),
            "expected TargetMismatch, got: {e}"
        );
    }

    #[test]
    fn config_of_an_older_cli_is_rejected() {
        let path = std::env::temp_dir().join(format!("smplx_test_cli_version_{}.toml", std::process::id()));
        let load = |config: &str| {
            fs::write(&path, config).unwrap();
            TestContext::<InitMode<Elements>>::new(path.clone())
        };

        let without_version = load("bitcoins = 10000");
        let older = load(r#"simplex_version = "0.3.1""#);
        let current = load(&format!(r#"simplex_version = "{}""#, env!("CARGO_PKG_VERSION")));
        fs::remove_file(&path).unwrap();

        assert!(matches!(without_version, Err(TestError::OutdatedCli { cli: None, .. })));
        assert!(matches!(older, Err(TestError::OutdatedCli { cli: Some(ref cli), .. }) if cli == "0.3.1"));
        assert!(current.is_ok());
    }
}
