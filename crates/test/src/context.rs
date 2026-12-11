use std::path::PathBuf;
use std::str::FromStr;

use proptest::test_runner::{Config as ProptestConfig, FileFailurePersistence, RngSeed};

use electrsd::bitcoind::bitcoincore_rpc::Auth;

use simplicityhl::WitnessValues;
use simplicityhl::elements::OutPoint;

use smplx_regtest::Regtest;
use smplx_regtest::client::RegtestClient;
use smplx_sdk::global::GlobalConfig;
use smplx_sdk::program::Program;
use smplx_sdk::program::logger::ProgramLogger;
use smplx_sdk::provider::{
    ElementsRpc, EsploraProvider, ProviderInfo, ProviderTrait, SimplexProvider, SimplicityNetwork,
};
use smplx_sdk::signer::Signer;
use smplx_sdk::transaction::{FinalTransaction, PartialInput, ProgramInput, UTXO};
use smplx_sdk::utils::random_mnemonic;

use crate::config::TestConfig;
use crate::error::TestError;
use crate::execution::{Outcome, Rejection, SignedTransaction};
use crate::network_utils::NetworkUtils;

use crate::fuzz::{Scenario, SimplexFuzzEngine};

pub use crate::context::sealed::ContextMode;

#[allow(unreachable_pub)]
mod sealed {
    /// The state a [`TestContext`](super::TestContext) is in: [`InitMode`](super::InitMode),
    /// [`RegularMode`](super::RegularMode), [`FuzzMode`](super::FuzzMode) or
    /// [`UnitMode`](super::UnitMode). Other crates can't implement it.
    pub trait ContextMode {}
}

/// A [`TestContext`] that has read its configuration but isn't connected to a network. To prepare
/// it for a test, call [`TestContext::regular`], [`TestContext::fuzz`] or [`TestContext::unit`].
pub struct InitMode;

/// A [`TestContext`] for a `#[simplex::test]` test, connected to a network. On a regtest node that
/// Simplex starts, the default signer is funded.
pub struct RegularMode {
    signer: Signer,
    _provider_info: ProviderInfo,
    _client: Option<RegtestClient>,
}

/// A [`TestContext`] for a `#[simplex::fuzz]` test. It doesn't connect to any network.
pub struct FuzzMode {
    signer: Signer,
    proptest_config: ProptestConfig,
}

/// A [`TestContext`] for a `#[simplex::unit]` test. It runs programs locally, without a node.
///
/// The default signer comes from the configured mnemonic and has no provider. The context's
/// signers use regtest network parameters, regardless of the configured network. A program runs
/// with the network parameters of the signer that signs its transaction.
pub struct UnitMode {
    signer: Signer,
}

impl ContextMode for InitMode {}
impl ContextMode for RegularMode {}
impl ContextMode for FuzzMode {}
impl ContextMode for UnitMode {}

/// What a `#[simplex::test]`, `#[simplex::unit]` or `#[simplex::fuzz]` test function receives:
/// the test's signers, network and configuration.
///
/// The attribute builds a new context for every test from the configuration `simplex test`
/// passes in [`TEST_ENV_NAME`](crate::TEST_ENV_NAME). In [`RegularMode`], unless `[test.esplora]`
/// points at an external network, that means each test gets its own regtest node: Simplex starts
/// it, funds the default signer, and stops it when the test ends. The chain starts at height 102,
/// and Simplex mines one more block after each broadcast through a test signer, including
/// [`Signer::send`]. Mining blocks or spending funds in one test doesn't affect another, including
/// when `simplex test --test-threads` runs several at once. By default, `simplex test` runs one
/// test at a time.
///
/// A regtest test usually funds a contract with the default signer and then spends from it:
///
/// ```ignore
/// #[simplex::test]
/// fn owner_spends(context: simplex::TestContext) -> anyhow::Result<()> {
///     let signer = context.get_default_signer();
///     let provider = context.get_default_provider();
///     let program = P2pkProgram::new(P2pkArguments {
///         public_key: signer.get_schnorr_public_key().serialize(),
///     });
///     let script = program.get_script_pubkey(context.get_network());
///
///     signer.send(script.clone(), 10_000)?.wait()?;
///     let utxos = provider.fetch_scripthash_utxos(&script)?;
///
///     let mut tx = FinalTransaction::new();
///     tx.add_program_input(
///         PartialInput::new(utxos[0].clone()),
///         ProgramInput::new(Box::new(program.as_ref().clone()), P2pkWitness::default()),
///         Some(ProgramSignature::new("SIGNATURE")),
///     );
///     signer.broadcast(&tx)?.wait()?;
///     Ok(())
/// }
/// ```
pub struct TestContext<Mode: ContextMode = RegularMode> {
    config: TestConfig,
    pub(crate) mode: Mode,
}

impl TestContext<InitMode> {
    /// Reads the test configuration from `config_path`, the file `simplex test` names in
    /// [`TEST_ENV_NAME`](crate::TEST_ENV_NAME), and sets the logging verbosity from it.
    ///
    /// # Errors
    ///
    /// Returns [`TestError::Io`] if the file can't be read, and [`TestError::ConfigDeserialize`]
    /// if it isn't a valid test configuration.
    pub fn new(config_path: PathBuf) -> Result<Self, TestError> {
        let config = TestConfig::from_file(&config_path)?;

        Self::from_config(config)
    }

    /// Creates a context from a configuration already in memory, and sets the logging verbosity
    /// from it.
    ///
    /// The verbosity applies to the whole process, and only the first context created in it
    /// sets the verbosity.
    ///
    /// # Errors
    ///
    /// Doesn't currently return an error.
    pub fn from_config(config: TestConfig) -> Result<Self, TestError> {
        // error is ignored because we assume that all tests use the same verbosity
        let _ = GlobalConfig::set_global_config(config.verbosity);

        Ok(Self {
            config,
            mode: InitMode {},
        })
    }

    /// Connects to the network the configuration names, for a `#[simplex::test]` test. See
    /// [`TestConfig`] for which network that is.
    ///
    /// With no `[test.esplora]`, this starts `elementsd` and `electrs` on automatically assigned
    /// ports, mines 102 blocks, and sends `[test] bitcoins` to the default signer.
    ///
    /// # Errors
    ///
    /// Returns [`TestError::Regtest`] if the node can't be prepared or the default signer can't be
    /// funded, and [`TestError::BadNetworkName`] if `[test.esplora] network` isn't a known network.
    ///
    /// # Panics
    ///
    /// Panics if `elementsd` or `electrs` can't be started, for example because `simplexup`
    /// didn't install them, if a local port for them can't be bound, if the node's cookie file
    /// can't be read, or if Esplora hasn't indexed the default signer's funding after about 10
    /// seconds.
    pub fn regular(self) -> Result<TestContext<RegularMode>, TestError> {
        let mode = RegularMode::setup(self.get_config())?;

        Ok(TestContext::<RegularMode> {
            config: self.config,
            mode,
        })
    }

    /// Prepares the context for a `#[simplex::fuzz]` test, without connecting to any network.
    ///
    /// The proptest configuration takes its case count and seed from `[test.fuzz]`. Proptest saves
    /// failing cases in a `fuzz-failures` directory and replays them on later runs.
    /// `#[simplex::fuzz]` passes `test_name` and `source_file`, which identify the test and locate
    /// that directory.
    ///
    /// # Errors
    ///
    /// Returns [`TestError::BadNetworkName`] if `[test.fuzz] network` isn't a known network.
    pub fn fuzz(self, test_name: &'static str, source_file: &'static str) -> Result<TestContext<FuzzMode>, TestError> {
        let mode = FuzzMode::setup(self.get_config(), test_name, source_file)?;

        Ok(TestContext::<FuzzMode> {
            config: self.config,
            mode,
        })
    }

    /// Switches to [`UnitMode`]; no node is started.
    #[must_use]
    pub fn unit(self) -> TestContext<UnitMode> {
        let signer = Signer::from_mnemonic(self.config.mnemonic.as_str(), SimplicityNetwork::default_regtest());

        TestContext::<UnitMode> {
            config: self.config,
            mode: UnitMode { signer },
        }
    }
}

impl RegularMode {
    fn setup(config: &TestConfig) -> Result<RegularMode, TestError> {
        let client: Option<RegtestClient>;
        let provider_info: ProviderInfo;
        let signer: Signer;

        match config.esplora.clone() {
            Some(esplora) => match config.rpc.clone() {
                Some(rpc) => {
                    // custom regtest case
                    let auth = Auth::UserPass(rpc.username, rpc.password);
                    let provider = Box::new(SimplexProvider::new(
                        esplora.url.clone(),
                        rpc.url.clone(),
                        auth.clone(),
                        SimplicityNetwork::default_regtest(),
                    ));

                    provider_info = ProviderInfo {
                        esplora_url: esplora.url,
                        elements_url: Some(rpc.url),
                        auth: Some(auth),
                    };
                    signer = Signer::new(config.mnemonic.as_str(), provider);
                    client = None;
                }
                None => {
                    // external esplora network
                    let network = SimplicityNetwork::from_str(esplora.network.as_str())?;
                    let provider = Box::new(EsploraProvider::new(esplora.url.clone(), network));

                    provider_info = ProviderInfo {
                        esplora_url: esplora.url,
                        elements_url: None,
                        auth: None,
                    };
                    signer = Signer::new(config.mnemonic.as_str(), provider);
                    client = None;
                }
            },
            None => {
                // simplex inner network
                let (regtest_client, regtest_signer) = Regtest::from_config(&config.to_regtest_config())?;

                provider_info = ProviderInfo {
                    esplora_url: regtest_client.esplora_url(),
                    elements_url: Some(regtest_client.rpc_url()),
                    auth: Some(regtest_client.auth()),
                };
                signer = regtest_signer;
                client = Some(regtest_client);
            }
        }

        Ok(RegularMode {
            signer,
            _provider_info: provider_info,
            _client: client,
        })
    }
}

impl TestContext<RegularMode> {
    /// Creates a signer for `mnemonic` on the same network as the default signer.
    ///
    /// Its wallet starts empty unless the mnemonic's addresses already hold funds. To fund it, send
    /// from the default signer, as shown for [`random_signer`](Self::random_signer).
    pub fn create_signer(&self, mnemonic: &str) -> Signer {
        let provider: Box<dyn ProviderTrait> = if self.mode._provider_info.elements_url.is_some() {
            // local regtest or external regtest
            Box::new(SimplexProvider::new(
                self.mode._provider_info.esplora_url.clone(),
                self.mode._provider_info.elements_url.clone().unwrap(),
                self.mode._provider_info.auth.clone().unwrap(),
                *self.get_network(),
            ))
        } else {
            // external esplora
            Box::new(EsploraProvider::new(
                self.mode._provider_info.esplora_url.clone(),
                *self.get_network(),
            ))
        };

        Signer::new(mnemonic, provider)
    }

    /// Creates a signer from a new random mnemonic, on the same network as the default signer.
    ///
    /// Use it for a second key holder, such as the other party in a multisig or a key a contract
    /// must reject.
    ///
    /// A [`ProgramSignature`](smplx_sdk::transaction::ProgramSignature) in a transaction is made
    /// by the signer that finalizes or broadcasts it, with its default key unless the input sets
    /// [`PartialInput::with_derivation_path`](smplx_sdk::transaction::PartialInput::with_derivation_path).
    /// To spend from a contract with this key, broadcast with this signer. If the contract inputs
    /// don't cover the outputs and the fee, the signer adds UTXOs from its own wallet. That wallet
    /// starts empty, so fund it first:
    ///
    /// ```ignore
    /// let other = context.random_signer();
    /// context
    ///     .get_default_signer()
    ///     .send(other.get_address().script_pubkey(), 100_000)?
    ///     .wait()?;
    /// ```
    ///
    /// A signer that only supplies a public key for a contract's parameters, through
    /// `other.get_schnorr_public_key()`, doesn't need any funds.
    pub fn random_signer(&self) -> Signer {
        self.create_signer(random_mnemonic().as_str())
    }

    /// Returns the signer for `[test] mnemonic`. On a regtest node that Simplex starts, its wallet
    /// holds `[test] bitcoins` when the test begins.
    pub fn get_default_signer(&self) -> &Signer {
        &self.mode.signer
    }

    /// Returns the default signer's provider, for queries such as fetching UTXOs or the tip
    /// height.
    ///
    /// # Panics
    /// Panics when the signer was built without a provider.
    pub fn get_default_provider(&self) -> &dyn ProviderTrait {
        self.mode
            .signer
            .get_provider()
            .expect("a test context always has a provider")
    }

    /// Returns the network the test runs on.
    ///
    /// # Panics
    /// Panics when the signer was built without a provider.
    pub fn get_network(&self) -> &SimplicityNetwork {
        self.get_default_provider().get_network()
    }

    /// Returns utilities for controlling the test's regtest node, such as
    /// [`NetworkUtils::mine_until_height`].
    ///
    /// # Panics
    ///
    /// Panics with `Network utils only available in Regtest network` unless Simplex started a
    /// regtest node for this test, that is, unless `[test.esplora]` is unset.
    pub fn get_network_utils(&self) -> NetworkUtils {
        assert!(
            self.mode._client.is_some(),
            "Network utils only available in Regtest network"
        );

        let regtest_rpc = ElementsRpc::new(
            self.mode._provider_info.elements_url.clone().unwrap(),
            self.mode._provider_info.auth.clone().unwrap(),
        )
        .expect("Failed to create rpc client for network utils");

        let network = self.get_network();
        let esplora = EsploraProvider::new(self.mode._provider_info.esplora_url.clone(), *network);

        NetworkUtils::new(regtest_rpc, esplora)
    }
}

impl FuzzMode {
    fn setup(config: &TestConfig, test_name: &'static str, source_file: &'static str) -> Result<FuzzMode, TestError> {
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

        let mut network = SimplicityNetwork::default_regtest();

        if let Some(fuzz_config) = config.fuzz.as_ref() {
            if let Some(cases) = fuzz_config.cases {
                proptest_config.cases = cases;
            }

            if let Some(seed) = fuzz_config.seed {
                proptest_config.rng_seed = RngSeed::Fixed(seed);
            }

            if let Some(net) = fuzz_config.network.as_ref() {
                network = SimplicityNetwork::from_str(net.as_str())?;
            }
        }

        let signer = Signer::from_mnemonic(config.mnemonic.as_str(), network);

        Ok(FuzzMode {
            proptest_config,
            signer,
        })
    }
}

impl TestContext<FuzzMode> {
    /// Creates a signer for `mnemonic` with the fuzz test's network parameters. It has no
    /// provider, so it can sign but can't fetch UTXOs or broadcast.
    pub fn create_signer(&self, mnemonic: &str) -> Signer {
        Signer::from_mnemonic(mnemonic, *self.get_network())
    }

    /// Creates a random signer from a random mnemonic.
    pub fn random_signer(&self) -> Signer {
        self.create_signer(random_mnemonic().as_str())
    }

    /// Returns the default signer, created from the config.
    pub fn get_default_signer(&self) -> &Signer {
        &self.mode.signer
    }

    /// Returns the current network configuration.
    pub fn get_network(&self) -> &SimplicityNetwork {
        self.mode.signer.get_network()
    }

    /// Returns the current proptest configuration.
    pub fn get_fuzz_config(&self) -> &ProptestConfig {
        &self.mode.proptest_config
    }

    /// Builds a fuzz engine for `scenario` with this context's proptest configuration and a fresh
    /// copy of the default signer, so it can be called repeatedly.
    pub fn engine(&self, scenario: Scenario) -> SimplexFuzzEngine {
        SimplexFuzzEngine::new(
            self.mode.proptest_config.clone(),
            self.create_signer(self.config.mnemonic.as_str()),
            scenario,
        )
    }
}

impl TestContext<UnitMode> {
    /// Creates a signer for `mnemonic` with regtest network parameters. It has no provider, so it
    /// can sign but can't fetch UTXOs or broadcast.
    pub fn create_signer(&self, mnemonic: &str) -> Signer {
        Signer::from_mnemonic(mnemonic, *self.get_network())
    }

    /// Creates a random signer from a random mnemonic.
    pub fn random_signer(&self) -> Signer {
        self.create_signer(random_mnemonic().as_str())
    }

    /// Returns the default signer, created from the config.
    pub fn get_default_signer(&self) -> &Signer {
        &self.mode.signer
    }

    /// Returns the network programs run on, always regtest.
    pub fn get_network(&self) -> &SimplicityNetwork {
        self.mode.signer.get_network()
    }

    /// Runs `program` with `witness`, spending one fake UTXO locked to the program in a
    /// transaction with no other inputs or outputs.
    ///
    /// # Errors
    /// Returns [`TestError::Setup`] when the failure comes from the test setup rather than the
    /// program, e.g. when the witness does not fit the program.
    pub fn run(&self, program: impl AsRef<Program>, witness: impl Into<WitnessValues>) -> Result<Outcome, TestError> {
        let program = program.as_ref();
        let utxo = UTXO::explicit(
            OutPoint::default(),
            program.get_script_pubkey(self.get_network()),
            0,
            self.get_network().policy_asset(),
        );

        let mut transaction = FinalTransaction::new();
        transaction.add_program_input(
            PartialInput::new(utxo),
            ProgramInput::new(Box::new(program.clone()), witness),
            None,
        );

        self.run_in(&transaction, 0)
    }

    /// Signs `transaction` with the default signer and runs the program of input `index`.
    ///
    /// # Errors
    /// Returns [`TestError::Setup`] when the failure comes from the test setup rather than the
    /// program, e.g. when signing fails.
    ///
    /// # Panics
    /// Panics when input `index` does not exist or runs no program.
    pub fn run_in(&self, transaction: &FinalTransaction, index: usize) -> Result<Outcome, TestError> {
        self.run_in_signed_by(transaction, index, self.get_default_signer())
    }

    /// Signs `transaction` with `signer` and runs the program of input `index`.
    ///
    /// # Errors
    /// Returns [`TestError::Setup`] when the failure comes from the test setup rather than the
    /// program, e.g. when signing fails.
    ///
    /// # Panics
    /// Panics when input `index` does not exist or runs no program.
    pub fn run_in_signed_by(
        &self,
        transaction: &FinalTransaction,
        index: usize,
        signer: &Signer,
    ) -> Result<Outcome, TestError> {
        let outcome = SignedTransaction::new(signer, transaction).and_then(|signed| signed.run(index));

        ProgramLogger::flush_logs();

        outcome.map_err(|error| TestError::Setup(error.to_string()))
    }

    /// Runs `program` with `witness` as [`run`](Self::run) does, and asserts that the program
    /// accepts it.
    ///
    /// # Panics
    /// Panics if the test setup is broken or `program` doesn't accept `witness`.
    #[track_caller]
    pub fn accepts(&self, program: impl AsRef<Program>, witness: impl Into<WitnessValues>) {
        let outcome = self.expect_run(program, witness);

        assert!(outcome.is_accepted(), "expected accepted, got {outcome}");
    }

    /// Runs `program` with `witness` as [`run`](Self::run) does, and asserts that the program
    /// rejects it for any [`Rejection`].
    ///
    /// # Panics
    /// Panics if the test setup is broken or `program` doesn't reject `witness`.
    #[track_caller]
    pub fn rejects(&self, program: impl AsRef<Program>, witness: impl Into<WitnessValues>) {
        let outcome = self.expect_run(program, witness);

        assert!(!outcome.is_accepted(), "expected rejected, got {outcome}");
    }

    /// Runs `program` with `witness` as [`run`](Self::run) does, and asserts that the program
    /// rejects it for `rejection`.
    ///
    /// # Panics
    /// Panics if the test setup is broken or `program` doesn't reject `witness` for `rejection`.
    #[track_caller]
    pub fn rejects_with(&self, program: impl AsRef<Program>, witness: impl Into<WitnessValues>, rejection: Rejection) {
        let outcome = self.expect_run(program, witness);

        assert_eq!(
            outcome,
            Outcome::Rejected(rejection),
            "expected rejected ({rejection}), got {outcome}"
        );
    }

    #[track_caller]
    fn expect_run(&self, program: impl AsRef<Program>, witness: impl Into<WitnessValues>) -> Outcome {
        self.run(program, witness).unwrap_or_else(|error| panic!("{error}"))
    }
}

impl<T: ContextMode> TestContext<T> {
    /// Returns the test configuration, the `[test]` section of `Simplex.toml`.
    pub fn get_config(&self) -> &TestConfig {
        &self.config
    }
}

impl Drop for RegularMode {
    fn drop(&mut self) {
        ProgramLogger::flush_logs();

        if let Some(client) = &mut self._client {
            let _ = client.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smplx_sdk::provider::NetworkConvertError;
    use std::fs;

    #[test]
    fn invalid_network_returns_error() {
        let config = r#"
            mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
            bitcoins = 10000

            [esplora]
            url = "http://localhost:3000"
            network = "InvalidNetwork"
        "#;

        let path = std::env::temp_dir().join("smplx_test_invalid_network.toml");
        fs::write(&path, config).unwrap();

        let result = TestContext::new(path.clone()).and_then(TestContext::regular);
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

        let result = TestContext::from_config(config)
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
}
