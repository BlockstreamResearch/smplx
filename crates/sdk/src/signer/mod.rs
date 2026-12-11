pub(crate) mod bitcoin;
/// Core implementations and abstractions for transaction signing mechanisms in the Simplex SDK.
pub mod core;
pub(crate) mod elements;
/// Signer-specific error enumerations capturing execution constraints and mapping internal failure types.
pub mod error;
pub(crate) mod hooks;
/// Utilities for injecting witness data bindings into Simplicity environments.
pub use core::{Signer, SignerTrait};
pub use error::SignerError;
