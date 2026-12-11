use smplx_sdk::provider::{ElementsRpc, EsploraProvider, ProviderError, ProviderTrait};

use crate::error::NetworkUtilsError;

/// Controls a test's regtest node by mining blocks.
///
/// Get one from [`TestContext::get_network_utils`](crate::TestContext::get_network_utils), which
/// works only when the test runs on the regtest node that Simplex starts for it.
pub struct NetworkUtils {
    rpc: ElementsRpc,
    esplora: EsploraProvider,
}

impl NetworkUtils {
    /// Creates network utilities that mine through `rpc` and wait for `esplora` to index the new
    /// blocks. Tests normally get them from
    /// [`TestContext::get_network_utils`](crate::TestContext::get_network_utils) instead.
    pub fn new(rpc: ElementsRpc, esplora: EsploraProvider) -> Self {
        Self { rpc, esplora }
    }

    /// Mines blocks until the chain tip is at `target_height`, then waits until Esplora reports
    /// that height. Returns immediately, without mining, if the tip is already at or above
    /// `target_height`.
    ///
    /// It mines all the missing blocks in one RPC call, then polls Esplora every 100 ms, up to 50
    /// times. A test's regtest node starts at height 102, after the blocks that fund the default
    /// signer, and Simplex mines one more block after each broadcast through a test signer.
    ///
    /// # Testing an absolute lock height
    ///
    /// A contract that calls `jet::check_lock_height(h)` accepts only a spending transaction whose
    /// lock time is at least `h`. Set it with
    /// [`FinalTransaction::set_locktime`](smplx_sdk::transaction::FinalTransaction::set_locktime).
    /// The node then accepts that transaction once the chain tip is at height `h` or above, so it
    /// can confirm in block `h + 1`. Before that, broadcasting fails with an error containing
    /// `non-final`, whatever the contract allows.
    ///
    /// ```ignore
    /// use simplex::simplicityhl::elements::LockTime;
    ///
    /// // `tx` spends from a contract with `jet::check_lock_height(200)`.
    /// tx.set_locktime(LockTime::from_height(200)?);
    /// context.get_network_utils().mine_until_height(200)?;
    /// context.get_default_signer().broadcast(&tx)?.wait()?;
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`NetworkUtilsError::Provider`] if the node's RPC interface or Esplora returns an
    /// error, and [`NetworkUtilsError::UnsuccessfulSync`] if Esplora hasn't reached
    /// `target_height` after the last poll.
    pub fn mine_until_height(&self, target_height: u64) -> Result<(), NetworkUtilsError> {
        let current_height = self.rpc.height().map_err(ProviderError::from)?;

        if current_height < target_height {
            let blocks_to_mine = target_height - current_height;

            self.rpc.generate_blocks(blocks_to_mine).map_err(ProviderError::from)?;

            let mut h = 0;
            for _ in 0..50 {
                h = self.esplora.fetch_tip_height()? as u64;

                if h >= target_height {
                    return Ok(());
                }

                std::thread::sleep(std::time::Duration::from_millis(100));
            }

            return Err(NetworkUtilsError::UnsuccessfulSync(format!(
                "Esplora reached height {h} instead of {target_height}",
            )));
        }

        Ok(())
    }
}
