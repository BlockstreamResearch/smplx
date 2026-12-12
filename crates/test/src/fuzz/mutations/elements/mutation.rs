use std::fmt::{Display, Formatter, Result as FmtResult};

use proptest::test_runner::TestRng;

use rand::RngExt;

use simplicityhl::elements::{AssetId, OutPoint, Script, Txid};

use smplx_sdk::elements::{Elements, FinalTransaction, PartialInput, PartialOutput, Utxo};

use crate::fuzz::target::{FuzzTarget, TargetMutation};

const FRESH_ASSET_PERCENT: u32 = 50;

/// A mutation only Elements has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElementsMutation {
    /// Pays output `output` in `asset`. An attacker input of `asset` and an attacker output
    /// taking the leftover amount are appended, so the transaction stays balanced.
    SwapAsset { output: usize, asset: AssetId },
    /// Appends an attacker input of `amount` of `asset` and an attacker output paying it out.
    AddInput { asset: AssetId, amount: u64 },
}

impl ElementsMutation {
    /// Pays output `output` in another asset of the transaction or a fresh one.
    pub(crate) fn draw_swap_asset(transaction: &FinalTransaction, output: usize, rng: &mut TestRng) -> Self {
        let asset = Self::draw_asset(transaction, Some(transaction.outputs()[output].asset), rng);

        Self::SwapAsset { output, asset }
    }

    /// An attacker UTXO in an asset of the transaction or a fresh one.
    pub(crate) fn draw_add_input(
        transaction: &FinalTransaction,
        rng: &mut TestRng,
        amount: impl FnOnce(&mut TestRng) -> u64,
    ) -> Self {
        let asset = Self::draw_asset(transaction, None, rng);

        Self::AddInput {
            asset,
            amount: amount(rng),
        }
    }

    /// Appends an attacker input of `amount` of `input_asset` and an attacker output of `amount` of `output_asset`.
    fn add_attacker_utxos(
        transaction: &mut FinalTransaction,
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
    fn draw_asset(transaction: &FinalTransaction, except: Option<AssetId>, rng: &mut TestRng) -> AssetId {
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

    fn assets(transaction: &FinalTransaction) -> Vec<AssetId> {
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

impl TargetMutation<Elements> for ElementsMutation {
    fn apply(&self, transaction: &mut FinalTransaction) -> bool {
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

    fn kind(&self) -> &'static str {
        match self {
            Self::SwapAsset { .. } => "swap asset",
            Self::AddInput { .. } => "add input",
        }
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
