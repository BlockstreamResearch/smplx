use std::collections::HashMap;

use simplicityhl::WitnessValues;

use smplx_sdk::target::Target;
use smplx_sdk::transaction::FinalTransaction;
use smplx_sdk::wallet::Wallet;

use super::outcome::{Outcome, SetupError};

/// A transaction signed by one wallet, ready to run its program inputs.
pub(crate) struct SignedTransaction<'a, T: Target> {
    transaction: &'a FinalTransaction<T>,
    network: &'a T::Network,
    pst: T::Pst,
    witnesses: HashMap<usize, WitnessValues>,
}

impl<'a, T: Target> SignedTransaction<'a, T> {
    /// # Errors
    /// Returns [`SetupError::Signing`] when `wallet` cannot sign `transaction`.
    pub(crate) fn new(wallet: &'a Wallet<T>, transaction: &'a FinalTransaction<T>) -> Result<Self, SetupError> {
        let (pst, witnesses) = wallet
            .sign_witnesses(transaction)
            .map_err(|error| SetupError::Signing(error.to_string()))?;

        Ok(Self {
            transaction,
            network: wallet.get_network(),
            pst,
            witnesses,
        })
    }

    /// Runs the program of input `index`.
    ///
    /// # Errors
    /// Returns a [`SetupError`] when the failure comes from the test setup rather than the program.
    ///
    /// # Panics
    /// Panics when input `index` runs no program.
    pub(crate) fn run(&self, index: usize) -> Result<Outcome, SetupError> {
        let program = &self.transaction.inputs()[index]
            .program_input
            .as_ref()
            .expect("the input runs a program")
            .program;

        Outcome::classify(program.finalize(&self.pst, &self.witnesses[&index], index, self.network))
    }

    /// Runs every program input, in order.
    ///
    /// # Errors
    /// Returns a [`SetupError`] when a failure comes from the test setup rather than a program.
    pub(crate) fn run_all(&self) -> Result<Vec<(usize, Outcome)>, SetupError> {
        self.program_inputs()
            .map(|index| Ok((index, self.run(index)?)))
            .collect()
    }

    /// Whether every program input accepts, stopping at the first that rejects.
    ///
    /// # Errors
    /// Returns a [`SetupError`] when a failure comes from the test setup rather than a program.
    pub(crate) fn accepts_all(&self) -> Result<bool, SetupError> {
        for index in self.program_inputs() {
            if !self.run(index)?.is_accepted() {
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn program_inputs(&self) -> impl Iterator<Item = usize> + '_ {
        self.transaction
            .inputs()
            .iter()
            .enumerate()
            .filter_map(|(index, input)| input.program_input.as_ref().map(|_| index))
    }
}
