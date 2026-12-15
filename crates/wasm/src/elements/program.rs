use smplx_sdk::target::Elements;

use wasm_bindgen::prelude::*;

use crate::program::GenericProgram;

use super::network::network_from_str;

/// A compiled `SimplicityHL` program on Elements.
#[wasm_bindgen(js_namespace = elements)]
pub struct Program {
    inner: GenericProgram<Elements>,
}

#[wasm_bindgen(js_namespace = elements)]
impl Program {
    /// Creates a program from `SimplicityHL` source text delivered at runtime.
    ///
    /// `argumentsJson` carries the program's compile-time parameters.
    ///
    /// Shape: `{"NAME": {"value": "0x…", "type": "Pubkey"}}`.
    /// Pass `None` for a program that declares no parameters.
    ///
    /// `extraLeavesJson` is a JSON array of hex strings, each an encoded taproot
    /// leaf payload appended to the tree in declaration order.
    ///
    /// # Errors
    /// Returns an error if the arguments are not valid `SimplicityHL` argument JSON, or if the
    /// extra leaves are not a JSON array of 32-byte hex strings.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn new(
        source: &str,
        arguments_json: Option<String>,
        extra_leaves_json: Option<String>,
        include_debug_symbols: Option<bool>,
    ) -> Result<Program, JsError> {
        Ok(Self {
            inner: GenericProgram::new(
                source,
                arguments_json.as_deref(),
                extra_leaves_json.as_deref(),
                include_debug_symbols,
            )?,
        })
    }

    /// Compiles the program and returns its Commitment Merkle Root as lowercase hex.
    ///
    /// # Errors
    /// Returns an error if the source fails to compile.
    #[wasm_bindgen(js_name = cmr)]
    pub fn cmr(&self) -> Result<String, JsError> {
        self.inner.cmr()
    }

    /// Compiles the program and returns the tapleaf hash of its Simplicity script, as hex.
    ///
    /// # Errors
    /// Returns an error if the source fails to compile.
    #[wasm_bindgen(js_name = tapleafHash)]
    pub fn tapleaf_hash(&self) -> Result<String, JsError> {
        self.inner.tapleaf_hash()
    }

    /// Compiles the program and returns the `scriptPubKey` its funds are locked with, as hex.
    ///
    /// # Errors
    /// Returns an error if the network name is unknown or the source fails to compile.
    #[wasm_bindgen(js_name = scriptPubkey)]
    pub fn script_pubkey(&self, network: &str) -> Result<String, JsError> {
        self.inner.script_pubkey(&network_from_str(network)?)
    }

    /// Compiles the program and returns its `scriptPubKey` hash.
    ///
    /// # Errors
    /// Returns an error if the network name is unknown or the source fails to compile.
    #[wasm_bindgen(js_name = scriptHash)]
    pub fn script_hash(&self, network: &str) -> Result<String, JsError> {
        self.inner.script_hash(&network_from_str(network)?)
    }

    /// Compiles the program and returns the taproot address its funds would sit at.
    ///
    /// # Errors
    /// Returns an error if the network name is unknown or the source fails to compile.
    #[wasm_bindgen(js_name = trAddress)]
    pub fn tr_address(&self, network: &str) -> Result<String, JsError> {
        self.inner.tr_address(&network_from_str(network)?)
    }

    /// The parameters and witnesses a program source declares, as JSON of name to type.
    ///
    /// Shape: `{"parameters": {"NAME": "u64"}, "witnesses": {"PATH": "Either<(), ()>"}}`.
    /// Each type reads back as the `type` of argument and witness JSON.
    ///
    /// # Errors
    /// Returns an error if the source does not parse or does not type-check against the
    /// Elements jets.
    #[wasm_bindgen(js_name = abi)]
    pub fn abi(source: &str) -> Result<String, JsError> {
        GenericProgram::<Elements>::abi(source)
    }
}

#[cfg(test)]
mod tests {
    use super::Program;

    const TRIVIAL: &str = "fn main() { }";

    #[test]
    fn state_leaf_changes_the_address_but_not_the_cmr() {
        let leaf = "00".repeat(32);
        let other = format!("{}01", "00".repeat(31));

        let plain = Program::new(TRIVIAL, None, None, None).expect("a program that compiles");
        let stateful = Program::new(TRIVIAL, None, Some(format!("[\"{leaf}\"]")), None).expect("a program with state");
        let moved = Program::new(TRIVIAL, None, Some(format!("[\"{other}\"]")), None).expect("a program with state");

        let network = "liquidtestnet";

        assert_ne!(
            plain.tr_address(network).unwrap(),
            stateful.tr_address(network).unwrap()
        );
        assert_ne!(
            stateful.tr_address(network).unwrap(),
            moved.tr_address(network).unwrap()
        );
        // The program is the same, only the address changes.
        assert_eq!(stateful.cmr().unwrap(), moved.cmr().unwrap());
        assert_eq!(stateful.tapleaf_hash().unwrap(), moved.tapleaf_hash().unwrap());
    }
}
