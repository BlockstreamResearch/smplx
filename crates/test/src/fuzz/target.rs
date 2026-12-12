use std::fmt::{Debug, Display};

use smplx_sdk::target::Target;
use smplx_sdk::transaction::ScriptTrait;

use crate::fuzz::mutations::MutationTrait;

/// The fuzz decisions each target makes: its own mutations and the attacker's outputs.
#[doc(hidden)]
pub trait FuzzTarget: Target {
    /// The mutations only this target has.
    type SpecificMutation: MutationTrait<Self> + Clone + Debug + Display + Eq;

    /// An attacker output of `amount`, paid the way `source` is, e.g. in its asset.
    fn attacker_output(source: &Self::PartialOutput, amount: u64) -> Self::PartialOutput;

    /// `OP_TRUE`, a script anyone can spend, for the outputs mutations add.
    fn attacker_script() -> Self::Script {
        Self::Script::from_bytes(vec![0x51])
    }
}
