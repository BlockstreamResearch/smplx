use std::str::FromStr;

use proptest::test_runner::{Config as ProptestConfig, FileFailurePersistence, RngSeed};

use electrsd::bitcoind::bitcoincore_rpc::Auth;

use simplicityhl::WitnessValues;
use simplicityhl::elements::OutPoint;

use smplx_regtest::Regtest;
use smplx_regtest::client::RegtestClient;
use smplx_sdk::elements::{
    Elements, ElementsNetwork, ElementsRpc, EsploraProvider, FinalTransaction, PartialInput, Program, ProgramInput,
    SimplexProvider, UTXO,
};
use smplx_sdk::program::logger::ProgramLogger;
use smplx_sdk::provider::{ProviderInfo, ProviderTrait};
use smplx_sdk::utils::random_mnemonic;
use smplx_sdk::wallet::Wallet;

use crate::config::TestConfig;
use crate::error::TestError;
use crate::execution::{Outcome, Rejection, SignedTransaction};
use crate::fuzz::{Scenario, SimplexFuzzEngine};
use crate::network_utils::NetworkUtils;

use super::core::{FuzzMode, InitMode, RegularMode, TestContext, UnitMode};

impl TestContext<InitMode<Elements>> {
    pub fn regular(self) -> Result<TestContext<RegularMode<Elements>>, TestError> {
        let mode = RegularMode::setup(self.get_config())?;

        Ok(TestContext {
            config: self.config,
            mode,
        })
    }

    pub fn fuzz(
        self,
        test_name: &'static str,
        source_file: &'static str,
    ) -> Result<TestContext<FuzzMode<Elements>>, TestError> {
        let mode = FuzzMode::setup(self.get_config(), test_name, source_file)?;

        Ok(TestContext {
            config: self.config,
            mode,
        })
    }

    /// Switches to [`UnitMode`]; no node is started.
    #[must_use]
    pub fn unit(self) -> TestContext<UnitMode<Elements>> {
        let wallet = Wallet::from_mnemonic(self.config.mnemonic.as_str(), ElementsNetwork::default_regtest());

        TestContext {
            config: self.config,
            mode: UnitMode { wallet },
        }
    }
}

impl TestContext<RegularMode<Elements>> {
    pub fn create_wallet(&self, mnemonic: &str) -> Wallet<Elements> {
        let provider: Box<dyn ProviderTrait<Elements>> = if self.mode._provider_info.rpc_url.is_some() {
            // local regtest or external regtest
            Box::new(SimplexProvider::new(
                self.mode._provider_info.esplora_url.clone(),
                self.mode._provider_info.rpc_url.clone().unwrap(),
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

        Wallet::new(mnemonic, provider)
    }

    pub fn random_wallet(&self) -> Wallet<Elements> {
        self.create_wallet(random_mnemonic().as_str())
    }

    /// # Panics
    /// Panics when the context has no node RPC, as with an external Esplora.
    pub fn get_network_utils(&self) -> NetworkUtils {
        assert!(
            self.mode._provider_info.rpc_url.is_some(),
            "Network utils need a regtest node with RPC access"
        );

        let regtest_rpc = ElementsRpc::new(
            self.mode._provider_info.rpc_url.clone().unwrap(),
            self.mode._provider_info.auth.clone().unwrap(),
        )
        .expect("Failed to create rpc client for network utils");

        let network = self.get_network();
        let esplora = EsploraProvider::new(self.mode._provider_info.esplora_url.clone(), *network);

        NetworkUtils::new(regtest_rpc, esplora)
    }
}

impl TestContext<FuzzMode<Elements>> {
    pub fn create_wallet(&self, mnemonic: &str) -> Wallet<Elements> {
        Wallet::from_mnemonic(mnemonic, *self.get_network())
    }

    /// Creates a random wallet from a random mnemonic.
    pub fn random_wallet(&self) -> Wallet<Elements> {
        self.create_wallet(random_mnemonic().as_str())
    }

    /// Builds a fuzz engine for `scenario` with this context's proptest configuration and a fresh
    /// copy of the default wallet, so it can be called repeatedly.
    pub fn engine(&self, scenario: Scenario) -> SimplexFuzzEngine {
        SimplexFuzzEngine::new(
            self.mode.proptest_config.clone(),
            self.create_wallet(self.config.mnemonic.as_str()),
            scenario,
        )
    }
}

impl TestContext<UnitMode<Elements>> {
    pub fn create_wallet(&self, mnemonic: &str) -> Wallet<Elements> {
        Wallet::from_mnemonic(mnemonic, *self.get_network())
    }

    /// Creates a random wallet from a random mnemonic.
    pub fn random_wallet(&self) -> Wallet<Elements> {
        self.create_wallet(random_mnemonic().as_str())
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

    /// Signs `transaction` with the default wallet and runs the program of input `index`.
    ///
    /// # Errors
    /// Returns [`TestError::Setup`] when the failure comes from the test setup rather than the
    /// program, e.g. when signing fails.
    ///
    /// # Panics
    /// Panics when input `index` does not exist or runs no program.
    pub fn run_in(&self, transaction: &FinalTransaction, index: usize) -> Result<Outcome, TestError> {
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
        transaction: &FinalTransaction,
        index: usize,
        wallet: &Wallet<Elements>,
    ) -> Result<Outcome, TestError> {
        let outcome = SignedTransaction::new(wallet, transaction).and_then(|signed| signed.run(index));

        ProgramLogger::flush_logs();

        outcome.map_err(|error| TestError::Setup(error.to_string()))
    }

    /// # Panics
    /// Panics unless `program` accepts `witness`.
    #[track_caller]
    pub fn accepts(&self, program: impl AsRef<Program>, witness: impl Into<WitnessValues>) {
        let outcome = self.expect_run(program, witness);

        assert!(outcome.is_accepted(), "expected accepted, got {outcome}");
    }

    /// # Panics
    /// Panics unless `program` rejects `witness`, for any reason.
    #[track_caller]
    pub fn rejects(&self, program: impl AsRef<Program>, witness: impl Into<WitnessValues>) {
        let outcome = self.expect_run(program, witness);

        assert!(!outcome.is_accepted(), "expected rejected, got {outcome}");
    }

    /// # Panics
    /// Panics unless `program` rejects `witness` for `rejection`.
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

impl RegularMode<Elements> {
    fn setup(config: &TestConfig) -> Result<Self, TestError> {
        let client: Option<RegtestClient>;
        let provider_info: ProviderInfo;
        let wallet: Wallet<Elements>;

        match config.esplora.clone() {
            Some(esplora) => match config.rpc.clone() {
                Some(rpc) => {
                    // custom regtest case
                    let auth = Auth::UserPass(rpc.username, rpc.password);
                    let provider = Box::new(SimplexProvider::new(
                        esplora.url.clone(),
                        rpc.url.clone(),
                        auth.clone(),
                        ElementsNetwork::default_regtest(),
                    ));

                    provider_info = ProviderInfo {
                        esplora_url: esplora.url,
                        rpc_url: Some(rpc.url),
                        auth: Some(auth),
                    };
                    wallet = Wallet::new(config.mnemonic.as_str(), provider);
                    client = None;
                }
                None => {
                    // external esplora network
                    let network = ElementsNetwork::from_str(esplora.network.as_str())?;
                    let provider = Box::new(EsploraProvider::new(esplora.url.clone(), network));

                    provider_info = ProviderInfo {
                        esplora_url: esplora.url,
                        rpc_url: None,
                        auth: None,
                    };
                    wallet = Wallet::new(config.mnemonic.as_str(), provider);
                    client = None;
                }
            },
            None => {
                // simplex inner network
                let (regtest_client, regtest_wallet) = Regtest::from_config(&config.to_regtest_config())?;

                provider_info = ProviderInfo {
                    esplora_url: regtest_client.esplora_url(),
                    rpc_url: Some(regtest_client.rpc_url()),
                    auth: Some(regtest_client.auth()),
                };
                wallet = regtest_wallet;
                client = Some(regtest_client);
            }
        }

        Ok(Self {
            wallet,
            _provider_info: provider_info,
            _client: client,
        })
    }
}

impl FuzzMode<Elements> {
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

        let mut network = ElementsNetwork::default_regtest();

        if let Some(fuzz_config) = config.fuzz.as_ref() {
            if let Some(cases) = fuzz_config.cases {
                proptest_config.cases = cases;
            }

            if let Some(seed) = fuzz_config.seed {
                proptest_config.rng_seed = RngSeed::Fixed(seed);
            }

            if let Some(net) = fuzz_config.network.as_ref() {
                network = ElementsNetwork::from_str(net.as_str())?;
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
