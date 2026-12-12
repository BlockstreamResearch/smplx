pub(crate) mod bitcoin;
/// The wallet that completes, signs and broadcasts transactions.
pub mod core;
pub(crate) mod elements;
/// Errors from a [`Wallet`].
pub mod error;
pub(crate) mod hooks;

pub use core::Wallet;
pub use error::WalletError;
