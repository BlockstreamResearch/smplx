//! Local execution of program inputs, shared by fuzz and unit tests.

mod outcome;
mod signed_transaction;

pub use outcome::{Outcome, Rejection};

pub(crate) use outcome::SetupError;
pub(crate) use signed_transaction::SignedTransaction;
