use std::fmt::{Display, Formatter, Result as FmtResult};

use proptest::test_runner::TestRng;

use rand::RngExt;

use simplicityhl::elements::{AssetId, OutPoint, Script, Txid};

use smplx_sdk::elements::{DraftTransaction, Elements, PartialInput, PartialOutput, Utxo};

use crate::fuzz::mutations::DrawContext;
use crate::fuzz::target::FuzzTarget;

const FRESH_ASSET_PERCENT: u32 = 50;

/// A mutation only Elements has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElementsMutation {
    /// Pays output `output` in `asset`. An attacker input of `asset` and an attacker output
    /// taking the leftover amount are appended, so the transaction stays balanced.
    SwapAsset {
        /// The output index.
        output: usize,
        /// The new asset.
        asset: AssetId,
    },
    /// Appends an attacker input of `amount` of `asset` and an attacker output paying it out.
    AddInput {
        /// The asset of the new input and output.
        asset: AssetId,
        /// The amount of the new input and output.
        amount: u64,
    },
}

impl ElementsMutation {
    /// Applies the mutation. Returns `false` when it doesn't fit `transaction`.
    pub(super) fn apply(&self, transaction: &mut DraftTransaction) -> bool {
        match *self {
            Self::SwapAsset { output, asset } => {
                let Some(swapped) = transaction.outputs().get(output) else {
                    return false;
                };
                let (amount, freed) = (swapped.amount, swapped.asset);

                if freed == asset {
                    return false;
                }

                transaction.outputs_mut()[output].asset = asset;

                Self::add_attacker_utxos(transaction, asset, freed, amount);
            }
            Self::AddInput { asset, amount } => {
                Self::add_attacker_utxos(transaction, asset, asset, amount);
            }
        }

        true
    }

    /// Pays a funded output in another asset of the transaction or a fresh one.
    pub(super) fn draw_swap_asset(context: &DrawContext<'_, Elements>, rng: &mut TestRng) -> Option<Self> {
        let outputs = context.funded_outputs();

        if outputs.is_empty() {
            return None;
        }

        let output = outputs[rng.random_range(0..outputs.len())];
        let transaction = context.transaction();
        let asset = Self::draw_asset(transaction, Some(transaction.outputs()[output].asset), rng);

        Some(Self::SwapAsset { output, asset })
    }

    /// An attacker UTXO in an asset of the transaction or a fresh one.
    #[allow(clippy::unnecessary_wraps)]
    pub(super) fn draw_add_input(context: &DrawContext<'_, Elements>, rng: &mut TestRng) -> Option<Self> {
        let asset = Self::draw_asset(context.transaction(), None, rng);

        Some(Self::AddInput {
            asset,
            amount: context.draw_input_amount(rng),
        })
    }

    /// Appends an attacker input of `amount` of `input_asset` and an attacker output of `amount` of `output_asset`.
    fn add_attacker_utxos(
        transaction: &mut DraftTransaction,
        input_asset: AssetId,
        output_asset: AssetId,
        amount: u64,
    ) {
        let utxo = Utxo::explicit(
            OutPoint::new(Txid::from_byte_array([0xa7; 32]), transaction.n_inputs() as u32),
            Script::new(),
            amount,
            input_asset,
        );

        transaction.add_input(PartialInput::new(utxo), None);
        transaction.add_output(PartialOutput::new(Elements::attacker_script(), amount, output_asset));
    }

    /// An asset of the transaction other than `except`, or a fresh one.
    fn draw_asset(transaction: &DraftTransaction, except: Option<AssetId>, rng: &mut TestRng) -> AssetId {
        let others: Vec<AssetId> = Self::assets(transaction)
            .into_iter()
            .filter(|asset| Some(*asset) != except)
            .collect();

        if others.is_empty() || rng.random_range(0..100) < FRESH_ASSET_PERCENT {
            AssetId::from_byte_array(rng.random())
        } else {
            others[rng.random_range(0..others.len())]
        }
    }

    fn assets(transaction: &DraftTransaction) -> Vec<AssetId> {
        let inputs = transaction
            .inputs()
            .iter()
            .filter_map(|input| input.partial_input.asset_and_amount().map(|(asset, _)| asset));
        let mut assets: Vec<AssetId> = inputs
            .chain(transaction.outputs().iter().map(|output| output.asset))
            .collect();

        assets.sort_unstable();
        assets.dedup();

        assets
    }
}

impl Display for ElementsMutation {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::SwapAsset { output, asset } => write!(f, "pay output {output} in asset {asset}"),
            Self::AddInput { asset, amount } => write!(f, "add an input of {amount} in asset {asset}"),
        }
    }
}
