use smplx_sdk::target::Elements;

use wasm_bindgen::prelude::*;

use crate::external_input::ExternalInput;
use crate::prepared_transaction::GenericPreparedTransaction;

/// A transaction on Elements whose `sighash_all`s are final, waiting for the caller to set each
/// external witness.
///
/// `Wallet.prepareStrict` and `Wallet.prepareStrictFee` make one. Read each input's
/// `sighashAll` with `externalInputs`, sign the input, set the witness with `setWitness`, then
/// call `Wallet.finalizePrepared`.
#[wasm_bindgen(js_namespace = elements)]
pub struct PreparedTransaction {
    pub(crate) inner: GenericPreparedTransaction<Elements>,
}

#[wasm_bindgen(js_namespace = elements)]
impl PreparedTransaction {
    /// Each input with an external witness, with its `sighashAll`, in input order.
    #[wasm_bindgen(js_name = externalInputs)]
    #[must_use]
    pub fn external_inputs(&self) -> Vec<ExternalInput> {
        self.inner.external_inputs()
    }

    /// The fee `Wallet.finalizePrepared` returns, in satoshis.
    #[must_use]
    pub fn fee(&self) -> u64 {
        self.inner.fee()
    }

    /// Sets the fields of `witness_json`, in `SimplicityHL` `.wit` shape, in the witness of
    /// external input `input_index`, keeping the other fields. Can be called again, for example
    /// to fix a field the program rejects.
    ///
    /// # Errors
    /// Returns an error if `witness_json` doesn't parse, the input has no external witness, or
    /// the program doesn't declare a field or declares another type for the field.
    #[wasm_bindgen(js_name = setWitness)]
    pub fn set_witness(&mut self, input_index: usize, witness_json: &str) -> Result<(), JsError> {
        self.inner.set_witness(input_index, witness_json)
    }
}
