#![doc(html_logo_url = "https://raw.githubusercontent.com/BlockstreamResearch/smplx/master/docs/simplex_logo.png")]
#![doc(html_root_url = "https://docs.rs/smplx-sdk/latest/simplex/")]
#![cfg_attr(doc, doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR" ), "/", "README.md")))]
#![cfg_attr(not(doc), doc = "Simplex SDK")]
#![warn(clippy::all, clippy::pedantic, missing_docs)]

/// Bitcoin model types and the generic types on Bitcoin.
pub mod bitcoin;
/// Common constants and identifiers used across the Simplex SDK.
pub mod constants;
/// The public side of a signer's keys: addresses, public keys and derivation paths.
pub mod descriptor;
/// Elements model types and the generic types on Elements.
pub mod elements;
/// Global state, configuration, and shared context used throughout the SDK.
pub mod global;
/// Core abstractions, definitions, and errors for compiling and evaluating Simplicity programs.
pub mod program;
/// Interfaces and implementations for interacting with blockchain nodes and APIs.
pub mod provider;
/// The keys of a wallet and the signatures it makes.
pub mod signer;
/// The chains the sdk works with.
pub mod target;
pub mod transaction;
/// General utility functions, conversions, and helper tools.
pub mod utils;
/// Wallets that complete, sign and broadcast transactions.
pub mod wallet;
