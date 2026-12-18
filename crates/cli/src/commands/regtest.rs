use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use smplx_regtest::Regtest as RegtestRunner;
use smplx_regtest::{Miner, RegtestConfig, RegtestTarget};
use smplx_sdk::target::{Bitcoin, Elements, TargetKind};

use crate::commands::error::CommandError;

pub struct Regtest;

impl Regtest {
    /// Starts the regtest environment of `target` and blocks until terminated via Ctrl-C.
    ///
    /// # Errors
    /// Returns a `CommandError` if initializing the environment from the config fails, or if shutting down the client fails.
    ///
    /// # Panics
    /// Panics if setting the Ctrl-C handler fails, or if required RPC authentication credentials cannot be unwrapped.
    pub fn run(config: &RegtestConfig, target: TargetKind) -> Result<(), CommandError> {
        match target {
            TargetKind::Elements => Self::run_on::<Elements>(config),
            TargetKind::Bitcoin => Self::run_on::<Bitcoin>(config),
        }
    }

    fn run_on<T: RegtestTarget>(config: &RegtestConfig) -> Result<(), CommandError> {
        // The client will be killed automatically via the Drop trait implementation
        let (client, wallet) = RegtestRunner::from_config::<T>(config)?;

        // Declared after the client, so the miner stops before the nodes do
        let _miner = if config.auto_mine || config.block_time.is_some() {
            Some(Miner::start::<T>(&client, config.auto_mine, config.block_time)?)
        } else {
            None
        };

        let running = Arc::new(AtomicBool::new(true));
        let handler_running = running.clone();

        let main_thread = std::thread::current();

        ctrlc::set_handler(move || {
            handler_running.store(false, Ordering::SeqCst);
            main_thread.unpark();
        })
        .expect("Error setting Ctrl-C handler");

        println!("======================================");
        println!("Waiting for Ctrl-C...");
        println!();
        println!("Target: {}", T::KIND);
        println!("RPC: {}", client.rpc_url());
        println!("Esplora: {}", client.esplora_url());

        if let Some(waterfalls_url) = client.waterfalls_url() {
            println!("Waterfalls: {waterfalls_url}");
        }

        if let Ok((Some(user), Some(password))) = client.auth().get_user_pass() {
            println!("User: {user}, Password: {password}");
        }

        println!();
        println!("Wallet: {}", wallet.get_address());

        if config.auto_mine {
            println!("Mining: as soon as transactions arrive");
        }

        if let Some(block_time) = config.block_time {
            println!("Mining: every {block_time} second(s) without a block");
        }

        println!("======================================");

        while running.load(Ordering::SeqCst) {
            std::thread::park();
        }

        Ok(())
    }
}
