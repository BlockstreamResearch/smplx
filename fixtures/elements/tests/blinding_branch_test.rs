use simplex::elements::{
    DraftTransaction, OutPoint, PartialInput, PartialOutput, ProgramInput, TestContext, UnitMode, Utxo, Wallet,
};
use simplex::simplicityhl::WitnessValues;

use simplex_fixtures::artifacts::blinding_branch::BlindingBranchProgram;
use simplex_fixtures::artifacts::blinding_branch::derived_blinding_branch::BlindingBranchArguments;

const FEE_RATE: f32 = 1000.0;

const LOCKED: u64 = 50_000;

/// Spends the program to two blinded outputs, and leaves `surplus` for the fee and the change.
fn spend(context: &TestContext<UnitMode>, surplus: u64) -> DraftTransaction {
    let wallet = context.get_default_wallet();
    let network = context.get_network();
    let program = BlindingBranchProgram::new(BlindingBranchArguments {});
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

    for amount in [10_000, LOCKED - 10_000 - surplus] {
        dt.add_output(
            PartialOutput::new(wallet.get_address().script_pubkey(), amount, network.policy_asset())
                .with_blinding_key(wallet.get_blinding_public_key()),
        );
    }

    dt
}

#[simplex::unit]
fn fee_pays_for_the_branch_taken_at_the_final_blinding(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();

    // A surplus of the light branch's fee is refused when the measured blinding takes the heavy one
    let mut light_fee = u64::MAX;

    for _ in 0..4 {
        light_fee = light_fee.min(Wallet::estimate_strict_fee(
            &spend(&context, 1000),
            context.get_network(),
            FEE_RATE,
        )?);
    }

    for _ in 0..6 {
        let change = wallet.finalize_strict(&spend(&context, 20_000), FEE_RATE)?;
        let strict_fee = wallet.finalize_strict_fee(&spend(&context, light_fee), FEE_RATE).ok();

        // At 1000 sats/kvb, the fee is one sat per vbyte
        for (tx, fee) in std::iter::once(change).chain(strict_fee) {
            assert!(fee >= u64::try_from(tx.discount_vsize())?);
        }
    }

    Ok(())
}
