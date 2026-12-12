use smplx_sdk::target::Target;
use smplx_sdk::transaction::{AddressTrait, FinalTransaction, PartialOutputTrait};
use smplx_sdk::wallet::Wallet;

use crate::execution::SetupError;
use crate::execution::SignedTransaction;

/// Checks that an accepted spend depends on the outputs it locks.
pub(crate) struct LockCheck<'a, T: Target> {
    wallet: &'a Wallet<T>,
    attacker: &'a Wallet<T>,
    transaction: &'a FinalTransaction<T>,
    locked_outputs: Vec<(usize, &'a str)>,
}

impl<'a, T: Target> LockCheck<'a, T> {
    /// `None` when no output is locked. Each locked output comes with the program it is locked to.
    pub(crate) fn new(
        wallet: &'a Wallet<T>,
        attacker: &'a Wallet<T>,
        transaction: &'a FinalTransaction<T>,
        locked_outputs: Vec<(usize, &'a str)>,
    ) -> Option<Self> {
        (!locked_outputs.is_empty()).then_some(Self {
            wallet,
            attacker,
            transaction,
            locked_outputs,
        })
    }

    /// The bypasses found, empty when every redirected output is rejected.
    ///
    /// # Errors
    /// Returns a [`SetupError`] when a variant cannot be signed or executed.
    pub(crate) fn run(&self) -> Result<Vec<String>, SetupError> {
        let attacker_script = self.attacker.get_address().script_pubkey();
        let mut bypasses = Vec::new();

        for &(index, name) in &self.locked_outputs {
            if self.accepts(&self.redirected(index, &attacker_script))? {
                bypasses.push(format!("output {index} (locked to `{name}`) can be redirected"));
            }
        }

        Ok(bypasses)
    }

    fn redirected(&self, index: usize, script: &T::Script) -> FinalTransaction<T> {
        let mut transaction = self.transaction.clone();
        *transaction.outputs_mut()[index].script_pubkey_mut() = script.clone();

        transaction
    }

    /// Signatures are redone, so a valid signature cannot hide a missing output check.
    fn accepts(&self, transaction: &FinalTransaction<T>) -> Result<bool, SetupError> {
        SignedTransaction::new(self.wallet, transaction)?.accepts_all()
    }
}
