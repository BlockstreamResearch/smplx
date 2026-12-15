//! Building transactions for the [`Wallet`](crate::wallet::Wallet) to complete.
//!
//! A [`DraftTransaction`] holds inputs and outputs. Each input spends a UTXO through a partial
//! input, such as the Elements [`PartialInput`](crate::elements::PartialInput). An input that
//! spends a Simplicity program's output also carries a [`ProgramInput`] with the program and its
//! witness. The signature the wallet adds to each input is a [`NativeSignature`] or a
//! [`ProgramSignature`].
//!
//! ```ignore
//! let mut tx = DraftTransaction::new();
//!
//! tx.add_program_input(
//!     PartialInput::new(utxo),
//!     ProgramInput::new(Box::new(program), witness),
//!     Some(ProgramSignature::new("SIGNATURE")),
//! );
//! tx.add_output(PartialOutput::new(script, 40_000, network.policy_asset()));
//!
//! let receipt = wallet.broadcast(&tx)?;
//! ```
//!
//! The wallet adds a change output unless the change is too small to keep, and on Elements the
//! fee output. Don't add them yourself unless you sign with `Wallet::sign_tx`, which signs exactly the
//! transaction it is given.

pub(crate) mod bitcoin;
/// Represents a fully finalized target transaction schema ready for signing and broadcasting.
pub mod core;
pub(crate) mod elements;
/// Errors for transaction accounting and UTXO data access.
pub mod error;
pub(crate) mod hooks;
/// The program and witness of an input that spends a Simplicity program's output.
pub mod program_input;
/// Describes the signatures the wallet puts on inputs.
pub mod required_signature;
/// The traits that generic code uses on the UTXOs, inputs and outputs of any target.
pub mod traits;
/// Contains data representing the submission status of a broadcast transaction.
pub mod tx_receipt;
mod witness_injector;

pub use core::{DraftInput, DraftTransaction};
pub use error::{DraftTransactionError, PartialInputError, UtxoError, WitnessWrappingError};
pub use program_input::ProgramInput;
pub use required_signature::{NativeSignature, ProgramSignature, RequiredSignature, SigMessage};
pub use traits::{
    AddressTrait, LockTimeTrait, PartialInputTrait, PartialOutputTrait, ScriptTrait, SequenceTrait, UtxoTrait,
};
pub use tx_receipt::TxReceipt;
