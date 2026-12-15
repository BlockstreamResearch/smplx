use std::time::{Duration, Instant};

use smplx_sdk::provider::{EsploraProvider, NodeRpc, ProviderError, ProviderTrait};
use smplx_sdk::target::Target;

use crate::error::NetworkUtilsError;

const SYNC_TIMEOUT: Duration = Duration::from_secs(10);
const SYNC_POLL: Duration = Duration::from_millis(100);

/// Mines blocks on a regtest node with RPC access. Tests get one from
/// [`TestContext::get_network_utils`](crate::TestContext::get_network_utils).
pub struct NetworkUtils<T: Target> {
    rpc: NodeRpc<T>,
    esplora: EsploraProvider<T>,
}

impl<T: Target> NetworkUtils<T> {
    /// Takes the node RPC and the Esplora that indexes the node.
    pub fn new(rpc: NodeRpc<T>, esplora: EsploraProvider<T>) -> Self {
        Self { rpc, esplora }
    }

    /// Mines blocks until the tip reaches `target_height`, then waits up to 10 seconds for Esplora to
    /// index them. Mines nothing when the tip is already there, but still waits for Esplora.
    ///
    /// # Errors
    /// Returns a [`NetworkUtilsError`] when a request fails or Esplora falls behind.
    pub fn mine_until_height(&self, target_height: u64) -> Result<(), NetworkUtilsError> {
        let current_height = self.rpc.height().map_err(ProviderError::from)?;

        if current_height < target_height {
            self.rpc
                .generate_blocks(target_height - current_height)
                .map_err(ProviderError::from)?;
        }

        let deadline = Instant::now() + SYNC_TIMEOUT;

        loop {
            let esplora_height = u64::from(self.esplora.fetch_tip_height()?);

            if esplora_height >= target_height {
                return Ok(());
            }

            if Instant::now() >= deadline {
                return Err(NetworkUtilsError::UnsuccessfulSync(format!(
                    "Esplora reached height {esplora_height} instead of {target_height}",
                )));
            }

            std::thread::sleep(SYNC_POLL);
        }
    }
}
