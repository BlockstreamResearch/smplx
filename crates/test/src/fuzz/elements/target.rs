use smplx_sdk::elements::{Elements, PartialOutput};

use crate::fuzz::mutations::ElementsMutation;
use crate::fuzz::target::FuzzTarget;

impl FuzzTarget for Elements {
    type SpecificMutation = ElementsMutation;

    fn attacker_output(source: &PartialOutput, amount: u64) -> PartialOutput {
        PartialOutput::new(Self::attacker_script(), amount, source.asset)
    }
}
