use proptest::test_runner::TestRng;

use smplx_sdk::transaction::{DraftTransaction, PartialOutputTrait};

use crate::fuzz::target::FuzzTarget;

use super::{Mutator, UtxoMap};

/// Draws a target's mutation in `context`. `None` when the mutation doesn't apply, whatever `rng` gives.
#[doc(hidden)]
pub type TargetDraw<T, M> = fn(&DrawContext<'_, T>, &mut TestRng) -> Option<M>;

/// What a target's draw sees of the transaction being mutated.
#[doc(hidden)]
pub struct DrawContext<'a, T: FuzzTarget> {
    mutator: &'a Mutator<T>,
    transaction: &'a DraftTransaction<T>,
    map: &'a UtxoMap,
}

impl<'a, T: FuzzTarget> DrawContext<'a, T> {
    pub(crate) fn new(mutator: &'a Mutator<T>, transaction: &'a DraftTransaction<T>, map: &'a UtxoMap) -> Self {
        Self {
            mutator,
            transaction,
            map,
        }
    }

    /// The transaction being mutated.
    #[must_use]
    pub fn transaction(&self) -> &DraftTransaction<T> {
        self.transaction
    }

    /// The outputs the mutations target.
    #[must_use]
    pub fn targeted_outputs(&self) -> Vec<usize> {
        self.mutator.targeted_outputs(self.transaction, self.map)
    }

    /// The targeted outputs with something to pay.
    #[must_use]
    pub fn funded_outputs(&self) -> Vec<usize> {
        self.mutator.funded_outputs(self.transaction, self.map)
    }

    /// An amount from 1 to `available`.
    pub fn draw_amount(&self, available: u64, rng: &mut TestRng) -> u64 {
        self.mutator.draw_amount(available, rng)
    }

    /// An amount for an attacker input, up to the largest output.
    pub fn draw_input_amount(&self, rng: &mut TestRng) -> u64 {
        let largest = self
            .transaction
            .outputs()
            .iter()
            .map(PartialOutputTrait::amount)
            .max()
            .unwrap_or(0);

        self.draw_amount(largest.max(1), rng)
    }
}
