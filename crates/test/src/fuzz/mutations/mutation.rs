use std::fmt::{Display, Formatter, Result as FmtResult};

use smplx_sdk::transaction::{DraftTransaction, LockTimeTrait, PartialInputTrait, PartialOutputTrait, SequenceTrait};

use crate::execution::SetupError;
use crate::fuzz::target::FuzzTarget;

use super::MutationTrait;

/// One change to the assembled transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mutation<T: FuzzTarget> {
    /// Transfers `amount` from output `from` to output `to`, e.g. of the same asset.
    TransferValue {
        /// The output losing `amount`.
        from: usize,
        /// The output gaining `amount`.
        to: usize,
        /// The amount moved.
        amount: u64,
    },
    /// Sets the transaction's locktime.
    SetLocktime(T::LockTime),
    /// Sets the sequence of input `input`.
    SetSequence {
        /// The input index.
        input: usize,
        /// The new sequence.
        sequence: T::Sequence,
    },
    /// Appends an attacker output with `amount` taken from output `from`.
    AddOutput {
        /// The output losing `amount`.
        from: usize,
        /// The amount of the new output.
        amount: u64,
    },
    /// Swaps two inputs.
    SwapInputs(usize, usize),
    /// Swaps two outputs.
    SwapOutputs(usize, usize),
    /// A mutation only the target has.
    Target(T::SpecificMutation),
}

impl<T: FuzzTarget> Mutation<T> {
    /// # Errors
    /// Returns a [`SetupError`] when the mutation does not fit `transaction`.
    pub(crate) fn apply(&self, transaction: &mut DraftTransaction<T>) -> Result<(), SetupError> {
        let unfit = || SetupError::Engine(format!("`{self}` does not fit the transaction"));

        match self {
            Self::TransferValue { from, to, amount } => {
                let (from, to) = (*from, *to);
                let outputs = transaction.outputs_mut();

                if from == to
                    || from >= outputs.len()
                    || to >= outputs.len()
                    || outputs[from].asset() != outputs[to].asset()
                {
                    return Err(unfit());
                }

                *outputs[from].amount_mut() = outputs[from].amount().checked_sub(*amount).ok_or_else(unfit)?;
                *outputs[to].amount_mut() = outputs[to].amount().checked_add(*amount).ok_or_else(unfit)?;
            }
            Self::SetLocktime(locktime) => {
                transaction.set_locktime(*locktime);
            }
            Self::SetSequence { input, sequence } => {
                let input = &mut transaction
                    .inputs_mut()
                    .get_mut(*input)
                    .ok_or_else(unfit)?
                    .partial_input;

                *input = input.clone().with_sequence(*sequence);
            }
            Self::AddOutput { from, amount } => {
                let source = transaction.outputs_mut().get_mut(*from).ok_or_else(unfit)?;
                *source.amount_mut() = source.amount().checked_sub(*amount).ok_or_else(unfit)?;
                let output = T::attacker_output(source, *amount);

                transaction.add_output(output);
            }
            Self::SwapInputs(first, second) => {
                if first == second || *first.max(second) >= transaction.n_inputs() {
                    return Err(unfit());
                }

                transaction.inputs_mut().swap(*first, *second);
            }
            Self::SwapOutputs(first, second) => {
                if first == second || *first.max(second) >= transaction.n_outputs() {
                    return Err(unfit());
                }

                transaction.outputs_mut().swap(*first, *second);
            }
            Self::Target(mutation) => {
                if !mutation.apply(transaction) {
                    return Err(unfit());
                }
            }
        }

        Ok(())
    }

    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::TransferValue { .. } => "transfer value",
            Self::SetLocktime(_) => "set locktime",
            Self::SetSequence { .. } => "set sequence",
            Self::AddOutput { .. } => "add output",
            Self::SwapInputs(..) => "swap inputs",
            Self::SwapOutputs(..) => "swap outputs",
            Self::Target(mutation) => mutation.kind(),
        }
    }
}

impl<T: FuzzTarget> Display for Mutation<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::TransferValue { from, to, amount } => {
                write!(f, "transfer {amount} from output {from} to output {to}")
            }
            Self::SetLocktime(locktime) => {
                write!(f, "set the locktime to {}", locktime.to_consensus_u32())
            }
            Self::SetSequence { input, sequence } => {
                write!(
                    f,
                    "set the sequence of input {input} to {:#x}",
                    sequence.to_consensus_u32()
                )
            }
            Self::AddOutput { from, amount } => write!(f, "add an output of {amount} from output {from}"),
            Self::SwapInputs(first, second) => write!(f, "swap inputs {first} and {second}"),
            Self::SwapOutputs(first, second) => write!(f, "swap outputs {first} and {second}"),
            Self::Target(mutation) => write!(f, "{mutation}"),
        }
    }
}
