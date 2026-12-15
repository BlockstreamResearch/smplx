use smplx_sdk::transaction::DraftTransaction;

use crate::fuzz::target::FuzzTarget;

use super::{Mutations, TargetDraw};

/// The mutations of one target beyond the shared ones in [`Mutation`](super::Mutation), such as
/// Elements' asset swap.
#[doc(hidden)]
pub trait MutationTrait<T: FuzzTarget>: Sized {
    /// The draws of the kinds `mutations` enables.
    fn draws(mutations: &Mutations) -> Vec<TargetDraw<T, Self>>;

    /// Applies the mutation. Returns `false` when it doesn't fit `transaction`.
    fn apply(&self, transaction: &mut DraftTransaction<T>) -> bool;

    /// The kind, as counted in the run summary.
    fn kind(&self) -> &'static str;
}
