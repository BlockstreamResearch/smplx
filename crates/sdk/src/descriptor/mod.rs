pub(crate) mod bitcoin;
/// The public side of a signer's keys: addresses, public keys and derivation paths.
pub mod core;
pub(crate) mod elements;
pub(crate) mod hooks;

pub use core::Descriptor;
