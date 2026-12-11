use std::marker::PhantomData;
use std::path::PathBuf;

use proptest::test_runner::Config as ProptestConfig;

use smplx_regtest::client::RegtestClient;
use smplx_sdk::global::GlobalConfig;
use smplx_sdk::program::logger::ProgramLogger;
use smplx_sdk::provider::{ProviderInfo, ProviderTrait};
use smplx_sdk::target::Target;
use smplx_sdk::wallet::Wallet;

use crate::config::TestConfig;
use crate::error::TestError;

pub use sealed::ContextMode;

#[allow(unreachable_pub)]
mod sealed {
    use smplx_sdk::target::Target;

    pub trait ContextMode {
        /// The target the mode's wallet works on.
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

    pub fn from_config(config: TestConfig) -> Result<Self, TestError> {
        // error is ignored because we assume that all tests use the same verbosity
        let _ = GlobalConfig::set_global_config(config.verbosity);

        Ok(Self {
            config,
            mode: InitMode { target: PhantomData },
        })
    }
}

impl<T: Target> TestContext<RegularMode<T>> {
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
}

impl<T: Target> TestContext<FuzzMode<T>> {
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
    /// Returns the default wallet, created from the config.
    pub fn get_default_wallet(&self) -> &Wallet<T> {
        &self.mode.wallet
    }

    /// Returns the network programs run on, always regtest.
    pub fn get_network(&self) -> &T::Network {
        self.mode.wallet.get_network()
    }
}

impl<M: ContextMode> TestContext<M> {
    pub fn get_config(&self) -> &TestConfig {
        &self.config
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
