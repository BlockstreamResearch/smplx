use std::fmt::{Display, Formatter, Result as FmtResult};

use proptest::test_runner::TestRng;

use simplicityhl::simplicity::bitcoin::hashes::Hash;
use simplicityhl::simplicity::bitcoin::{OutPoint, ScriptBuf, Txid};

use smplx_sdk::bitcoin::{Bitcoin, FinalTransaction, PartialInput, PartialOutput, Utxo};

use crate::fuzz::mutations::DrawContext;
use crate::fuzz::target::FuzzTarget;

/// A mutation only Bitcoin has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitcoinMutation {
    /// Appends an attacker input of `amount` and an attacker output paying it out.
    AddInput {
        /// The amount of the new input and output.
        amount: u64,
    },
}

impl BitcoinMutation {
    /// Applies the mutation. Returns `false` when it doesn't fit `transaction`.
    pub(super) fn apply(&self, transaction: &mut FinalTransaction) -> bool {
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

    /// An attacker UTXO.
    #[allow(clippy::unnecessary_wraps)]
    pub(super) fn draw_add_input(context: &DrawContext<'_, Bitcoin>, rng: &mut TestRng) -> Option<Self> {
        Some(Self::AddInput {
            amount: context.draw_input_amount(rng),
        })
    }
}

impl Display for BitcoinMutation {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::AddInput { amount } => write!(f, "add an input of {amount}"),
        }
    }
}
