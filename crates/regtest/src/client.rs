use std::net::TcpListener;

use electrsd::ElectrsD;
use electrsd::bitcoind;
use electrsd::bitcoind::bitcoincore_rpc::Auth;
use electrsd::bitcoind::{BitcoinD, Conf};

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::RegtestConfig;
use crate::error::RegtestError;
use crate::target::RegtestTarget;
use crate::waterfalls::{Waterfalls, WaterfallsArgs, WaterfallsRpcAuth};

/// Client for managing the background node, the `electrs` indexer and, optionally, the
/// Waterfalls indexer of a regtest.
pub struct RegtestClient {
    pub waterfalls: Option<Waterfalls>,
    pub electrs: ElectrsD,
    pub node: BitcoinD,
    config: RegtestConfig,
    zmq_addr: Option<String>,
}

impl RegtestClient {
    /// Creates a new `RegtestClient` by starting local instances of the node and the indexer of
    /// target `T`.
    ///
    /// # Panics
    /// Panics if binding to a local ZMQ port fails, or if starting the node executables fails.
    #[must_use]
    pub fn new<T: RegtestTarget>(config: &RegtestConfig) -> Self {
        let zmq_addr = T::ELECTRS_ZMQ.then(Self::get_zmq_addr);
        let node = Self::create_node::<T>(zmq_addr.as_deref(), config);
        let electrs = Self::create_electrs_node::<T>(&node, zmq_addr.as_deref(), config);

        Self {
            waterfalls: None,
            electrs,
            node,
            config: config.clone(),
            zmq_addr,
        }
    }

    /// Starts Waterfalls next to `electrs`, indexing the node of target `T`.
    ///
    /// Waterfalls authenticates to the node with the configured RPC credentials, or with the
    /// node's cookie without them.
    ///
    /// # Errors
    /// Returns `RegtestError::WaterfallsUnsupported` if Waterfalls can't index target `T`, or the
    /// error of starting the process.
    pub fn start_waterfalls<T: RegtestTarget>(&mut self) -> Result<(), RegtestError> {
        let network = T::WATERFALLS_NETWORK.ok_or(RegtestError::WaterfallsUnsupported(T::KIND))?;
        let node_url = self.rpc_url();
        let dir = self.node.workdir();

        let rpc_auth = match (&self.config.rpc_user, &self.config.rpc_password) {
            (Some(user), Some(password)) => WaterfallsRpcAuth::UserPass(user, password),
            _ => WaterfallsRpcAuth::CookieFile(&self.node.params.cookie_file),
        };

        let waterfalls = Waterfalls::start(&WaterfallsArgs {
            network,
            node_url: &node_url,
            rpc_auth,
            zmq_addr: self.zmq_addr.as_deref(),
            dir: &dir,
            port: self.config.waterfalls_port,
        })?;

        self.waterfalls = Some(waterfalls);

        Ok(())
    }

    /// Returns the Waterfalls REST API URL, if Waterfalls was started.
    #[must_use]
    pub fn waterfalls_url(&self) -> Option<&str> {
        self.waterfalls.as_ref().map(Waterfalls::url)
    }

    /// Returns the configured or default RPC URL for the node.
    pub fn rpc_url(&self) -> String {
        if let Some(port) = self.config.rpc_port {
            return format!("http://127.0.0.1:{port}");
        }

        self.node.rpc_url()
    }

    /// Returns the configured or default Esplora REST API URL for the `electrs` instance.
    ///
    /// # Panics
    /// Panics if an automatically assigned URL cannot be properly parsed.
    pub fn esplora_url(&self) -> String {
        if let Some(port) = self.config.esplora_port {
            return format!("http://127.0.0.1:{port}");
        }

        let url = self.electrs.esplora_url.clone().unwrap();
        let port = url.split_once(':').unwrap().1;

        format!("http://127.0.0.1:{port}")
    }

    /// Returns the RPC authentication credentials.
    ///
    /// # Panics
    /// Panics if no explicit credentials are provided and reading the generated cookie file fails.
    pub fn auth(&self) -> Auth {
        if let (Some(user), Some(password)) = (&self.config.rpc_user, &self.config.rpc_password) {
            return Auth::UserPass(user.clone(), password.clone());
        }

        let cookie = self.node.params.get_cookie_values().unwrap().unwrap();

        Auth::UserPass(cookie.user, cookie.password)
    }

    /// Terminates the running processes associated with this client.
    ///
    /// Note that killing the `electrs` process will typically stop the associated node automatically.
    ///
    /// # Errors
    /// Returns a `RegtestError` if terminating Waterfalls or the `electrs` daemon fails.
    pub fn kill(&mut self) -> Result<(), RegtestError> {
        if let Some(waterfalls) = &mut self.waterfalls {
            waterfalls.kill()?;
        }

        // electrs stops the node automatically
        self.electrs.kill().map_err(|_| RegtestError::ElectrsTermination)?;

        Ok(())
    }

    fn get_zmq_addr() -> String {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .to_string()
    }

    fn create_node<T: RegtestTarget>(zmq_addr: Option<&str>, config: &RegtestConfig) -> BitcoinD {
        let mut conf = Conf::default();
        let mut bin_args: Vec<String> = T::NODE_ARGS.iter().map(ToString::to_string).collect();

        // The node listens for peers on every interface by default
        bin_args.push("-bind=127.0.0.1".to_string());

        if let Some(port) = config.rpc_port {
            // The node library picks the RPC port itself, so a fixed port needs explicit bind settings
            bin_args.push("-rpcbind=127.0.0.1".to_string());
            bin_args.push(format!("-rpcbind=127.0.0.1:{port}"));
            bin_args.push("-rpcallowip=127.0.0.1/8".to_string());
        }

        if let (Some(user), Some(password)) = (&config.rpc_user, &config.rpc_password) {
            bin_args.push(format!("-rpcauth={}", Self::rpcauth(user, password)));
        }

        if let Some(zmq_addr) = zmq_addr {
            bin_args.push(format!("-zmqpubrawtx=tcp://{zmq_addr}"));
            bin_args.push(format!("-zmqpubrawblock=tcp://{zmq_addr}"));
            bin_args.push(format!("-zmqpubhashtx=tcp://{zmq_addr}"));
            bin_args.push(format!("-zmqpubhashblock=tcp://{zmq_addr}"));
            bin_args.push(format!("-zmqpubsequence=tcp://{zmq_addr}"));
        }

        bin_args.push("-rpcworkqueue=64".to_string());
        bin_args.push("-rpcthreads=16".to_string());

        conf.args = bin_args.iter().map(std::convert::AsRef::as_ref).collect::<Vec<&str>>();
        conf.network = T::CHAIN;
        conf.p2p = bitcoind::P2P::Yes;

        BitcoinD::with_conf(T::NODE_BIN, &conf).unwrap()
    }

    fn create_electrs_node<T: RegtestTarget>(
        node: &BitcoinD,
        zmq_addr: Option<&str>,
        config: &RegtestConfig,
    ) -> ElectrsD {
        let mut conf = electrsd::Conf::default();
        let mut bin_args: Vec<String> = zmq_addr.map(|addr| format!("--zmq-addr={addr}")).into_iter().collect();

        if let Some(port) = config.esplora_port {
            bin_args.push(format!("--http-addr=127.0.0.1:{port}"));
        }

        conf.args = bin_args.iter().map(std::convert::AsRef::as_ref).collect::<Vec<&str>>();
        conf.http_enabled = config.esplora_port.is_none();
        conf.network = T::CHAIN;

        ElectrsD::with_conf(T::ELECTRS_BIN, node, &conf).unwrap()
    }

    /// Generates an rpcauth string in the format `user:salt$hash`.
    fn rpcauth(user: &str, password: &str) -> String {
        let salt = hex::encode(user.as_bytes());
        let mut mac = Hmac::<Sha256>::new_from_slice(salt.as_bytes()).expect("HMAC accepts key of any size");

        mac.update(password.as_bytes());

        let hash = hex::encode(mac.finalize().into_bytes());

        format!("{user}:{salt}${hash}")
    }
}

impl Drop for RegtestClient {
    fn drop(&mut self) {
        let _ = self.kill();
    }
}
