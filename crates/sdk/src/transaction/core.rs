use std::collections::HashSet;

use crate::target::Target;

use super::error::{DraftTransactionError, PartialInputError};
use super::hooks::{PartialInputHooks, PartialOutputHooks};
use super::program_input::ProgramInput;
use super::required_signature::{NativeSignature, ProgramSignature, RequiredSignature};
use super::traits::PartialInputTrait;

/// Weight units per virtual byte.
const WITNESS_SCALE_FACTOR: usize = 4;

/// One input of a [`DraftTransaction`]: the output it spends, and optionally the program that
/// locks that output and an asset issuance, together with the signature the wallet adds.
///
/// [`DraftTransaction::inputs`] returns these. All fields are public, so they can be changed
/// through [`DraftTransaction::inputs_mut`].
#[derive(Clone, Debug)]
pub struct DraftInput<T: Target> {
    /// The output this input spends.
    pub partial_input: T::PartialInput,
    /// The program that locks the spent output and its witness, for a program input.
    pub program_input: Option<ProgramInput<T>>,
    /// The asset this input issues or reissues, if any.
    pub issuance_input: Option<T::IssuanceInput>,
    /// The signature the wallet adds to this input.
    pub required_sig: RequiredSignature,
}

impl<T: Target> DraftInput<T> {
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
/// Build one with [`DraftTransaction::new`] and the `add_*` methods, then hand it to a
/// [`Wallet`](crate::wallet::Wallet). The wallet can add its own inputs to pay the fee, appends a
/// change output unless the change is too small to keep, then signs and runs every program input.
/// On Elements it also appends a fee output after the change and blinds the transaction. On
/// Bitcoin the fee is what the inputs bring in beyond the outputs. Inputs and outputs keep the
/// order in which they were added, and anything the wallet adds comes after them.
///
/// On Elements the policy-asset amounts are what pay the fee. Every other asset must already
/// balance: add an output for every non-policy asset the inputs bring.
#[derive(Clone, Debug)]
pub struct DraftTransaction<T: Target> {
    pub(super) inputs: Vec<DraftInput<T>>,
    pub(super) outputs: Vec<T::PartialOutput>,
    pub(super) change: Option<T::ChangeOutput>,
    pub(super) sequence: Option<T::Sequence>,
    pub(super) locktime: T::LockTime,
}

impl<T: Target> Default for DraftTransaction<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Target> DraftTransaction<T> {
    /// Creates an empty transaction with no change target, no transaction-wide sequence, and a
    /// zero locktime.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inputs: Vec::new(),
            outputs: Vec::new(),
            change: None,
            sequence: None,
            locktime: T::ZERO_LOCKTIME,
        }
    }

    /// Sets the sequence of every input that doesn't set its own, such as with
    /// [`elements::PartialInput::with_sequence`](crate::elements::PartialInput::with_sequence).
    pub fn set_sequence(&mut self, sequence: T::Sequence) {
        self.sequence = Some(sequence);
    }

    /// The sequence of the inputs that don't set their own.
    ///
    /// This is the value given to [`DraftTransaction::set_sequence`]. Without one, it is
    /// `Sequence::ENABLE_LOCKTIME_NO_RBF` under a non-zero locktime, so that the locktime is
    /// enforced, and `Sequence::MAX` otherwise.
    #[must_use]
    pub fn sequence(&self) -> T::Sequence {
        self.sequence.unwrap_or(if self.locktime == T::ZERO_LOCKTIME {
            T::FINAL_SEQUENCE
        } else {
            T::LOCKTIME_SEQUENCE
        })
    }

    /// Sets the transaction's locktime.
    ///
    /// A non-zero locktime also makes [`DraftTransaction::sequence`] default to
    /// `Sequence::ENABLE_LOCKTIME_NO_RBF`, because nodes ignore the locktime of a transaction whose
    /// inputs all have the final sequence.
    pub fn set_locktime(&mut self, locktime: T::LockTime) {
        self.locktime = locktime;
    }

    /// The transaction's locktime, as given to [`DraftTransaction::set_locktime`].
    #[must_use]
    pub fn locktime(&self) -> T::LockTime {
        self.locktime
    }

    /// Sets where the wallet sends this transaction's change.
    ///
    /// Without a change target, change goes to the wallet's own address. On Elements that change
    /// is blinded with the wallet's blinding key, and an explicit target works only if the
    /// transaction has another blinded output or doesn't spend any confidential input.
    pub fn add_change(&mut self, change: T::ChangeOutput) {
        self.change = Some(change);
    }

    /// Drops the change target, returning to the wallet's own address.
    pub fn remove_change(&mut self) {
        self.change = None;
    }

    /// Adds an input that spends an output not locked by a Simplicity program, such as a wallet
    /// UTXO.
    ///
    /// With `Some(NativeSignature::Ecdsa)`, the wallet signs it as a P2WPKH input with the key at
    /// the input's derivation path. With `None`, the wallet leaves it unsigned, for its owner to
    /// sign.
    pub fn add_input(&mut self, partial_input: T::PartialInput, signature: Option<NativeSignature>) {
        self.inputs.push(DraftInput::new(partial_input, signature.into()));
    }

    /// Adds an input that spends an output locked by a Simplicity program.
    ///
    /// With `Some(signature)`, the wallet signs the input and puts the signature into the witness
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
            .push(DraftInput::new(partial_input, signature.into()).with_program(program_input));
    }

    /// Removes the input at `index`, `None` when there is none.
    pub fn remove_input(&mut self, index: usize) -> Option<DraftInput<T>> {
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

    /// The change target set with [`DraftTransaction::add_change`], if any.
    #[must_use]
    pub fn change(&self) -> Option<&T::ChangeOutput> {
        self.change.as_ref()
    }

    /// The change target set with [`DraftTransaction::add_change`], if any, for changing the target
    /// in place.
    #[must_use]
    pub fn change_mut(&mut self) -> Option<&mut T::ChangeOutput> {
        self.change.as_mut()
    }

    /// The inputs, in the order they were added.
    #[must_use]
    pub fn inputs(&self) -> &[DraftInput<T>] {
        &self.inputs
    }

    /// The inputs, for changing them in place.
    pub fn inputs_mut(&mut self) -> &mut [DraftInput<T>] {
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

    /// What the inputs bring in to pay the fee, minus what the outputs take from the same amount:
    /// what remains for the fee and change.
    ///
    /// On Elements only `network`'s policy asset counts, and amounts an input issues don't. On
    /// Bitcoin every amount counts.
    ///
    /// # Errors
    /// Returns [`DraftTransactionError::MissingInputSecrets`] if an input's asset or
    /// amount is unknown and no unblinding secrets are available.
    /// Returns [`DraftTransactionError::AmountOverflow`] if the delta doesn't fit `i64`.
    pub fn calculate_fee_delta(&self, network: &T::Network) -> Result<i64, DraftTransactionError> {
        let mut delta: i128 = 0;

        for (input_index, input) in self.inputs.iter().enumerate() {
            let amount = input
                .partial_input
                .fee_amount(network)
                .ok_or(DraftTransactionError::MissingInputSecrets { input_index })?;

            delta += i128::from(amount);
        }

        for output in &self.outputs {
            delta -= i128::from(output.fee_amount(network));
        }

        i64::try_from(delta).map_err(|_| DraftTransactionError::AmountOverflow)
    }

    /// Whether the inputs pay for the outputs.
    ///
    /// On Elements, every asset must balance exactly. Issued and reissued amounts count as
    /// inputs, so a newly created asset is balanced against its declared `issuance_amount` and
    /// `inflation_amount`. Zero-value `OP_RETURN` outputs are skipped. An output paying an asset
    /// that no input brings in makes the transaction unbalanced. The fee is an output, so a
    /// transaction is balanced only once its fee output is present.
    ///
    /// On Bitcoin, the outputs must not exceed the inputs. The rest is the fee.
    ///
    /// # Errors
    /// Returns [`DraftTransactionError::MissingInputSecrets`] if an input's asset or
    /// amount is unknown and no unblinding secrets are available.
    pub fn is_balanced(&self) -> Result<bool, DraftTransactionError> {
        T::is_balanced(self)
    }

    /// Checks that no two inputs spend the same outpoint.
    ///
    /// # Errors
    /// Returns [`DraftTransactionError::DuplicateInput`] with the index of the first input that
    /// spends an outpoint an earlier input spends.
    pub fn check_unique_inputs(&self) -> Result<(), DraftTransactionError> {
        let mut seen = HashSet::new();

        match self
            .inputs
            .iter()
            .position(|input| !seen.insert(input.partial_input.outpoint()))
        {
            Some(input_index) => Err(DraftTransactionError::DuplicateInput { input_index }),
            None => Ok(()),
        }
    }

    /// The unsigned PST, blinded on Elements.
    ///
    /// # Errors
    /// Returns a [`DraftTransactionError`] when the transaction can't be extracted.
    pub fn extract_pst(&self) -> Result<T::Pst, DraftTransactionError> {
        T::extract_pst(self)
    }

    /// Checks that the asset and amount of each input are known.
    pub(crate) fn check_inputs(&self) -> Result<(), PartialInputError> {
        T::check_inputs(self)
    }

    /// Appends the fee output, paying `amount`, on targets that have one.
    pub(crate) fn add_fee_output(&mut self, amount: u64, network: &T::Network) {
        T::add_fee_output(self, amount, network);
    }

    /// Sets the amount of the fee output, on targets that have one.
    pub(crate) fn set_fee(&mut self, fee: u64) {
        T::set_fee(self, fee);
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

    /// Whether any program input has a witness that isn't external.
    pub(crate) fn runs_programs(&self) -> bool {
        self.inputs
            .iter()
            .filter_map(|input| input.program_input.as_ref())
            .any(|program_input| program_input.external_witness.is_none())
    }
}
