use std::collections::HashMap;

use simplicityhl::elements::{AssetId, OutPoint};

use crate::provider::elements::ElementsNetwork;
use crate::target::Elements;
use crate::transaction::hooks::TransactionHooks;
use crate::transaction::{FinalInput, FinalTransaction, FinalTransactionError};

use super::{IssuanceInput, PartialInput, PartialOutput};

impl TransactionHooks for Elements {
    fn input_outpoint(input: &PartialInput) -> OutPoint {
        input.outpoint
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
}
