use smplx_sdk::elements::Elements;

use smplx_sdk::transaction::PartialInputTrait;

use crate::fuzz::case::FuzzCase;

impl FuzzCase<'_, Elements> {
    /// The asset of input `index`, explicit or unblinded.
    ///
    /// # Panics
    /// Panics when the transaction has no input `index` or the input is confidential without secrets.
    pub fn input_asset(&self, index: usize) -> [u8; 32] {
        self.transaction().inputs()[index]
            .partial_input
            .asset()
            .expect("the input is confidential without unblinding secrets")
    }

    /// The asset of output `index`.
    ///
    /// # Panics
    /// Panics when the transaction has no output `index`.
    pub fn output_asset(&self, index: usize) -> [u8; 32] {
        self.transaction().outputs()[index].asset.to_byte_array()
    }
}
