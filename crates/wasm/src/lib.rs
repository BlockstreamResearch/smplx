#![warn(clippy::all, clippy::pedantic, missing_docs)]
//! WebAssembly bindings for the Simplex SDK.
//!
//! This crate exists so the SDK itself stays free of `wasm-bindgen` annotations.
//!
//! The classes of each target sit in a JavaScript namespace of the same name, `elements` or
//! `bitcoin`, as in the SDK.

/// The classes for Bitcoin.
pub mod bitcoin;
mod draft_transaction;
/// The classes for Elements and Liquid.
pub mod elements;
/// The class that names an input whose witness the caller sets.
mod external_input;
mod prepared_transaction;
mod program;
mod signed_transaction;
mod version;
mod wallet;

pub use external_input::ExternalInput;
pub use signed_transaction::SignedTransaction;
pub use version::sdk_version;
