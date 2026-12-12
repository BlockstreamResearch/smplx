use smplx_sdk::provider::{EsploraProvider, NodeRpc, ProviderError, ProviderTrait};
use smplx_sdk::target::Target;

use crate::error::NetworkUtilsError;

pub struct NetworkUtils<T: Target> {
    rpc: NodeRpc<T>,
    esplora: EsploraProvider<T>,
}

impl<T: Target> NetworkUtils<T> {
    pub fn new(rpc: NodeRpc<T>, esplora: EsploraProvider<T>) -> Self {
        Self { rpc, esplora }
    }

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
