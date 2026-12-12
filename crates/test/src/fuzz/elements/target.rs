use proptest::test_runner::TestRng;

use simplicityhl::elements::Script;

use smplx_sdk::elements::{Elements, FinalTransaction, PartialOutput};

use crate::fuzz::mutations::ElementsMutation;
use crate::fuzz::target::FuzzTarget;

impl FuzzTarget for Elements {
    type Mutation = ElementsMutation;

    /// `OP_TRUE`.
    fn attacker_script() -> Script {
        Script::from(vec![0x51])
    }

    fn attacker_output(source: &PartialOutput, amount: u64) -> PartialOutput {
        PartialOutput::new(Self::attacker_script(), amount, source.asset)
    }

    fn draw_asset_swap(transaction: &FinalTransaction, output: usize, rng: &mut TestRng) -> ElementsMutation {
        ElementsMutation::draw_swap_asset(transaction, output, rng)
    }

    fn draw_added_input(
        transaction: &FinalTransaction,
        rng: &mut TestRng,
        amount: impl FnOnce(&mut TestRng) -> u64,
    ) -> ElementsMutation {
        ElementsMutation::draw_add_input(transaction, rng, amount)
    }
}
