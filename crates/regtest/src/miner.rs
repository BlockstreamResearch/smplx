use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use smplx_sdk::provider::{ElementsRpc, RpcError};

use crate::client::RegtestClient;
use crate::error::RegtestError;

/// How often the miner checks whether a block is due.
const TICK: Duration = Duration::from_secs(1);

/// Mines blocks on a running regtest in the background: as soon as transactions arrive in the
/// mempool with `auto_mine`, and when `block_time` seconds pass since the miner's last block.
///
/// Stops when dropped.
pub struct Miner {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Miner {
    /// Starts mining on the node of `client`.
    ///
    /// # Errors
    /// Returns `RegtestError::Rpc` if connecting to the node fails.
    pub fn start(
        client: &RegtestClient,
        auto_mine: bool,
        block_time: Option<NonZeroU64>,
    ) -> Result<Self, RegtestError> {
        let rpc = ElementsRpc::new(client.rpc_url(), client.auth())?;
        let schedule = MiningSchedule::new(auto_mine, block_time, Instant::now());
        let stop = Arc::new(AtomicBool::new(false));

        let handle = thread::spawn({
            let stop = Arc::clone(&stop);

            move || Self::run(&rpc, schedule, &stop)
        });

        Ok(Self {
            stop,
            handle: Some(handle),
        })
    }

    fn run(rpc: &ElementsRpc, mut schedule: MiningSchedule, stop: &AtomicBool) {
        loop {
            thread::park_timeout(TICK);

            if stop.load(Ordering::SeqCst) {
                return;
            }

            // The node may be busy for a moment, so the next tick tries again
            if let Err(error) = Self::tick(rpc, &mut schedule) {
                eprintln!("Mining failed: {error}");
            }
        }
    }

    fn tick(rpc: &ElementsRpc, schedule: &mut MiningSchedule) -> Result<(), RpcError> {
        let now = Instant::now();
        let waiting = rpc.mempool_size()?;

        if !schedule.is_due(now, waiting) {
            return Ok(());
        }

        rpc.generate_blocks(1)?;
        schedule.mined(now);

        println!("Mined block {} ({waiting} transaction(s))", rpc.height()?);

        Ok(())
    }
}

impl Drop for Miner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);

        if let Some(handle) = self.handle.take() {
            handle.thread().unpark();
            let _ = handle.join();
        }
    }
}

/// When the miner mines its next block.
struct MiningSchedule {
    auto_mine: bool,
    block_time: Option<Duration>,
    last_block: Instant,
}

impl MiningSchedule {
    fn new(auto_mine: bool, block_time: Option<NonZeroU64>, start: Instant) -> Self {
        Self {
            auto_mine,
            block_time: block_time.map(|seconds| Duration::from_secs(seconds.get())),
            last_block: start,
        }
    }

    /// Whether a block is due at `now`, with `waiting` transactions in the mempool.
    fn is_due(&self, now: Instant, waiting: u64) -> bool {
        let waited = now.duration_since(self.last_block);

        (self.auto_mine && waiting > 0) || self.block_time.is_some_and(|block_time| waited >= block_time)
    }

    fn mined(&mut self, now: Instant) {
        self.last_block = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_mine_mines_only_waiting_transactions() {
        let start = Instant::now();
        let schedule = MiningSchedule::new(true, None, start);

        assert!(!schedule.is_due(start + Duration::from_secs(3600), 0));
        assert!(schedule.is_due(start, 1));
    }

    #[test]
    fn block_time_counts_from_the_last_block() {
        let start = Instant::now();
        let mut schedule = MiningSchedule::new(true, NonZeroU64::new(10), start);

        assert!(!schedule.is_due(start + Duration::from_secs(9), 0));
        assert!(schedule.is_due(start + Duration::from_secs(10), 0));

        // A block mined for waiting transactions restarts the clock
        schedule.mined(start + Duration::from_secs(5));

        assert!(!schedule.is_due(start + Duration::from_secs(10), 0));
        assert!(schedule.is_due(start + Duration::from_secs(15), 0));
    }
}
