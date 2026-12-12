use smplx_sdk::bitcoin::{Bitcoin, FinalTransaction};

use crate::fuzz::mutations::{MutationTrait, Mutations, TargetDraw};

use super::BitcoinMutation;

impl MutationTrait<Bitcoin> for BitcoinMutation {
    fn draws(mutations: &Mutations) -> Vec<TargetDraw<Bitcoin, Self>> {
        let mut draws: Vec<TargetDraw<Bitcoin, Self>> = Vec::new();

        if mutations.layout {
            draws.push(Self::draw_add_input);
        }

        draws
    }

    fn apply(&self, transaction: &mut FinalTransaction) -> bool {
        Self::apply(self, transaction)
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::AddInput { .. } => "add input",
        }
    }
}
