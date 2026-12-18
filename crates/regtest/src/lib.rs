#![warn(clippy::all, clippy::pedantic)]

mod bitcoin;
pub mod client;
pub mod config;
pub mod core;
mod elements;
pub mod error;
pub mod miner;
pub mod target;
pub mod waterfalls;

pub use config::RegtestConfig;
pub use core::Regtest;
pub use miner::Miner;
pub use target::RegtestTarget;
pub use waterfalls::Waterfalls;
