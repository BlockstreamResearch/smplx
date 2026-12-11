use simplicityhl::simplicity::bitcoin::OutPoint;

use crate::bitcoin::BitcoinNetwork;
use crate::target::Bitcoin;
use crate::transaction::hooks::TransactionHooks;
use crate::transaction::{FinalInput, FinalTransaction, FinalTransactionError};

use super::{PartialInput, PartialOutput};

impl TransactionHooks for Bitcoin {
    fn input_outpoint(input: &PartialInput) -> OutPoint {
        input.outpoint
    }

    fn input_fee_amount(
        input: &FinalInput<Bitcoin>,
        _input_index: usize,
        _network: &BitcoinNetwork,
    ) -> Result<u64, FinalTransactionError> {
        Ok(input.partial_input.amount())
    }

    fn output_fee_amount(output: &PartialOutput, _network: &BitcoinNetwork) -> u64 {
        output.amount
    }

    fn is_balanced(tx: &FinalTransaction<Bitcoin>) -> Result<bool, FinalTransactionError> {
        let inputs: u128 = tx
            .inputs
            .iter()
            .map(|input| u128::from(input.partial_input.amount()))
            .sum();
        let outputs: u128 = tx.outputs.iter().map(|output| u128::from(output.amount)).sum();

        Ok(outputs <= inputs)
    }
}
