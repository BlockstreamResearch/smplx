use crate::target::Target;

use super::program_input::ProgramInput;
use super::required_signature::{NativeSignature, ProgramSignature, RequiredSignature};

/// Weight units per virtual byte.
const WITNESS_SCALE_FACTOR: usize = 4;

/// One input of a [`FinalTransaction`]: the output it spends, and optionally the program that
/// locks that output and an asset issuance, together with the signature the signer adds.
///
/// [`FinalTransaction::inputs`] returns these. All fields are public, so they can be changed
/// through [`FinalTransaction::inputs_mut`].
#[derive(Clone, Debug)]
pub struct FinalInput<T: Target> {
    /// The output this input spends.
    pub partial_input: T::PartialInput,
    /// The program that locks the spent output and its witness, for a program input.
    pub program_input: Option<ProgramInput<T>>,
    /// The asset this input issues or reissues, if any.
    pub issuance_input: Option<T::IssuanceInput>,
    /// The signature the signer adds to this input.
    pub required_sig: RequiredSignature,
}

impl<T: Target> FinalInput<T> {
    /// Creates an input without a program or an issuance.
    #[must_use]
    pub fn new(partial_input: T::PartialInput, required_sig: RequiredSignature) -> Self {
        Self {
            partial_input,
            required_sig,
            program_input: None,
            issuance_input: None,
        }
    }

    /// Sets the program that locks the spent output.
    #[must_use]
    pub fn with_program(mut self, program_input: ProgramInput<T>) -> Self {
        self.program_input = Some(program_input);

        self
    }
}

/// A transaction under construction: inputs, outputs, an optional change target, and the
/// transaction-wide sequence and locktime.
///
/// Build one with [`FinalTransaction::new`] and the `add_*` methods, then hand it to a
/// [`Signer`](crate::signer::Signer). The signer can add wallet inputs to pay the fee, appends a
/// fee output and, unless the change is too small to keep, a change output before it, then
/// blinds, signs, and runs every program input. Inputs and outputs keep the order in which they
/// were added, and anything the signer adds comes after them.
///
/// The policy-asset amounts are what pay the fee. Every other asset must already balance: add an
/// output for every non-policy asset the inputs bring in.
#[derive(Clone, Debug)]
pub struct FinalTransaction<T: Target> {
    pub(super) inputs: Vec<FinalInput<T>>,
    pub(super) outputs: Vec<T::PartialOutput>,
    pub(super) change: Option<T::ChangeOutput>,
    pub(super) sequence: Option<T::Sequence>,
    pub(super) locktime: T::LockTime,
}

impl<T: Target> FinalTransaction<T> {
    /// Sets the sequence of every input that doesn't set its own with
    /// [`elements::PartialInput::with_sequence`](crate::elements::PartialInput::with_sequence).
    pub fn set_sequence(&mut self, sequence: T::Sequence) {
        self.sequence = Some(sequence);
    }

    /// Sets the locktime of every input that doesn't set its own with
    /// [`elements::PartialInput::with_locktime`](crate::elements::PartialInput::with_locktime).
    ///
    /// A non-zero locktime also makes [`FinalTransaction::sequence`] default to
    /// `Sequence::ENABLE_LOCKTIME_NO_RBF`, because nodes ignore the locktime of a transaction whose
    /// inputs all have the final sequence.
    pub fn set_locktime(&mut self, locktime: T::LockTime) {
        self.locktime = locktime;
    }

    /// The locktime of the inputs that don't set their own, as given to
    /// [`FinalTransaction::set_locktime`].
    #[must_use]
    pub fn locktime(&self) -> T::LockTime {
        self.locktime
    }

    /// Sets where the signer sends this transaction's change.
    ///
    /// Without a change target, change goes to the signer's own address, blinded with the
    /// signer's blinding key. An explicit target works only if the transaction has another
    /// blinded output or doesn't spend any confidential input.
    pub fn add_change(&mut self, change: T::ChangeOutput) {
        self.change = Some(change);
    }

    /// Drops the change target, returning to the signer's own address.
    pub fn remove_change(&mut self) {
        self.change = None;
    }

    /// Adds an input that spends an output not locked by a Simplicity program, such as a wallet
    /// UTXO.
    ///
    /// With `Some(NativeSignature::Ecdsa)`, the signer signs it as a P2WPKH input with the key at
    /// the input's derivation path. With `None`, the signer leaves it unsigned, for its owner to
    /// sign.
    pub fn add_input(&mut self, partial_input: T::PartialInput, signature: Option<NativeSignature>) {
        self.inputs.push(FinalInput::new(partial_input, signature.into()));
    }

    /// Adds an input that spends an output locked by a Simplicity program.
    ///
    /// With `Some(signature)`, the signer signs the input and puts the signature into the witness
    /// field that `signature` names. It replaces the field's value supplied in `program_input`,
    /// or only the value at the end of the path given to [`ProgramSignature::at_path`]. With
    /// `None`, the witness is used as supplied.
    pub fn add_program_input(
        &mut self,
        partial_input: T::PartialInput,
        program_input: ProgramInput<T>,
        signature: Option<ProgramSignature>,
    ) {
        self.inputs
            .push(FinalInput::new(partial_input, signature.into()).with_program(program_input));
    }

    /// Removes the input at `index`, `None` when there is none.
    pub fn remove_input(&mut self, index: usize) -> Option<FinalInput<T>> {
        (index < self.inputs.len()).then(|| self.inputs.remove(index))
    }

    /// Appends an output.
    pub fn add_output(&mut self, partial_output: T::PartialOutput) {
        self.outputs.push(partial_output);
    }

    /// Removes the output at `index`, `None` when there is none.
    pub fn remove_output(&mut self, index: usize) -> Option<T::PartialOutput> {
        (index < self.outputs.len()).then(|| self.outputs.remove(index))
    }

    /// The change target set with [`FinalTransaction::add_change`], if any.
    #[must_use]
    pub fn change(&self) -> Option<&T::ChangeOutput> {
        self.change.as_ref()
    }

    /// The change target set with [`FinalTransaction::add_change`], if any, for changing the target
    /// in place.
    #[must_use]
    pub fn change_mut(&mut self) -> Option<&mut T::ChangeOutput> {
        self.change.as_mut()
    }

    /// The inputs, in the order they were added.
    #[must_use]
    pub fn inputs(&self) -> &[FinalInput<T>] {
        &self.inputs
    }

    /// The inputs, for changing them in place.
    pub fn inputs_mut(&mut self) -> &mut [FinalInput<T>] {
        &mut self.inputs
    }

    /// The outputs, in the order they were added.
    #[must_use]
    pub fn outputs(&self) -> &[T::PartialOutput] {
        &self.outputs
    }

    /// The outputs, for changing them in place.
    pub fn outputs_mut(&mut self) -> &mut [T::PartialOutput] {
        &mut self.outputs
    }

    /// The number of inputs.
    #[must_use]
    pub fn n_inputs(&self) -> usize {
        self.inputs.len()
    }

    /// The number of outputs.
    #[must_use]
    pub fn n_outputs(&self) -> usize {
        self.outputs.len()
    }

    /// The fee in satoshis for `weight` at `fee_rate` sats/kvb, both rounded up.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub(crate) fn calculate_fee(weight: usize, fee_rate: f32) -> u64 {
        let vsize = weight.div_ceil(WITNESS_SCALE_FACTOR);

        (vsize as f32 * fee_rate / 1000.0).ceil() as u64
    }
}
