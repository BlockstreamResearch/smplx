use std::collections::HashMap;

use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::{AssetId, OutPoint, Script, Transaction, Txid, Witness};

use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::provider::elements::ElementsNetwork;
use crate::target::Elements;
use crate::transaction::hooks::{PartialInputHooks, PartialOutputHooks, TransactionHooks};
use crate::transaction::utxo::Utxo;
use crate::transaction::{FinalTransaction, FinalTransactionError, PartialInputError, UtxoError};

use super::{IssuanceInput, PartialInput, PartialOutput, UTXO};

impl TransactionHooks for Elements {
    fn is_balanced(tx: &FinalTransaction<Elements>) -> Result<bool, FinalTransactionError> {
        let mut transfers: HashMap<AssetId, i128> = HashMap::new();

        // Collecting all inputs
        for (input_index, input) in tx.inputs.iter().enumerate() {
            let (asset, amount) = input
                .get_asset_and_amount()
                .ok_or(FinalTransactionError::MissingInputSecrets { input_index })?;

            let transfer_entry = transfers.entry(asset).or_insert(0);
            *transfer_entry += i128::from(amount);

            // Issuance brings new assets into the transaction, so the declared amounts count as inputs.
            // A reissuance mints no new inflation tokens
            if let Some(issuance_details) = input.get_issuance_details()
                && let Some(issuance_input) = &input.issuance_input
            {
                let (issuance_amount, inflation_amount) = match issuance_input {
                    IssuanceInput::Issuance {
                        issuance_amount,
                        inflation_amount,
                        ..
                    } => (*issuance_amount, *inflation_amount),
                    IssuanceInput::Reissuance { issuance_amount, .. } => (*issuance_amount, 0),
                };

                *transfers.entry(issuance_details.asset_id).or_insert(0) += i128::from(issuance_amount);
                *transfers.entry(issuance_details.inflation_asset_id).or_insert(0) += i128::from(inflation_amount);
            }
        }

        for output in &tx.outputs {
            if output.script_pubkey.is_op_return() && output.amount == 0 {
                continue;
            }

            match transfers.get_mut(&output.asset) {
                Some(value) => {
                    *value -= i128::from(output.amount);
                }
                None => return Ok(false),
            }
        }

        // All transfers including fee should sum up to 0
        Ok(transfers.values().all(|&value| value == 0))
    }

    fn check_inputs(tx: &FinalTransaction<Elements>) -> Result<(), PartialInputError> {
        tx.check_inputs_assets_and_amounts()
    }

    fn add_fee_output(tx: &mut FinalTransaction<Elements>, amount: u64, network: &ElementsNetwork) {
        tx.add_output(PartialOutput::new(Script::new(), amount, network.policy_asset()));
    }

    fn set_fee(tx: &mut FinalTransaction<Elements>, fee: u64) {
        if let Some(fee_output) = tx.outputs.last_mut() {
            fee_output.amount = fee;
        }
    }

    fn extract_pst(tx: &FinalTransaction<Elements>) -> Result<PartiallySignedTransaction, FinalTransactionError> {
        tx.extract_blinded_pset()
    }

    fn set_final_witness(pst: &mut PartiallySignedTransaction, input_index: usize, stack: Vec<Vec<u8>>) {
        pst.inputs_mut()[input_index].final_script_witness = Some(Witness::from(stack));
    }

    fn extract_tx(pst: &PartiallySignedTransaction) -> Result<Transaction, FinalTransactionError> {
        Ok(pst.extract_tx()?)
    }

    fn fee_weight(tx: &Transaction) -> usize {
        tx.discount_weight()
    }
}

impl Utxo<Elements> for UTXO {
    fn explicit(outpoint: OutPoint, script: Script, amount: u64, network: &ElementsNetwork) -> Self {
        Self::explicit(outpoint, script, amount, network.policy_asset())
    }

    fn outpoint(&self) -> OutPoint {
        self.outpoint
    }

    fn txid(&self) -> Txid {
        self.outpoint.txid
    }

    fn amount(&self) -> Result<u64, UtxoError> {
        UTXO::amount(self)
    }

    fn into_input(self) -> PartialInput {
        PartialInput::new(self)
    }
}

impl PartialInputHooks<Elements> for PartialInput {
    fn outpoint(&self) -> OutPoint {
        self.outpoint
    }

    fn derivation_path(&self) -> Option<&DerivationPath> {
        self.derivation_path.as_ref()
    }

    fn fee_amount(&self, network: &ElementsNetwork) -> Option<u64> {
        self.asset_and_amount()
            .map(|(asset, amount)| if asset == network.policy_asset() { amount } else { 0 })
    }
}

impl PartialOutputHooks<Elements> for PartialOutput {
    fn new_payment(to: Script, amount: u64, network: &ElementsNetwork) -> Self {
        PartialOutput::new(to, amount, network.policy_asset())
    }

    fn fee_amount(&self, network: &ElementsNetwork) -> u64 {
        if self.asset == network.policy_asset() {
            self.amount
        } else {
            0
        }
    }

    fn amount_mut(&mut self) -> &mut u64 {
        &mut self.amount
    }
}
