use simplicityhl::simplicity::bitcoin::{Psbt, Transaction, Witness};

use crate::bitcoin::BitcoinNetwork;
use crate::target::Bitcoin;
use crate::transaction::hooks::{PartialInputHooks, PartialOutputHooks, TransactionHooks};
use crate::transaction::{DraftTransaction, DraftTransactionError, PartialInputError};

use super::{PartialInput, PartialOutput};

impl TransactionHooks for Bitcoin {
    fn is_balanced(dt: &DraftTransaction<Bitcoin>) -> Result<bool, DraftTransactionError> {
        let inputs: u128 = dt
            .inputs
            .iter()
            .map(|input| u128::from(input.partial_input.amount()))
            .sum();
        let outputs: u128 = dt.outputs.iter().map(|output| u128::from(output.amount)).sum();

        Ok(outputs <= inputs)
    }

    fn check_inputs(_dt: &DraftTransaction<Bitcoin>) -> Result<(), PartialInputError> {
        Ok(())
    }

    fn add_fee_output(_dt: &mut DraftTransaction<Bitcoin>, _amount: u64, _network: &BitcoinNetwork) {}

    fn set_fee(_dt: &mut DraftTransaction<Bitcoin>, _fee: u64) {}

    fn extract_pst(dt: &DraftTransaction<Bitcoin>) -> Result<Psbt, DraftTransactionError> {
        Ok(dt.extract_psbt())
    }

    fn set_final_witness(pst: &mut Psbt, input_index: usize, stack: Vec<Vec<u8>>) {
        pst.inputs[input_index].final_script_witness = Some(Witness::from(stack));
    }

    fn extract_tx(pst: &Psbt) -> Result<Transaction, DraftTransactionError> {
        Ok(pst.clone().extract_tx_unchecked_fee_rate())
    }

    fn fee_weight(tx: &Transaction) -> usize {
        tx.weight()
            .to_wu()
            .try_into()
            .expect("a transaction's weight fits usize")
    }
}

impl PartialInputHooks<Bitcoin> for PartialInput {
    fn fee_amount(&self, _network: &BitcoinNetwork) -> Option<u64> {
        Some(Self::amount(self))
    }
}

impl PartialOutputHooks<Bitcoin> for PartialOutput {
    fn fee_amount(&self, _network: &BitcoinNetwork) -> u64 {
        self.amount
    }
}
