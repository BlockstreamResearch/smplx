use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use smplx_sdk::provider::{NodeRpc, RpcError};
use smplx_sdk::target::Target;

use crate::client::RegtestClient;
use crate::error::RegtestError;

/// How often the miner checks whether a block is due.
const TICK: Duration = Duration::from_secs(1);

/// Mines blocks on a running regtest in the background: as soon as transactions arrive in the
/// mempool with `auto_mine`, and when `block_time` seconds pass without a block on the chain.
///
/// Stops when dropped.
pub struct Miner {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Miner {
    /// Starts mining on the node of `client`, a node of target `T`.
    ///
    /// # Errors
    /// Returns `RegtestError::Rpc` if connecting to the node fails.
    pub fn start<T: Target>(
        client: &RegtestClient,
        auto_mine: bool,
        block_time: Option<NonZeroU64>,
    ) -> Result<Self, RegtestError> {
        let rpc = NodeRpc::<T>::new(client.rpc_url(), client.auth())?;
        let schedule = MiningSchedule::new(auto_mine, block_time, rpc.height()?, Instant::now());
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

    fn run<T: Target>(rpc: &NodeRpc<T>, mut schedule: MiningSchedule, stop: &AtomicBool) {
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

    fn tick<T: Target>(rpc: &NodeRpc<T>, schedule: &mut MiningSchedule) -> Result<(), RpcError> {
        let now = Instant::now();
        schedule.observe(rpc.height()?, now);

        let waiting = rpc.mempool_size()?;

        if !schedule.is_due(now, waiting) {
            return Ok(());
        }

        rpc.generate_blocks(1)?;

        let height = rpc.height()?;
        schedule.observe(height, now);

        println!("Mined block {height} ({waiting} transaction(s))");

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
    height: u64,
    last_block: Instant,
}

impl MiningSchedule {
    fn new(auto_mine: bool, block_time: Option<NonZeroU64>, height: u64, start: Instant) -> Self {
        Self {
            auto_mine,
            block_time: block_time.map(|seconds| Duration::from_secs(seconds.get())),
            height,
            last_block: start,
        }
    }

    /// Restarts the clock when the chain reached a new `height` by `now`. In case blocks are mined externally.
    fn observe(&mut self, height: u64, now: Instant) {
        if height != self.height {
            self.height = height;
            self.last_block = now;
        }
    }

    /// Whether a block is due at `now`, with `waiting` transactions in the mempool.
    fn is_due(&self, now: Instant, waiting: u64) -> bool {
        let waited = now.duration_since(self.last_block);

        (self.auto_mine && waiting > 0) || self.block_time.is_some_and(|block_time| waited >= block_time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_mine_mines_only_waiting_transactions() {
        let start = Instant::now();
        let schedule = MiningSchedule::new(true, None, 100, start);

        assert!(!schedule.is_due(start + Duration::from_secs(3600), 0));
        assert!(schedule.is_due(start, 1));
    }

    #[test]
    fn block_time_counts_from_the_last_block_on_the_chain() {
        let start = Instant::now();
        let mut schedule = MiningSchedule::new(false, NonZeroU64::new(10), 100, start);

        schedule.observe(100, start + Duration::from_secs(5));

        assert!(!schedule.is_due(start + Duration::from_secs(9), 0));
        assert!(schedule.is_due(start + Duration::from_secs(10), 0));

        // A block mined elsewhere restarts the clock
        schedule.observe(101, start + Duration::from_secs(5));

        assert!(!schedule.is_due(start + Duration::from_secs(10), 0));
        assert!(schedule.is_due(start + Duration::from_secs(15), 0));
    }
}
