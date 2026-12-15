use smplx_sdk::target::Target;
use smplx_sdk::transaction::PreparedTransaction;

use wasm_bindgen::prelude::*;

use crate::draft_transaction::GenericDraftTransaction;
use crate::external_input::ExternalInput;

/// A transaction on target `T` waiting for its external witnesses, behind the
/// `PreparedTransaction` class of each target.
pub(crate) struct GenericPreparedTransaction<T: Target> {
    pub(crate) prepared: PreparedTransaction<T>,
}

impl<T: Target> GenericPreparedTransaction<T> {
    pub(crate) fn new(prepared: PreparedTransaction<T>) -> Self {
        Self { prepared }
    }

    pub(crate) fn external_inputs(&self) -> Vec<ExternalInput> {
        self.prepared
            .external_inputs()
            .iter()
            .map(|(index, sighash_all)| ExternalInput::new(*index, sighash_all))
            .collect()
    }

    pub(crate) fn fee(&self) -> u64 {
        self.prepared.fee()
    }

    pub(crate) fn set_witness(&mut self, input_index: usize, witness_json: &str) -> Result<(), JsError> {
        let witness = GenericDraftTransaction::<T>::witness_values(Some(witness_json))?;

        self.prepared
            .set_witness(input_index, witness)
            .map_err(|e| JsError::new(&format!("Could not set the witness: {e}")))
    }
}
