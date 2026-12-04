#![warn(clippy::all, clippy::pedantic)]

mod args;
pub mod client;
pub mod config;
pub mod error;
pub mod miner;
pub mod regtest;

pub use config::RegtestConfig;
pub use miner::Miner;
pub use regtest::Regtest;
