use std::collections::HashMap;
use std::fmt::{Debug, Formatter};
use std::sync::Arc;

use simplicityhl::value::ValueConstructible;
use simplicityhl::{TemplateProgramWitness, Value, WitnessNameToValueMap, WitnessValues};

use crate::program::ProgramTrait;
use crate::target::Target;

use super::error::{ProgramInputError, WitnessWrappingError};
use super::external_witness::ExternalWitness;
use super::required_signature::ProgramSignature;
use super::witness_injector::WitnessInjector;

/// The Simplicity program that locks an input's spent output, and the witness that satisfies the
/// program.
#[derive(Clone)]
pub struct ProgramInput<T: Target> {
    /// The program. Its address must be the spent output's script.
    pub program: Box<dyn ProgramTrait<T>>,
    /// The witness. A field that a [`ProgramSignature`] names holds a
    /// placeholder, which the wallet replaces with the signature.
    pub witness: WitnessValues,
    /// Set when the caller completes the witness once every `sighash_all` is final.
    pub external_witness: Option<ExternalWitness>,
}

impl<T: Target> Debug for ProgramInput<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProgramInput")
            .field("witness", &self.witness)
            .field("external_witness", &self.external_witness)
            .finish_non_exhaustive()
    }
}

impl<T: Target> ProgramInput<T> {
    /// Pairs a program with its witness.
    #[must_use]
    pub fn new(program: Box<dyn ProgramTrait<T>>, witness: impl Into<WitnessValues>) -> Self {
        Self {
            program,
            witness: witness.into(),
            external_witness: None,
        }
    }

    /// Leaves the witness for the caller to complete once every `sighash_all` is final,
    /// with a final stack of at most `max_stack_bytes`, as [`ExternalWitness::new`] describes.
    ///
    /// Fee estimates don't run the program. They count its witness stack as `max_stack_bytes`.
    #[must_use]
    pub fn with_external_witness(mut self, max_stack_bytes: usize) -> Self {
        self.external_witness = Some(ExternalWitness::new(max_stack_bytes));

        self
    }

    /// The witness with `signature` put where `program_signature` says.
    ///
    /// # Errors
    /// For a signature with a path, returns `ProgramInputError::Program` if the program doesn't
    /// compile, and `ProgramInputError::Injection` if the program or the witness has no field the
    /// signature names, or the path doesn't fit the field.
    pub(crate) fn signed_witness(
        &self,
        program_signature: &ProgramSignature,
        signature: [u8; 64],
    ) -> Result<WitnessValues, ProgramInputError> {
        let witness_name = TemplateProgramWitness::witness_from_str(program_signature.name());
        let sig_path = program_signature.path();

        // Inject the signature into the witness field directly if the path is not provided
        let sig_val = if sig_path.is_empty() {
            Value::byte_array(signature)
        } else {
            let witness_types = self.program.get_witness_types()?;
            let witness_type = witness_types
                .get(&witness_name)
                .ok_or(WitnessWrappingError::WitnessFieldNotFound(
                    program_signature.name().to_string(),
                ))?;
            let local_witness = self
                .witness
                .get(&witness_name)
                .ok_or_else(|| WitnessWrappingError::WitnessFieldNotFound(program_signature.name().to_string()))?;

            WitnessInjector::inject_value(
                &Arc::new(local_witness.clone()),
                witness_type,
                sig_path,
                Value::byte_array(signature),
            )?
        };

        let mut witness_values: HashMap<_, _> = self
            .witness
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();

        witness_values.insert(witness_name, sig_val);

        Ok(WitnessValues::from_map(witness_values))
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::Arguments;

    use crate::elements::Program;

    use super::*;

    #[test]
    fn signature_into_a_missing_witness_value_is_an_error() {
        let program = Program::new(
            "fn main() {
                match witness::PATH {
                    Left(signature: Signature) => {},
                    Right(unit: ()) => {},
                }
            }",
            Arguments::default(),
        );
        let input = ProgramInput::new(Box::new(program), WitnessValues::default());

        assert!(matches!(
            input.signed_witness(&ProgramSignature::new("PATH").at_path(["Left"]), [0; 64]),
            Err(ProgramInputError::Injection(WitnessWrappingError::WitnessFieldNotFound(name))) if name == "PATH"
        ));
    }
}
