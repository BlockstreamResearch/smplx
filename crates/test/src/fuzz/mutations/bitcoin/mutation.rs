use std::fmt::{Display, Formatter, Result as FmtResult};

use proptest::test_runner::TestRng;

use rand::RngExt;

use simplicityhl::simplicity::bitcoin::hashes::Hash;
use simplicityhl::simplicity::bitcoin::{OutPoint, ScriptBuf, Txid};

use smplx_sdk::bitcoin::{Bitcoin, DraftTransaction, PartialInput, PartialOutput, Utxo};

use crate::fuzz::mutations::DrawContext;
use crate::fuzz::target::FuzzTarget;

/// A mutation only Bitcoin has.
///
/// Bitcoin has no fee output, so value moves to and from the fee.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitcoinMutation {
    /// Moves `amount` from output `from` to the fee.
    TransferToFee {
        /// The output losing `amount`.
        from: usize,
        /// The amount moved.
        amount: u64,
    },
    /// Moves `amount` of the fee to output `to`.
    TransferFromFee {
        /// The output gaining `amount`.
        to: usize,
        /// The amount moved.
        amount: u64,
    },
    /// Appends an attacker input of `amount` and an attacker output paying it out.
    AddInput {
        /// The amount of the new input and output.
        amount: u64,
    },
}

impl BitcoinMutation {
    /// Applies the mutation. Returns `false` when it doesn't fit `transaction`.
    pub(super) fn apply(&self, transaction: &mut DraftTransaction) -> bool {
        match *self {
            Self::TransferToFee { from, amount } => {
                let Some(output) = transaction.outputs_mut().get_mut(from) else {
                    return false;
                };
                let Some(left) = output.amount.checked_sub(amount) else {
                    return false;
                };

                output.amount = left;
            }
            Self::TransferFromFee { to, amount } => {
                if transaction.fee().is_none_or(|fee| amount > fee) {
                    return false;
                }

                let Some(output) = transaction.outputs_mut().get_mut(to) else {
                    return false;
                };
                let Some(gained) = output.amount.checked_add(amount) else {
                    return false;
                };

                output.amount = gained;
            }
            Self::AddInput { amount } => {
                let utxo = Utxo::new(
                    OutPoint::new(Txid::from_byte_array([0xa7; 32]), transaction.n_inputs() as u32),
                    ScriptBuf::new(),
                    amount,
                );

                transaction.add_input(PartialInput::new(utxo), None);
                transaction.add_output(PartialOutput::new(Bitcoin::attacker_script(), amount));
            }
        }

        true
    }

    /// Draws a transfer of part of a funded targeted output to the fee.
    pub(super) fn draw_transfer_to_fee(context: &DrawContext<'_, Bitcoin>, rng: &mut TestRng) -> Option<Self> {
        let outputs = context.funded_outputs();

        if outputs.is_empty() {
            return None;
        }

        let from = outputs[rng.random_range(0..outputs.len())];
        let amount = context.draw_amount(context.transaction().outputs()[from].amount, rng);

        Some(Self::TransferToFee { from, amount })
    }

    /// Draws a transfer of part of the fee to a targeted output, which may hold 0 sats.
    pub(super) fn draw_transfer_from_fee(context: &DrawContext<'_, Bitcoin>, rng: &mut TestRng) -> Option<Self> {
        let fee = context.transaction().fee().unwrap_or(0);
        let outputs = context.targeted_outputs();

        if fee == 0 || outputs.is_empty() {
            return None;
        }

        let to = outputs[rng.random_range(0..outputs.len())];
        let amount = context.draw_amount(fee, rng);

        Some(Self::TransferFromFee { to, amount })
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
            Self::TransferToFee { from, amount } => write!(f, "transfer {amount} from output {from} to the fee"),
            Self::TransferFromFee { to, amount } => write!(f, "transfer {amount} from the fee to output {to}"),
            Self::AddInput { amount } => write!(f, "add an input of {amount}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use proptest::test_runner::RngAlgorithm;

    use crate::fuzz::mutations::{Mutation, Mutations, Mutator};

    use super::*;

    #[test]
    fn single_output_gets_amount_mutations() {
        let mut transaction = DraftTransaction::new();

        transaction.add_input(
            PartialInput::new(Utxo::new(OutPoint::null(), ScriptBuf::new(), 1000)),
            None,
        );
        transaction.add_output(PartialOutput::new(ScriptBuf::new(), 900));

        let mutator = Mutator::new(Mutations::none().amounts().everywhere(), &transaction, &[]).unwrap();
        let mut rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
        let mut kinds = HashSet::new();

        for _ in 0..200 {
            let (mutations, mutated) = mutator.generate(&mut rng);

            assert_eq!(mutated.is_balanced(), Ok(true), "{mutations:?}");
            kinds.extend(mutations.iter().map(Mutation::kind));
        }

        assert_eq!(kinds, HashSet::from(["transfer to fee", "transfer from fee"]));
    }

    #[test]
    fn zero_sat_output_gets_the_fee() {
        let mut transaction = DraftTransaction::new();

        transaction.add_input(
            PartialInput::new(Utxo::new(OutPoint::null(), ScriptBuf::new(), 1000)),
            None,
        );
        transaction.add_output(PartialOutput::new(ScriptBuf::new(), 0));

        let mutator = Mutator::new(Mutations::none().amounts().everywhere(), &transaction, &[]).unwrap();
        let mut rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
        let (mutations, mutated) = mutator.generate(&mut rng);

        assert_eq!(mutations[0].kind(), "transfer from fee");
        assert!(mutated.outputs()[0].amount > 0);
    }
}
