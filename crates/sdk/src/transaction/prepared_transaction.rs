use std::collections::{BTreeMap, HashMap, HashSet};

use simplicityhl::{WitnessNameToValueMap, WitnessValues};

use crate::program::ProgramError;
use crate::target::Target;
use crate::wallet::WalletError;

use super::core::DraftTransaction;

/// A transaction whose `sighash_all`s are final, waiting for the caller to set each
/// [`ExternalWitness`](super::ExternalWitness).
///
/// A `prepare*` method of [`Wallet`](crate::wallet::Wallet) makes one: the inputs, the outputs and
/// the fee are final, the transaction is blinded on Elements, the native inputs are signed and
/// every other program input is finalized. Read each external input's `sighash_all` with
/// [`PreparedTransaction::external_inputs`], set its witness with
/// [`PreparedTransaction::set_witness`], then call
/// [`Wallet::finalize_prepared`](crate::wallet::Wallet::finalize_prepared).
#[derive(Clone, Debug)]
pub struct PreparedTransaction<T: Target> {
    pub(crate) dt: DraftTransaction<T>,
    pub(crate) pst: T::Pst,
    sighashes: BTreeMap<usize, [u8; 32]>,
    set_witnesses: HashSet<usize>,
    fee: u64,
}

impl<T: Target> PreparedTransaction<T> {
    pub(crate) fn new(dt: DraftTransaction<T>, pst: T::Pst, sighashes: BTreeMap<usize, [u8; 32]>, fee: u64) -> Self {
        Self {
            dt,
            pst,
            sighashes,
            set_witnesses: HashSet::new(),
            fee,
        }
    }

    /// The index and the `sighash_all` of each external input, in input order. `sighash_all` is
    /// the value `jet::sig_all_hash()` returns for the input: it covers every input and output,
    /// the fee output too, and no witnesses.
    #[must_use]
    pub fn external_inputs(&self) -> Vec<(usize, [u8; 32])> {
        self.sighashes
            .iter()
            .map(|(index, sighash)| (*index, *sighash))
            .collect()
    }

    /// The fee [`Wallet::finalize_prepared`](crate::wallet::Wallet::finalize_prepared) returns.
    #[must_use]
    pub const fn fee(&self) -> u64 {
        self.fee
    }

    /// The PST the external inputs' `sighash_all`s commit to, with every other input finalized.
    /// Its inputs carry the outputs they spend, so a signer can recompute a `sighash_all` and
    /// check what it signs.
    #[must_use]
    pub const fn pst(&self) -> &T::Pst {
        &self.pst
    }

    /// Sets the fields of `witness` in the witness of external input `input_index`, keeping the
    /// other fields. Can be called again, for example to fix a field the program rejects.
    ///
    /// # Errors
    /// - `WalletError::NotExternalInput` if the input has no external witness.
    /// - `ProgramError::WitnessSatisfaction` if the program doesn't declare a field, or a value
    ///   isn't of the declared type. The witness is left unchanged.
    pub fn set_witness(&mut self, input_index: usize, witness: impl Into<WitnessValues>) -> Result<(), WalletError> {
        let witness = witness.into();
        let program_input = self
            .dt
            .inputs_mut()
            .get_mut(input_index)
            .and_then(|input| input.program_input.as_mut())
            .filter(|program_input| program_input.external_witness.is_some())
            .ok_or(WalletError::NotExternalInput(input_index))?;
        let witness_types = program_input.program.get_witness_types()?;

        for (name, value) in witness.iter() {
            let Some(declared) = witness_types.get(name) else {
                return Err(ProgramError::WitnessSatisfaction(format!("Witness `{name}` is not declared")).into());
            };

            if value.ty() != declared {
                return Err(ProgramError::WitnessSatisfaction(format!(
                    "Witness `{name}` is declared as {declared}, not {}",
                    value.ty()
                ))
                .into());
            }
        }

        let mut merged: HashMap<_, _> = program_input
            .witness
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();

        merged.extend(witness.iter().map(|(name, value)| (name.clone(), value.clone())));
        program_input.witness = WitnessValues::from_map(merged);
        self.set_witnesses.insert(input_index);

        Ok(())
    }

    /// Whether [`PreparedTransaction::set_witness`] was called on input `input_index`.
    pub(crate) fn is_witness_set(&self, input_index: usize) -> bool {
        self.set_witnesses.contains(&input_index)
    }
}
