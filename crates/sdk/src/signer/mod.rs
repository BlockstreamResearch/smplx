pub(crate) mod bitcoin;
/// The keys of a wallet, its address and the signatures it makes.
pub mod core;
pub(crate) mod elements;
/// Errors from a [`Signer`].
pub mod error;
pub(crate) mod hooks;

pub use core::Signer;
pub use error::SignerError;
