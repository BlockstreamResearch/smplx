use std::ops::RangeInclusive;

use simplex::elements::{
    DraftTransaction, OutPoint, PartialInput, PartialOutput, ProgramInput, TestContext, UnitMode, Utxo,
};
use simplex::simplicityhl::WitnessValues;
use simplex::simplicityhl::elements::Transaction;

use simplex_fixtures::artifacts::fee_branch::FeeBranchProgram;
use simplex_fixtures::artifacts::fee_branch::derived_fee_branch::FeeBranchArguments;

const FEE_RATE: f32 = 1000.0;

const LOCKED: u64 = 50_000;

/// Finalizes a spend that leaves `surplus` for the fee and the change. The program runs its heavy
/// branch when the fee is within `heavy_fees`.
fn finalize(
    context: &TestContext<UnitMode>,
    heavy_fees: RangeInclusive<u64>,
    surplus: u64,
) -> anyhow::Result<(Transaction, u64)> {
    let wallet = context.get_default_wallet();
    let network = context.get_network();
    let program = FeeBranchProgram::new(FeeBranchArguments {
        heavy_from: *heavy_fees.start(),
        heavy_to: *heavy_fees.end(),
    });
    let utxo = Utxo::explicit(
        OutPoint::default(),
        program.get_script_pubkey(network),
        LOCKED,
        network.policy_asset(),
    );
    let mut dt = DraftTransaction::new();

    dt.add_program_input(
        PartialInput::new(utxo),
        ProgramInput::new(Box::new(program.as_ref().clone()), WitnessValues::default()),
        None,
    );
    dt.add_output(PartialOutput::new(
        wallet.get_address().script_pubkey(),
        LOCKED - surplus,
        network.policy_asset(),
    ));

    Ok(wallet.finalize_strict(&dt, FEE_RATE)?)
}

#[simplex::unit]
fn fee_pays_for_the_branch_taken_at_the_final_fee(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let (light_tx, light_fee) = finalize(&context, 1..=1, 20_000)?;
    let (heavy_tx, heavy_fee) = finalize(&context, 2..=u64::MAX, 20_000)?;

    // At 1000 sats/kvb, the fee is one sat per vbyte
    assert_eq!(light_fee, u64::try_from(light_tx.discount_vsize())?);
    assert_eq!(heavy_fee, u64::try_from(heavy_tx.discount_vsize())?);
    assert!(light_fee < heavy_fee);

    Ok(())
}

#[simplex::unit]
fn higher_fee_is_paid_when_the_lower_one_is_too_small(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let (_, light_fee) = finalize(&context, 1..=1, 20_000)?;
    let (_, heavy_fee) = finalize(&context, 2..=u64::MAX, 20_000)?;

    // The light fee takes the heavy branch, and the heavy fee takes the light one
    let (tx, fee) = finalize(&context, 1..=light_fee + 20, 20_000)?;

    assert_eq!(fee, heavy_fee);
    assert_eq!(tx.output.len(), 3);

    Ok(())
}

#[simplex::unit]
fn dropped_change_is_measured_at_the_fee_paid(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let surplus = 300;
    let (tx, fee) = finalize(&context, 1..=1, surplus)?;

    assert_eq!(tx.output.len(), 2);
    assert_eq!(fee, surplus);

    // The heavy branch needs more than the surplus
    assert!(finalize(&context, 1..=u64::MAX, surplus).is_err());

    Ok(())
}
