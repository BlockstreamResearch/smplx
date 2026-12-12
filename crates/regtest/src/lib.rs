#![warn(clippy::all, clippy::pedantic)]

mod bitcoin;
pub mod client;
pub mod config;
pub mod core;
mod elements;
pub mod error;
pub mod hooks;
pub mod miner;

pub use config::RegtestConfig;
pub use core::Regtest;
pub use hooks::RegtestHooks;
pub use miner::Miner;
