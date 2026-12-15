use simplicityhl::num::U256;
use simplicityhl::{Arguments, ResolvedType, TemplateProgramWitness};

use crate::target::Target;

use super::core::Program;

/// Static description of a program's inputs and integer literals. Implemented by `include_simf!()`.
///
/// The fuzz engine uses it to generate arguments and witnesses for a program it knows only by
/// type.
pub trait ProgramSchema {
    /// Generated arguments struct.
    type Arguments;

    /// Generated witness struct.
    type Witness;

    /// Parameter names and types.
    fn argument_types() -> Vec<(TemplateProgramWitness, ResolvedType)>;

    /// Witness names and types.
    fn witness_types() -> Vec<(TemplateProgramWitness, ResolvedType)>;

    /// The integer literals in the source, sorted and without duplicates.
    fn literals() -> Vec<U256>;
}

/// Creates a program of type `P` from arguments, for code that knows the program only by type,
/// such as the fuzz engine. Implemented by `include_simf!()`.
pub trait ProgramFactory<T: Target, P: AsRef<Program<T>> + Sized> {
    /// Instantiates a program with the given arguments.
    fn instantiate_program(args: impl Into<Arguments>) -> Box<P>;
}
