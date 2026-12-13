use std::collections::BTreeMap;
use std::sync::Arc;

use simplicityhl::{Arguments, ResolvedType, TemplateAst, TemplateProgramWitness, UnstableFeatures};

use smplx_sdk::program::Program as SdkProgram;
use smplx_sdk::target::Target;
use smplx_sdk::transaction::ScriptTrait;

use serde::Serialize;

use wasm_bindgen::prelude::*;

/// A compiled `SimplicityHL` program on target `T`, behind the `Program` class of each target.
pub(crate) struct GenericProgram<T: Target> {
    pub(crate) program: SdkProgram<T>,
}

impl<T: Target> GenericProgram<T> {
    /// Creates a program from `SimplicityHL` source text. See the `Program` constructor of a
    /// target for the shape of the JSON.
    pub(crate) fn new(
        source: &str,
        arguments_json: Option<&str>,
        extra_leaves_json: Option<&str>,
        include_debug_symbols: Option<bool>,
    ) -> Result<Self, JsError> {
        let arguments = match arguments_json {
            Some(json) if !json.trim().is_empty() => serde_json::from_str::<Arguments>(json)
                .map_err(|e| JsError::new(&format!("Invalid program arguments: {e}")))?,
            _ => Arguments::default(),
        };

        let mut program = SdkProgram::new(Arc::<str>::from(source), arguments);

        if let Some(include) = include_debug_symbols {
            program = program.with_debug_symbols(include);
        }

        if let Some(json) = extra_leaves_json.filter(|json| !json.trim().is_empty()) {
            let leaves = Self::state_leaves(json).map_err(|e| JsError::new(&e))?;

            program = program.with_storage_capacity(leaves.len());

            for (index, leaf) in leaves.into_iter().enumerate() {
                program.set_storage_at(index, leaf);
            }
        }

        Ok(Self { program })
    }

    /// The parameters and witnesses `source` declares, as JSON of name to type.
    pub(crate) fn abi(source: &str) -> Result<String, JsError> {
        let abi = ProgramAbi::from_source::<T>(source).map_err(|e| JsError::new(&e))?;

        serde_json::to_string(&abi).map_err(|e| JsError::new(&format!("Cannot report the program's interface: {e}")))
    }

    pub(crate) fn cmr(&self) -> Result<String, JsError> {
        self.validate()?;

        Ok(hex::encode(self.program.get_cmr()))
    }

    pub(crate) fn tapleaf_hash(&self) -> Result<String, JsError> {
        self.validate()?;

        Ok(hex::encode(self.program.get_tapleaf_hash()))
    }

    pub(crate) fn script_pubkey(&self, network: &T::Network) -> Result<String, JsError> {
        self.validate()?;

        Ok(hex::encode(self.program.get_script_pubkey(network).as_bytes()))
    }

    pub(crate) fn script_hash(&self, network: &T::Network) -> Result<String, JsError> {
        self.validate()?;

        Ok(hex::encode(self.program.get_script_hash(network)))
    }

    pub(crate) fn tr_address(&self, network: &T::Network) -> Result<String, JsError> {
        self.validate()?;

        Ok(self.program.get_tr_address(network).to_string())
    }

    fn state_leaves(json: &str) -> Result<Vec<Vec<u8>>, String> {
        let declared: Vec<String> = serde_json::from_str(json).map_err(|e| format!("Invalid extra leaves: {e}"))?;

        if declared.len() > SdkProgram::<T>::MAX_STORAGE_SLOTS {
            return Err(format!(
                "A program holds at most {} extra leaves, and this one has {}",
                SdkProgram::<T>::MAX_STORAGE_SLOTS,
                declared.len()
            ));
        }
        let mut leaves = Vec::with_capacity(declared.len());

        for (index, leaf) in declared.iter().enumerate() {
            let bytes = hex::decode(leaf.strip_prefix("0x").unwrap_or(leaf))
                .map_err(|e| format!("Extra leaf {index} is not hex: {e}"))?;

            if bytes.len() != SdkProgram::<T>::STORAGE_SLOT_BYTES {
                return Err(format!(
                    "Extra leaf {index} is {} byte(s), and a leaf is {}. A program reads its state in \
                     {}-byte steps, so a leaf of any other width commits to something the program \
                     cannot read back.",
                    bytes.len(),
                    SdkProgram::<T>::STORAGE_SLOT_BYTES,
                    SdkProgram::<T>::STORAGE_SLOT_BYTES,
                ));
            }

            leaves.push(bytes);
        }

        Ok(leaves)
    }

    fn validate(&self) -> Result<(), JsError> {
        self.program
            .get_argument_types()
            .map(|_| ())
            .map_err(|e| JsError::new(&format!("Program does not compile: {e}")))
    }
}

/// The parameter and witness types of a program, each keyed by name.
#[derive(Serialize)]
struct ProgramAbi {
    parameters: BTreeMap<String, String>,
    witnesses: BTreeMap<String, String>,
}

impl ProgramAbi {
    /// The types `source` declares, with the jets of target `T`.
    fn from_source<T: Target>(source: &str) -> Result<Self, String> {
        let template =
            TemplateAst::new_with_unstable(Arc::<str>::from(source), &UnstableFeatures::all(), T::jet_hinter())
                .map_err(|e| format!("Program does not compile: {e}"))?;

        Ok(Self {
            parameters: Self::named(template.parameters().iter()),
            witnesses: Self::named(template.witness_types().iter()),
        })
    }

    fn named<'a>(
        declared: impl Iterator<Item = (&'a TemplateProgramWitness, &'a ResolvedType)>,
    ) -> BTreeMap<String, String> {
        declared
            .map(|(name, ty)| (name.as_ref().to_string(), ty.to_string()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::ast::ElementsJetHinter;
    use simplicityhl::{Arguments, CompiledProgram, WitnessValues};

    use smplx_sdk::target::{Bitcoin, Elements};

    use super::{GenericProgram, ProgramAbi};

    const SIGNED: &str = "fn main() {
        let key: Pubkey = param::KEY;
        let signature: Signature = witness::SIGNATURE;

        match witness::PATH {
            Left(unit: ()) => jet::bip_0340_verify((key, jet::sig_all_hash()), signature),
            Right(unit: ()) => {},
        }
    }";

    /// Reads the current asset, which only Elements has.
    const ELEMENTS_ONLY: &str = "fn main() {
        let asset: Option<Asset1> = jet::input_asset(0);
    }";

    fn abi(source: &str) -> serde_json::Value {
        serde_json::from_str(&GenericProgram::<Elements>::abi(source).expect("a program that compiles")).expect("JSON")
    }

    #[test]
    fn short_state_leaf_is_rejected() {
        let refused = GenericProgram::<Elements>::state_leaves("[\"00\"]").expect_err("a one byte leaf");

        assert!(refused.contains("is 1 byte(s), and a leaf is 32"), "{refused}");
    }

    #[test]
    fn non_hex_state_leaf_is_rejected() {
        assert!(GenericProgram::<Elements>::state_leaves("[\"nonsense\"]").is_err());
    }

    #[test]
    fn state_leaves_keep_their_order() {
        let read =
            GenericProgram::<Elements>::state_leaves(&format!("[\"{}\", \"0x{}\"]", "00".repeat(32), "11".repeat(32)))
                .expect("two full leaves");

        assert_eq!(read, vec![vec![0x00; 32], vec![0x11; 32]]);
    }

    #[test]
    fn abi_reports_parameters_and_witnesses() {
        let reported = abi(SIGNED);

        assert_eq!(reported["parameters"], serde_json::json!({"KEY": "u256"}));
        assert_eq!(
            reported["witnesses"],
            serde_json::json!({"PATH": "Either<(), ()>", "SIGNATURE": "[u8; 64]"})
        );
    }

    #[test]
    fn abi_types_read_back_as_argument_and_witness_types() {
        let reported = abi(SIGNED);
        let (parameters, witnesses) = (&reported["parameters"], &reported["witnesses"]);

        let arguments = serde_json::json!({
            "KEY": {"type": parameters["KEY"], "value": format!("0x{}", "00".repeat(32))},
        });
        let witness = serde_json::json!({
            "PATH": {"type": witnesses["PATH"], "value": "Right(())"},
            "SIGNATURE": {"type": witnesses["SIGNATURE"], "value": format!("0x{}", "00".repeat(64))},
        });

        let arguments: Arguments = serde_json::from_str(&arguments.to_string()).expect("arguments typed as reported");
        let witness: WitnessValues =
            serde_json::from_str(&witness.to_string()).expect("witness values typed as reported");

        CompiledProgram::new(SIGNED, arguments, false, Box::new(ElementsJetHinter))
            .expect("the program compiles")
            .satisfy(witness)
            .expect("the witness satisfies the program");
    }

    #[test]
    fn abi_of_a_program_that_does_not_parse_is_refused() {
        let refused = ProgramAbi::from_source::<Elements>("fn main(")
            .err()
            .expect("an unparsable program");

        assert!(refused.starts_with("Program does not compile"), "{refused}");
    }

    #[test]
    fn abi_checks_the_jets_of_the_target() {
        assert!(ProgramAbi::from_source::<Elements>(ELEMENTS_ONLY).is_ok());
        assert!(ProgramAbi::from_source::<Bitcoin>(ELEMENTS_ONLY).is_err());
    }
}
