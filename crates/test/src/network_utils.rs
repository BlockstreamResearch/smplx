use smplx_sdk::provider::{EsploraProvider, NodeRpc, ProviderError, ProviderTrait};
use smplx_sdk::target::Target;

use crate::error::NetworkUtilsError;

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

    /// Mines blocks until the tip reaches `target_height`, then waits up to 5 seconds for Esplora to
    /// index them. Does nothing when the tip is already there.
    ///
    /// # Errors
    /// Returns a [`NetworkUtilsError`] when a request fails or Esplora falls behind.
    pub fn mine_until_height(&self, target_height: u64) -> Result<(), NetworkUtilsError> {
        let current_height = self.rpc.height().map_err(ProviderError::from)?;

        if current_height < target_height {
            let blocks_to_mine = target_height - current_height;

            self.rpc.generate_blocks(blocks_to_mine).map_err(ProviderError::from)?;

            let mut esplora_height = 0;
            for _ in 0..50 {
                esplora_height = self.esplora.fetch_tip_height()? as u64;

                if esplora_height >= target_height {
                    return Ok(());
                }

                std::thread::sleep(std::time::Duration::from_millis(100));
            }

            return Err(NetworkUtilsError::UnsuccessfulSync(format!(
                "Esplora reached height {esplora_height} instead of {target_height}",
            )));
        }

        Ok(())
    }
}
