use smplx_sdk::target::Elements;

use wasm_bindgen::prelude::*;

use crate::external_input::ExternalInput;
use crate::prepared_transaction::GenericPreparedTransaction;

/// A transaction on Elements with every input and output final, waiting for the witnesses the
/// caller makes, such as hash-based signatures.
///
/// `Wallet.prepareStrict` and `Wallet.prepareStrictFee` return one. For each entry of
/// `externalInputs`, sign its `sighashAll` and pass the witness to `setWitness`. Then
/// `Wallet.finalizePrepared` returns the signed transaction.
#[wasm_bindgen(js_namespace = elements)]
pub struct PreparedTransaction {
    pub(crate) inner: GenericPreparedTransaction<Elements>,
}

#[wasm_bindgen(js_namespace = elements)]
impl PreparedTransaction {
    /// The inputs whose witness the caller sets, in input order, each with the `sighashAll` to
    /// sign.
    #[wasm_bindgen(js_name = externalInputs)]
    #[must_use]
    pub fn external_inputs(&self) -> Vec<ExternalInput> {
        self.inner.external_inputs()
    }

    /// The fee the finalized transaction pays, in satoshis.
    #[must_use]
    pub fn fee(&self) -> u64 {
        self.inner.fee()
    }

    /// The PSET, as base64, that the external inputs' `sighashAll`s commit to, with every other
    /// input finalized. Its inputs carry the outputs they spend, so a signer can recompute a
    /// `sighashAll` and check what it signs.
    #[must_use]
    pub fn pst(&self) -> String {
        self.inner.prepared.pst().to_string()
    }

    /// Sets the witness fields in `witness_json` on external input `input_index`, and keeps the
    /// fields it doesn't name. `witness_json` has the `SimplicityHL` `.wit` shape, as in
    /// `addProgramInput`.
    ///
    /// Call again to change a field: the `sighashAll` stays the same, so a signature stays valid.
    ///
    /// # Errors
    /// Returns an error if `witness_json` doesn't parse, input `input_index` has no external
    /// witness, or the program declares no field of a given name or another type for the field.
    #[wasm_bindgen(js_name = setWitness)]
    pub fn set_witness(&mut self, input_index: usize, witness_json: &str) -> Result<(), JsError> {
        self.inner.set_witness(input_index, witness_json)
    }
}
