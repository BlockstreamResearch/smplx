use smplx_sdk::bitcoin::{Bitcoin, DraftTransaction};

use crate::fuzz::mutations::{MutationTrait, Mutations, TargetDraw};

use super::BitcoinMutation;

impl MutationTrait<Bitcoin> for BitcoinMutation {
    fn draws(mutations: &Mutations) -> Vec<TargetDraw<Bitcoin, Self>> {
        let mut draws: Vec<TargetDraw<Bitcoin, Self>> = Vec::new();

        if mutations.amounts {
            draws.push(Self::draw_transfer_to_fee);
            draws.push(Self::draw_transfer_from_fee);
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
            Self::TransferToFee { .. } => "transfer to fee",
            Self::TransferFromFee { .. } => "transfer from fee",
            Self::AddInput { .. } => "add input",
        }
    }
}
