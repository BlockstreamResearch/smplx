use std::fmt::{Debug, Display};

use proptest::test_runner::TestRng;

use smplx_sdk::target::Target;
use smplx_sdk::transaction::FinalTransaction;

/// The fuzz decisions each target makes: its own mutations and the attacker's UTXOs.
#[doc(hidden)]
pub trait FuzzTarget: Target {
    /// The mutations only this target has.
    type Mutation: TargetMutation<Self> + Clone + Debug + Display + Eq;

    /// A script anyone can spend, for the outputs mutations add.
    fn attacker_script() -> Self::Script;

    /// An attacker output of `amount`, paid the way `source` is, e.g. in its asset.
    fn attacker_output(source: &Self::PartialOutput, amount: u64) -> Self::PartialOutput;

    /// Pays output `output` in another asset. Called only when [`Target::HAS_ASSETS`].
    fn draw_asset_swap(transaction: &FinalTransaction<Self>, output: usize, rng: &mut TestRng) -> Self::Mutation;

    /// Adds an attacker input worth what `amount` draws.
    fn draw_added_input(
        transaction: &FinalTransaction<Self>,
        rng: &mut TestRng,
        amount: impl FnOnce(&mut TestRng) -> u64,
    ) -> Self::Mutation;
}

/// A mutation only one target has.
#[doc(hidden)]
pub trait TargetMutation<T: Target> {
    /// Applies the mutation. Returns `false` when it doesn't fit `transaction`.
    fn apply(&self, transaction: &mut FinalTransaction<T>) -> bool;

    /// The kind, as the run summary counts it.
    fn kind(&self) -> &'static str;
}
