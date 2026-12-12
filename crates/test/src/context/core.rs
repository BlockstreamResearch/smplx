use std::marker::PhantomData;
use std::path::PathBuf;

use proptest::test_runner::Config as ProptestConfig;

use electrsd::bitcoind::bitcoincore_rpc::Auth;

use simplicityhl::WitnessValues;

use smplx_regtest::client::RegtestClient;
use smplx_regtest::{Regtest, RegtestHooks};
use smplx_sdk::global::GlobalConfig;
use smplx_sdk::program::Program;
use smplx_sdk::program::logger::ProgramLogger;
use smplx_sdk::provider::{EsploraProvider, NodeRpc, ProviderInfo, ProviderTrait, SimplexProvider};
use smplx_sdk::target::Target;
use smplx_sdk::transaction::{FinalTransaction, ProgramInput, UtxoTrait};
use smplx_sdk::utils::random_mnemonic;
use smplx_sdk::wallet::Wallet;

use crate::config::TestConfig;
use crate::error::TestError;
use crate::execution::{Outcome, Rejection, SignedTransaction};
use crate::network_utils::NetworkUtils;

pub use sealed::ContextMode;

#[allow(unreachable_pub)]
mod sealed {
    use smplx_sdk::target::Target;

    pub trait ContextMode {
        type Target: Target;
    }
}

pub struct InitMode<T: Target> {
    target: PhantomData<T>,
}

pub struct RegularMode<T: Target> {
    pub(super) wallet: Wallet<T>,
    pub(super) _provider_info: ProviderInfo,
    pub(super) _client: Option<RegtestClient>,
}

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

pub struct TestContext<Mode: ContextMode> {
    pub(super) config: TestConfig,
    pub(crate) mode: Mode,
}

impl<T: Target> TestContext<InitMode<T>> {
    pub fn new(config_path: PathBuf) -> Result<Self, TestError> {
        let config = TestConfig::from_file(&config_path)?;

        Self::from_config(config)
    }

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
}

impl<T: RegtestHooks> TestContext<InitMode<T>> {
    pub fn regular(self) -> Result<TestContext<RegularMode<T>>, TestError> {
        let mode = RegularMode::setup(self.get_config())?;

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
    pub fn create_wallet(&self, mnemonic: &str) -> Wallet<T> {
        let provider_info = &self.mode._provider_info;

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

    pub fn random_wallet(&self) -> Wallet<T> {
        self.create_wallet(random_mnemonic().as_str())
    }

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
        let provider_info = &self.mode._provider_info;

        let (Some(rpc_url), Some(auth)) = (&provider_info.rpc_url, &provider_info.auth) else {
            panic!("Network utils need a regtest node with RPC access");
        };

        let rpc = NodeRpc::new(rpc_url.clone(), auth.clone()).expect("Failed to create rpc client for network utils");
        let esplora = EsploraProvider::new(provider_info.esplora_url.clone(), *self.get_network());

        NetworkUtils::new(rpc, esplora)
    }
}

impl<T: Target> TestContext<FuzzMode<T>> {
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

impl<T: Target> TestContext<UnitMode<T>> {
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

        let mut transaction = FinalTransaction::new();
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
    pub fn run_in(&self, transaction: &FinalTransaction<T>, index: usize) -> Result<Outcome, TestError> {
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
        transaction: &FinalTransaction<T>,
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
    pub fn get_config(&self) -> &TestConfig {
        &self.config
    }
}

impl<T: RegtestHooks> RegularMode<T> {
    fn setup(config: &TestConfig) -> Result<Self, TestError> {
        let Some(esplora) = config.esplora.clone() else {
            // simplex inner network
            let (client, wallet) = Regtest::from_config::<T>(&config.to_regtest_config())?;

            return Ok(Self {
                wallet,
                _provider_info: ProviderInfo {
                    esplora_url: client.esplora_url(),
                    rpc_url: Some(client.rpc_url()),
                    auth: Some(client.auth()),
                },
                _client: Some(client),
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
            _provider_info: provider_info,
            _client: None,
        })
    }
}

impl<T: Target> Drop for RegularMode<T> {
    fn drop(&mut self) {
        ProgramLogger::flush_logs();

        if let Some(client) = &mut self._client {
            let _ = client.kill();
        }
    }
}
