use smplx_sdk::bitcoin::{Bitcoin, PartialOutput};

use crate::fuzz::mutations::BitcoinMutation;
use crate::fuzz::target::FuzzTarget;

impl FuzzTarget for Bitcoin {
    type SpecificMutation = BitcoinMutation;

    fn attacker_output(_source: &PartialOutput, amount: u64) -> PartialOutput {
        PartialOutput::new(Self::attacker_script(), amount)
    }
}
