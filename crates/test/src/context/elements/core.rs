use std::str::FromStr;

use proptest::test_runner::{Config as ProptestConfig, FileFailurePersistence, RngSeed};

use smplx_sdk::elements::{Elements, ElementsNetwork};
use smplx_sdk::wallet::Wallet;

use crate::config::TestConfig;
use crate::context::core::{FuzzMode, InitMode, TestContext};
use crate::error::TestError;
use crate::fuzz::{Scenario, SimplexFuzzEngine};

impl TestContext<InitMode<Elements>> {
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
}

impl TestContext<FuzzMode<Elements>> {
    /// Builds a fuzz engine for `scenario` with this context's proptest configuration and a fresh
    /// copy of the default wallet, so it can be called repeatedly.
    pub fn engine(&self, scenario: Scenario<Elements>) -> SimplexFuzzEngine<Elements> {
        SimplexFuzzEngine::new(
            self.mode.proptest_config.clone(),
            self.create_wallet(self.config.mnemonic.as_str()),
            scenario,
        )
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
    use smplx_sdk::target::TargetKind;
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
}
