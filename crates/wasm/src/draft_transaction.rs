use std::collections::HashMap;
use std::str::FromStr;

use simplicityhl::simplicity::bitcoin::absolute::LOCK_TIME_THRESHOLD;
use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::types::StructuralType;
use simplicityhl::value::StructuralValue;
use simplicityhl::{ResolvedType, TemplateProgramWitness, Value, WitnessNameToValueMap, WitnessValues};

use smplx_sdk::signer::Signer;
use smplx_sdk::target::Target;
use smplx_sdk::transaction::{
    DraftTransaction, ExternalWitness, LockTimeTrait, NativeSignature, PartialInputTrait, ProgramInput,
    ProgramSignature, ScriptTrait, SequenceTrait,
};

use wasm_bindgen::prelude::*;

use crate::program::GenericProgram;

/// A transaction on target `T` under construction, behind the `DraftTransaction` class of each
/// target.
pub(crate) struct GenericDraftTransaction<T: Target> {
    pub(crate) dt: DraftTransaction<T>,
}

impl<T: Target> GenericDraftTransaction<T> {
    pub(crate) fn new() -> Self {
        Self {
            dt: DraftTransaction::new(),
        }
    }

    pub(crate) fn set_locktime_height(&mut self, height: u32) -> Result<(), JsError> {
        if height >= LOCK_TIME_THRESHOLD {
            return Err(JsError::new(&format!(
                "A locktime height is below {LOCK_TIME_THRESHOLD}, got {height}"
            )));
        }

        self.dt.set_locktime(T::LockTime::from_consensus(height));

        Ok(())
    }

    pub(crate) fn set_locktime_time(&mut self, time: u32) -> Result<(), JsError> {
        if time < LOCK_TIME_THRESHOLD {
            return Err(JsError::new(&format!(
                "A locktime time is at least {LOCK_TIME_THRESHOLD}, got {time}"
            )));
        }

        self.dt.set_locktime(T::LockTime::from_consensus(time));

        Ok(())
    }

    pub(crate) fn set_sequence(&mut self, sequence: u32) {
        self.dt.set_sequence(T::Sequence::from_consensus(sequence));
    }

    pub(crate) fn set_input_sequence(&mut self, input_index: usize, sequence: u32) -> Result<(), JsError> {
        let input = self.partial_input_mut(input_index)?;

        *input = input.clone().with_sequence(T::Sequence::from_consensus(sequence));

        Ok(())
    }

    pub(crate) fn set_unused_witnesses(&mut self, input_index: usize, names: &[String]) -> Result<(), JsError> {
        let program_input = self
            .dt
            .inputs_mut()
            .get_mut(input_index)
            .and_then(|input| input.program_input.as_mut())
            .ok_or_else(|| JsError::new(&format!("Input {input_index} is not a program input.")))?;

        let types = program_input
            .program
            .get_witness_types()
            .map_err(|e| JsError::new(&format!("Program does not compile: {e}")))?;
        let mut values: HashMap<TemplateProgramWitness, Value> = program_input
            .witness
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();

        for name in names {
            let key = TemplateProgramWitness::witness_from_str(name.as_str());
            let ty = types
                .get(&key)
                .ok_or_else(|| JsError::new(&format!("The program declares no witness named {name}.")))?;

            values.insert(key, Self::zero_value(ty));
        }

        program_input.witness = WitnessValues::from_map(values);

        Ok(())
    }

    pub(crate) fn set_external_witness(&mut self, input_index: usize, max_stack_bytes: usize) -> Result<(), JsError> {
        if max_stack_bytes > ExternalWitness::MAX_STACK_BYTES {
            return Err(JsError::new(&format!(
                "The witness stack bound {max_stack_bytes} is above the {} bytes a standard transaction can hold.",
                ExternalWitness::MAX_STACK_BYTES
            )));
        }

        let program_input = self
            .dt
            .inputs_mut()
            .get_mut(input_index)
            .and_then(|input| input.program_input.as_mut())
            .ok_or_else(|| JsError::new(&format!("Input {input_index} is not a program input.")))?;

        program_input.external_witness = Some(ExternalWitness::new(max_stack_bytes));

        Ok(())
    }

    pub(crate) fn remove_change(&mut self) {
        self.dt.remove_change();
    }

    /// Adds `input`, signed by the wallet's key at `derivation_path`.
    pub(crate) fn add_input(&mut self, input: T::PartialInput, derivation_path: Option<&str>) -> Result<(), JsError> {
        let input = Self::with_derivation_path(input, derivation_path)?;

        self.dt.add_input(input, Some(NativeSignature::Ecdsa));

        Ok(())
    }

    /// Adds `input`, locked by the program `source`. See `addProgramInput` of a target for the
    /// arguments.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_program_input(
        &mut self,
        input: T::PartialInput,
        source: &str,
        arguments_json: Option<&str>,
        witness_json: Option<&str>,
        program_signature: Option<&str>,
        extra_leaves_json: Option<&str>,
        include_debug_symbols: Option<bool>,
        derivation_path: Option<&str>,
    ) -> Result<(), JsError> {
        let input = Self::with_derivation_path(input, derivation_path)?;
        let program_input = Self::program_input(
            source,
            arguments_json,
            witness_json,
            extra_leaves_json,
            include_debug_symbols,
        )?;

        self.dt
            .add_program_input(input, program_input, Self::program_signature(program_signature));

        Ok(())
    }

    pub(crate) fn remove_input(&mut self, input_index: usize) -> Result<(), JsError> {
        self.dt
            .remove_input(input_index)
            .map(|_| ())
            .ok_or_else(|| JsError::new(&format!("There is no input at index {input_index}.")))
    }

    pub(crate) fn remove_output(&mut self, output_index: usize) -> Result<(), JsError> {
        self.dt
            .remove_output(output_index)
            .map(|_| ())
            .ok_or_else(|| JsError::new(&format!("There is no output at index {output_index}.")))
    }

    pub(crate) fn input_count(&self) -> usize {
        self.dt.n_inputs()
    }

    pub(crate) fn output_count(&self) -> usize {
        self.dt.n_outputs()
    }

    /// The script `script_pubkey_hex` encodes, with `what` naming the script in the error.
    pub(crate) fn script(script_pubkey_hex: &str, what: &str) -> Result<T::Script, JsError> {
        hex::decode(script_pubkey_hex)
            .map(T::Script::from_bytes)
            .map_err(|e| JsError::new(&format!("Invalid {what}: {e}")))
    }

    /// `input` signed by the wallet's key at `derivation_path`, relative to the account path.
    pub(crate) fn with_derivation_path(
        input: T::PartialInput,
        derivation_path: Option<&str>,
    ) -> Result<T::PartialInput, JsError> {
        let Some(path) = derivation_path else {
            return Ok(input);
        };

        let path = Self::relative_path(path).map_err(|e| JsError::new(&format!("Invalid derivation path: {e}")))?;

        Ok(input.with_derivation_path(path))
    }

    pub(crate) fn program_input(
        source: &str,
        arguments_json: Option<&str>,
        witness_json: Option<&str>,
        extra_leaves_json: Option<&str>,
        include_debug_symbols: Option<bool>,
    ) -> Result<ProgramInput<T>, JsError> {
        let witness = Self::witness_values(witness_json)?;
        let program = GenericProgram::<T>::new(source, arguments_json, extra_leaves_json, include_debug_symbols)?;

        Ok(ProgramInput::new(Box::new(program.program), witness))
    }

    /// The witness values in `witness_json`, in `SimplicityHL` `.wit` shape. `None` or a blank
    /// string means none.
    pub(crate) fn witness_values(witness_json: Option<&str>) -> Result<WitnessValues, JsError> {
        match witness_json {
            Some(json) if !json.trim().is_empty() => serde_json::from_str::<WitnessValues>(json)
                .map_err(|e| JsError::new(&format!("Invalid witness values: {e}"))),
            _ => Ok(WitnessValues::default()),
        }
    }

    /// Which signature a program input needs: a witness name like `SIGNATURE`, or a witness path
    /// like `SIGNATURE.Left.Right.1` when the signature sits inside the field.
    ///
    /// `None` means no signature is required.
    pub(crate) fn program_signature(program_signature: Option<&str>) -> Option<ProgramSignature> {
        let mut segments = program_signature?
            .split('.')
            .map(str::trim)
            .filter(|part| !part.is_empty());

        Some(ProgramSignature::new(segments.next()?).at_path(segments))
    }

    pub(crate) fn partial_input_mut(&mut self, input_index: usize) -> Result<&mut T::PartialInput, JsError> {
        self.dt
            .inputs_mut()
            .get_mut(input_index)
            .map(|input| &mut input.partial_input)
            .ok_or_else(|| JsError::new(&format!("There is no input at index {input_index}.")))
    }

    fn relative_path(path: &str) -> Result<DerivationPath, String> {
        let path = DerivationPath::from_str(path).map_err(|e| e.to_string())?;

        Signer::<T>::check_derivation_path(&path).map_err(|e| e.to_string())?;

        Ok(path)
    }

    fn zero_value(ty: &ResolvedType) -> Value {
        let zero = simplicityhl::simplicity::Value::zero(StructuralType::from(ty).as_ref());

        Value::reconstruct(&StructuralValue::from(zero), ty).expect("a zero value has its own type")
    }
}

#[cfg(test)]
mod tests {
    use smplx_sdk::target::Elements;

    use super::GenericDraftTransaction;

    #[test]
    fn relative_path_is_parsed() {
        assert_eq!(
            GenericDraftTransaction::<Elements>::relative_path("0/7")
                .expect("a path")
                .to_string(),
            "0/7"
        );
        for path in ["not a path", "", "m", "m/7", "7", "0/7h", "m/84h/1h/0h/0/7"] {
            assert!(
                GenericDraftTransaction::<Elements>::relative_path(path).is_err(),
                "{path}"
            );
        }
    }
}
