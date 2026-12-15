use wasm_bindgen::prelude::*;

/// An input whose witness the caller sets, with the `sighash_all` the caller signs.
#[wasm_bindgen]
pub struct ExternalInput {
    index: usize,
    sighash_all: String,
}

#[wasm_bindgen]
impl ExternalInput {
    pub(crate) fn new(index: usize, sighash_all: &[u8; 32]) -> Self {
        Self {
            index,
            sighash_all: hex::encode(sighash_all),
        }
    }

    /// The index of the input.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// The value `jet::sig_all_hash()` returns for the input, as lowercase hex.
    #[wasm_bindgen(getter, js_name = sighashAll)]
    #[must_use]
    pub fn sighash_all(&self) -> String {
        self.sighash_all.clone()
    }
}
