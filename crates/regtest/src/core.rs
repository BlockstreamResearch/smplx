use std::time::Duration;

use smplx_sdk::provider::{NodeRpc, SimplexProvider};
use smplx_sdk::wallet::Wallet;

use crate::RegtestConfig;
use crate::client::RegtestClient;
use crate::error::RegtestError;
use crate::target::RegtestTarget;

/// Starts a local regtest node pair and funds a wallet.
pub struct Regtest;

impl Regtest {
    /// Starts the node pair of target `T` and returns its client and a funded wallet.
    ///
    /// The wallet comes from the config's mnemonic and receives `bitcoins` from the node's wallet.
    /// With `waterfalls` in the config, Waterfalls also starts and has indexed the funding on return.
    ///
    /// # Errors
    /// Returns a `RegtestError` if node initialization, block generation, or RPC calls fail.
    ///
    /// # Panics
    /// Panics if the indexer fails to index the funding within 10 seconds.
    pub fn from_config<T: RegtestTarget>(config: &RegtestConfig) -> Result<(RegtestClient, Wallet<T>), RegtestError> {
        // Fail before the nodes start, rather than after
        if config.waterfalls && T::WATERFALLS_NETWORK.is_none() {
            return Err(RegtestError::WaterfallsUnsupported(T::KIND));
        }

        let mut client = RegtestClient::new::<T>(config);

        if config.waterfalls {
            client.start_waterfalls::<T>()?;
        }

        let provider = Box::new(SimplexProvider::<T>::new(
            client.esplora_url(),
            client.rpc_url(),
            client.auth(),
            T::regtest_network(),
        ));

        let wallet = Wallet::new(config.mnemonic.as_str(), provider);
        let rpc = NodeRpc::<T>::new(client.rpc_url(), client.auth())?;

        T::fund(&rpc, &wallet.get_address(), config.bitcoins)?;
        Self::wait_for_indexer(&wallet)?;

        if let Some(waterfalls) = &mut client.waterfalls {
            waterfalls.wait_for_tip::<T>(&rpc.best_block_hash()?)?;
        }

        Ok((client, wallet))
    }

    fn wait_for_indexer<T: RegtestTarget>(wallet: &Wallet<T>) -> Result<(), RegtestError> {
        let mut attempts = 0;

        while wallet.get_utxos()?.is_empty() {
            attempts += 1;

            assert!(attempts <= 100, "Electrs failed to index the funding after 10 seconds");

            std::thread::sleep(Duration::from_millis(100));
        }

        Ok(())
    }
}
