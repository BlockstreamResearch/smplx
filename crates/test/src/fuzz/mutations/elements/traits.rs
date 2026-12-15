use smplx_sdk::elements::{DraftTransaction, Elements};

use crate::fuzz::mutations::{MutationTrait, Mutations, TargetDraw};

use super::ElementsMutation;

impl MutationTrait<Elements> for ElementsMutation {
    fn draws(mutations: &Mutations) -> Vec<TargetDraw<Elements, Self>> {
        let mut draws: Vec<TargetDraw<Elements, Self>> = Vec::new();

        if mutations.assets {
            draws.push(Self::draw_swap_asset);
        }

        if mutations.layout {
            draws.push(Self::draw_add_input);
        }

        draws
    }

    fn apply(&self, transaction: &mut DraftTransaction) -> bool {
        Self::apply(self, transaction)
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::SwapAsset { .. } => "swap asset",
            Self::AddInput { .. } => "add input",
        }
    }
}
