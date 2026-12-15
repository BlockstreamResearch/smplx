use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::{Script, Transaction, Witness};

use crate::provider::elements::ElementsNetwork;
use crate::target::Elements;
use crate::transaction::hooks::{PartialInputHooks, PartialOutputHooks, TransactionHooks};
use crate::transaction::{DraftTransaction, DraftTransactionError, PartialInputError};

use super::{PartialInput, PartialOutput};

impl TransactionHooks for Elements {
    fn is_balanced(tx: &DraftTransaction<Elements>) -> Result<bool, DraftTransactionError> {
        tx.balances_every_asset()
    }

    fn check_inputs(tx: &DraftTransaction<Elements>) -> Result<(), PartialInputError> {
        tx.check_inputs_assets_and_amounts()
    }

    fn add_fee_output(tx: &mut DraftTransaction<Elements>, amount: u64, network: &ElementsNetwork) {
        tx.add_output(PartialOutput::new(Script::new(), amount, network.policy_asset()));
    }

    fn set_fee(tx: &mut DraftTransaction<Elements>, fee: u64) {
        if let Some(fee_output) = tx.outputs.last_mut() {
            fee_output.amount = fee;
        }
    }

    fn extract_pst(tx: &DraftTransaction<Elements>) -> Result<PartiallySignedTransaction, DraftTransactionError> {
        tx.extract_blinded_pset()
    }

    fn set_final_witness(pst: &mut PartiallySignedTransaction, input_index: usize, stack: Vec<Vec<u8>>) {
        pst.inputs_mut()[input_index].final_script_witness = Some(Witness::from(stack));
    }

    fn extract_tx(pst: &PartiallySignedTransaction) -> Result<Transaction, DraftTransactionError> {
        Ok(pst.extract_tx()?)
    }

    fn fee_weight(tx: &Transaction) -> usize {
        tx.discount_weight()
    }
}

impl PartialInputHooks<Elements> for PartialInput {
    fn fee_amount(&self, network: &ElementsNetwork) -> Option<u64> {
        self.asset_and_amount()
            .map(|(asset, amount)| if asset == network.policy_asset() { amount } else { 0 })
    }
}

impl PartialOutputHooks<Elements> for PartialOutput {
    fn fee_amount(&self, network: &ElementsNetwork) -> u64 {
        if self.asset == network.policy_asset() {
            self.amount
        } else {
            0
        }
    }
}
