use proptest::test_runner::TestRng;

use simplicityhl::simplicity::bitcoin::ScriptBuf;

use smplx_sdk::bitcoin::{Bitcoin, FinalTransaction, PartialOutput};

use crate::fuzz::mutations::BitcoinMutation;
use crate::fuzz::target::FuzzTarget;

impl FuzzTarget for Bitcoin {
    type Mutation = BitcoinMutation;

    /// `OP_TRUE`.
    fn attacker_script() -> ScriptBuf {
        ScriptBuf::from(vec![0x51])
    }

    fn attacker_output(_source: &PartialOutput, amount: u64) -> PartialOutput {
        PartialOutput::new(Self::attacker_script(), amount)
    }

    fn draw_asset_swap(_transaction: &FinalTransaction, _output: usize, _rng: &mut TestRng) -> BitcoinMutation {
        unreachable!("Bitcoin has no assets")
    }

    fn draw_added_input(
        _transaction: &FinalTransaction,
        rng: &mut TestRng,
        amount: impl FnOnce(&mut TestRng) -> u64,
    ) -> BitcoinMutation {
        BitcoinMutation::AddInput { amount: amount(rng) }
    }
}
