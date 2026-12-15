use simplicityhl::num::U256;

use smplx_sdk::target::Target;
use smplx_sdk::transaction::{DraftTransaction, PartialInputTrait, PartialOutputTrait};
use smplx_sdk::utils::hash_script;

/// What guided generation draws from the scenario's transaction.
#[derive(Clone, Debug)]
pub(crate) struct FuzzTransactionSchema {
    /// Amounts, assets and script hashes of the inputs and outputs.
    pub(crate) literals: Vec<U256>,
    /// The larger of the input and output counts.
    pub(crate) utxos_max: u32,
}

impl FuzzTransactionSchema {
    pub(crate) fn of<T: Target>(transaction: &DraftTransaction<T>) -> Self {
        let inputs = transaction.inputs().iter().map(|input| {
            let input = &input.partial_input;

            (input.amount(), input.asset(), input.script_hash())
        });
        let outputs = transaction
            .outputs()
            .iter()
            .map(|output| (Some(output.amount()), output.asset(), output.script_hash()));

        let empty_script_hash = hash_script(&[]);
        let mut literals = Vec::new();

        for (amount, asset, script_hash) in inputs.chain(outputs) {
            literals.extend(amount.map(U256::from));
            literals.extend(asset.map(U256::from_byte_array));

            if script_hash != empty_script_hash {
                literals.push(U256::from_byte_array(script_hash));
            }
        }

        Self {
            literals,
            utxos_max: u32::try_from(transaction.n_inputs().max(transaction.n_outputs())).unwrap_or(u32::MAX),
        }
    }
}
