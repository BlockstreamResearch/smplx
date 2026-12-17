use std::fs::{self, File};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use smplx_sdk::provider::{EsploraProvider, ProviderTrait};

use crate::error::RegtestError;
use crate::target::RegtestTarget;

/// The Waterfalls binary, looked up on `PATH`, where `simplexup` installs it
pub const WATERFALLS_BIN: &str = "waterfalls";

/// How many times to poll Waterfalls before giving up on its sync.
const SYNC_ATTEMPTS: u32 = 100;
/// The pause between two polls, so Waterfalls has 10 seconds to sync.
const SYNC_INTERVAL: Duration = Duration::from_millis(100);
/// The time one poll may take, so a hung server doesn't stall the wait.
const POLL_TIMEOUT: Duration = Duration::from_secs(1);
/// The file name of the Waterfalls log.
const LOG_FILE_NAME: &str = "waterfalls.log";
/// How many last lines of the Waterfalls log an error carries.
const LOG_TAIL_LINES: usize = 20;

/// What Waterfalls needs to index a regtest node.
pub(crate) struct WaterfallsArgs<'a> {
    /// The Waterfalls network name of the regtest chain, such as `elements-regtest`.
    pub(crate) network: &'a str,
    /// The node's RPC URL, which also serves the REST interface Waterfalls reads blocks from.
    pub(crate) node_url: &'a str,
    /// The node's cookie file, which holds the RPC user and password Waterfalls broadcasts with.
    pub(crate) cookie_file: &'a Path,
    /// The node's ZMQ address, so Waterfalls sees mempool transactions as they arrive.
    pub(crate) zmq_addr: Option<&'a str>,
    /// The directory the Waterfalls log is written to.
    pub(crate) log_dir: &'a Path,
}

pub struct Waterfalls {
    process: Child,
    url: String,
    log_path: PathBuf,
}

impl Waterfalls {
    /// Starts Waterfalls on a free local port, with CORS headers so web wallets can query it.
    ///
    /// # Errors
    /// Returns `RegtestError::WaterfallsStart` if the process can't be started, or `RegtestError::Io`
    /// if a free port can't be found or the log file can't be created.
    pub(crate) fn start(args: &WaterfallsArgs<'_>) -> Result<Self, RegtestError> {
        let listen = Self::listen_addr()?;
        let (log_path, log) = Self::create_log(args.log_dir)?;

        let mut command = Command::new(WATERFALLS_BIN);

        command
            .arg("--network")
            .arg(args.network)
            .arg("--node-url")
            .arg(args.node_url)
            .arg("--rpc-user-password-file")
            .arg(args.cookie_file)
            .arg("--listen")
            .arg(listen.to_string())
            .arg("--add-cors");

        if let Some(zmq_addr) = args.zmq_addr {
            command.arg("--zmq-endpoint").arg(format!("tcp://{zmq_addr}"));
        }

        let process = command
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()
            .map_err(RegtestError::WaterfallsStart)?;

        Ok(Self {
            process,
            url: format!("http://{listen}"),
            log_path,
        })
    }

    /// The URL of the Waterfalls REST API.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The file Waterfalls writes its log to.
    #[must_use]
    pub fn log_path(&self) -> &Path {
        &self.log_path
    }

    /// Waits until Waterfalls, indexing the node of target `T`, has indexed the block `tip_hash`.
    ///
    /// Waterfalls serves the Esplora tip endpoint, so an `EsploraProvider` polls it.
    ///
    /// # Errors
    /// Returns `RegtestError::WaterfallsExited` if Waterfalls stops, or
    /// `RegtestError::WaterfallsSync` if it doesn't reach `tip_hash` within 10 seconds.
    pub fn wait_for_tip<T: RegtestTarget>(&mut self, tip_hash: &str) -> Result<(), RegtestError> {
        let mut provider = EsploraProvider::<T>::new(self.url.clone(), T::regtest_network());
        provider.timeout = POLL_TIMEOUT;

        for _ in 0..SYNC_ATTEMPTS {
            if let Some(status) = self.process.try_wait()? {
                return Err(RegtestError::WaterfallsExited {
                    status: status.to_string(),
                    log: self.log_tail(),
                });
            }

            // Until Waterfalls listens and syncs, the call fails or returns an older tip
            let indexed_tip = provider.fetch_tip_block_hash();

            if indexed_tip.is_ok_and(|hash| hash.trim() == tip_hash) {
                return Ok(());
            }

            std::thread::sleep(SYNC_INTERVAL);
        }

        Err(RegtestError::WaterfallsSync {
            tip_hash: tip_hash.to_string(),
            log: self.log_tail(),
        })
    }

    /// Stops the Waterfalls process.
    ///
    /// # Errors
    /// Returns `RegtestError::Io` if the process can't be killed.
    pub fn kill(&mut self) -> Result<(), RegtestError> {
        // A process that already exited has nothing left to kill
        if self.process.try_wait()?.is_none() {
            self.process.kill()?;
            self.process.wait()?;
        }

        Ok(())
    }

    /// Creates the log file in `log_dir`, returning its path and the file Waterfalls writes to.
    fn create_log(log_dir: &Path) -> Result<(PathBuf, File), RegtestError> {
        let log_path = log_dir.join(LOG_FILE_NAME);
        let log = File::create(&log_path)?;

        Ok((log_path, log))
    }

    /// A free local address for Waterfalls to listen on.
    fn listen_addr() -> Result<SocketAddr, RegtestError> {
        Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?)
    }

    /// The last lines of the log, so an error shows why Waterfalls failed.
    fn log_tail(&self) -> String {
        let log = fs::read_to_string(&self.log_path).unwrap_or_default();
        let lines: Vec<&str> = log.lines().collect();

        lines[lines.len().saturating_sub(LOG_TAIL_LINES)..].join("\n")
    }
}

impl Drop for Waterfalls {
    fn drop(&mut self) {
        let _ = self.kill();
    }
}
