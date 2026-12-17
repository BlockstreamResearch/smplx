use std::fs::{self, File};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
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
/// The file name of the configured RPC user and password Waterfalls reads.
const RPC_AUTH_FILE_NAME: &str = "rpc_auth";

/// The node RPC credentials Waterfalls broadcasts with.
pub(crate) enum WaterfallsRpcAuth<'a> {
    /// The node's cookie file.
    CookieFile(&'a Path),
    /// The configured user and password.
    UserPass(&'a str, &'a str),
}

/// What Waterfalls needs to index a regtest node.
pub(crate) struct WaterfallsArgs<'a> {
    /// The Waterfalls network name of the regtest chain, such as `elements-regtest`.
    pub(crate) network: &'a str,
    /// The node's RPC URL, which also serves the REST interface Waterfalls reads blocks from.
    pub(crate) node_url: &'a str,
    /// The node RPC credentials.
    pub(crate) rpc_auth: WaterfallsRpcAuth<'a>,
    /// The node's ZMQ address, so Waterfalls sees mempool transactions as they arrive.
    pub(crate) zmq_addr: Option<&'a str>,
    /// The directory the Waterfalls log and the configured RPC credentials are written to.
    pub(crate) dir: &'a Path,
    /// The local port to listen on, `None` for a free one.
    pub(crate) port: Option<u16>,
}

pub struct Waterfalls {
    process: Child,
    url: String,
    log_path: PathBuf,
}

impl Waterfalls {
    /// Starts Waterfalls on the given or a free local port, with CORS headers so web wallets can
    /// query it.
    ///
    /// # Errors
    /// Returns `RegtestError::WaterfallsStart` if the process can't be started, or `RegtestError::Io`
    /// if a free port can't be found or the log or credentials file can't be written.
    pub(crate) fn start(args: &WaterfallsArgs<'_>) -> Result<Self, RegtestError> {
        let listen = Self::listen_addr(args.port)?;
        let (log_path, log) = Self::create_log(args.dir)?;
        let rpc_auth_file = Self::rpc_auth_file(&args.rpc_auth, args.dir)?;

        let mut command = Command::new(WATERFALLS_BIN);

        command
            .arg("--network")
            .arg(args.network)
            .arg("--node-url")
            .arg(args.node_url)
            .arg("--rpc-user-password-file")
            .arg(rpc_auth_file)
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

    /// Creates the log file in `dir`, returning its path and the file Waterfalls writes to.
    fn create_log(dir: &Path) -> Result<(PathBuf, File), RegtestError> {
        let log_path = dir.join(LOG_FILE_NAME);
        let log = File::create(&log_path)?;

        Ok((log_path, log))
    }

    /// The file holding the RPC user and password, separated by `:`, as Waterfalls reads them: the
    /// cookie file, or a file written to `dir` for the configured credentials.
    fn rpc_auth_file(rpc_auth: &WaterfallsRpcAuth<'_>, dir: &Path) -> Result<PathBuf, RegtestError> {
        match rpc_auth {
            WaterfallsRpcAuth::CookieFile(path) => Ok(path.to_path_buf()),
            WaterfallsRpcAuth::UserPass(user, password) => {
                let path = dir.join(RPC_AUTH_FILE_NAME);

                fs::write(&path, format!("{user}:{password}"))?;

                Ok(path)
            }
        }
    }

    /// The local address for Waterfalls to listen on, on `port` or a free port.
    ///
    /// A taken `port` makes Waterfalls exit, which `wait_for_tip` reports with its log.
    fn listen_addr(port: Option<u16>) -> Result<SocketAddr, RegtestError> {
        if let Some(port) = port {
            return Ok(SocketAddr::from((Ipv4Addr::LOCALHOST, port)));
        }

        Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?.local_addr()?)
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
