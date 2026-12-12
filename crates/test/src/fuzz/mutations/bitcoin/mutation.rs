use std::fmt::{Display, Formatter, Result as FmtResult};

use simplicityhl::simplicity::bitcoin::hashes::Hash;
use simplicityhl::simplicity::bitcoin::{OutPoint, ScriptBuf, Txid};

use smplx_sdk::bitcoin::{Bitcoin, FinalTransaction, PartialInput, PartialOutput, Utxo};

use crate::fuzz::target::{FuzzTarget, TargetMutation};

/// A mutation only Bitcoin has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitcoinMutation {
    /// Appends an attacker input of `amount` and an attacker output paying it out.
    AddInput { amount: u64 },
}

impl TargetMutation<Bitcoin> for BitcoinMutation {
    fn apply(&self, transaction: &mut FinalTransaction) -> bool {
        let Self::AddInput { amount } = *self;

        let utxo = Utxo::new(
            OutPoint::new(Txid::from_byte_array([0xa7; 32]), transaction.n_inputs() as u32),
            ScriptBuf::new(),
            amount,
        );

        transaction.add_input(PartialInput::new(utxo), None);
        transaction.add_output(PartialOutput::new(Bitcoin::attacker_script(), amount));

        true
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::AddInput { .. } => "add input",
        }
    }
}

impl Display for BitcoinMutation {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::AddInput { amount } => write!(f, "add an input of {amount}"),
        }
    }
}
