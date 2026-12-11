use std::collections::HashMap;

use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::{AssetId, OutPoint, Script, Transaction, Txid, Witness};

use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::provider::elements::ElementsNetwork;
use crate::target::Elements;
use crate::transaction::hooks::TransactionHooks;
use crate::transaction::{FinalInput, FinalTransaction, FinalTransactionError, PartialInputError, UtxoError};

use super::{IssuanceInput, PartialInput, PartialOutput, UTXO};

impl TransactionHooks for Elements {
    fn utxo_outpoint(utxo: &UTXO) -> OutPoint {
        utxo.outpoint
    }

    fn utxo_amount(utxo: &UTXO) -> Result<u64, UtxoError> {
        utxo.amount()
    }

    fn outpoint_txid(outpoint: OutPoint) -> Txid {
        outpoint.txid
    }

    fn utxo_input(utxo: UTXO) -> PartialInput {
        PartialInput::new(utxo)
    }

    fn input_outpoint(input: &PartialInput) -> OutPoint {
        input.outpoint
    }

    fn input_derivation_path(input: &PartialInput) -> Option<&DerivationPath> {
        input.derivation_path.as_ref()
    }

    fn payment_output(to: Script, amount: u64, network: &ElementsNetwork) -> PartialOutput {
        PartialOutput::new(to, amount, network.policy_asset())
    }

    fn output_amount_mut(output: &mut PartialOutput) -> &mut u64 {
        &mut output.amount
    }

    fn input_fee_amount(
        input: &FinalInput<Elements>,
        input_index: usize,
        network: &ElementsNetwork,
    ) -> Result<u64, FinalTransactionError> {
        let (asset, amount) = input
            .get_asset_and_amount()
            .ok_or(FinalTransactionError::MissingInputSecrets { input_index })?;

        Ok(if asset == network.policy_asset() { amount } else { 0 })
    }

    fn output_fee_amount(output: &PartialOutput, network: &ElementsNetwork) -> u64 {
        if output.asset == network.policy_asset() {
            output.amount
        } else {
            0
        }
    }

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
