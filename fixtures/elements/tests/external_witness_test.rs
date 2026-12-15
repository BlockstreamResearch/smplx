use simplex::elements::{
    DraftTransaction, OutPoint, PartialInput, PartialOutput, ProgramInput, Script, TestContext, UnitMode, Utxo, Wallet,
};
use simplex::program::ProgramError;
use simplex::wallet::WalletError;

use simplex_fixtures::artifacts::sighash_digest::SighashDigestProgram;
use simplex_fixtures::artifacts::sighash_digest::derived_sighash_digest::{
    SighashDigestArguments, SighashDigestWitness,
};

const FEE_RATE: f32 = 1000.0;

/// A spend of the output at `spent_script`, by default the program's own, with an external
/// witness of at most `max_stack_bytes` when given.
fn sighash_digest_spend(
    context: &TestContext<UnitMode>,
    spent_script: Option<Script>,
    max_stack_bytes: Option<usize>,
) -> DraftTransaction {
    let program = SighashDigestProgram::new(SighashDigestArguments::default());
    let network = context.get_network();
    let mut program_input = ProgramInput::new(Box::new(program.as_ref().clone()), SighashDigestWitness::default());

    if let Some(max_stack_bytes) = max_stack_bytes {
        program_input = program_input.with_external_witness(max_stack_bytes);
    }

    let mut dt = DraftTransaction::new();

    dt.add_program_input(
        PartialInput::new(Utxo::explicit(
            OutPoint::default(),
            spent_script.unwrap_or_else(|| program.get_script_pubkey(network)),
            100_000,
            network.policy_asset(),
        )),
        program_input,
        None,
    );
    dt.add_output(PartialOutput::new(
        context.get_default_wallet().get_address().script_pubkey(),
        90_000,
        network.policy_asset(),
    ));

    dt
}

#[simplex::unit]
fn external_witness_is_priced_at_its_bound(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let fee = |max_stack_bytes| {
        Wallet::estimate_strict_fee(
            &sighash_digest_spend(&context, None, max_stack_bytes),
            context.get_network(),
            FEE_RATE,
        )
    };

    assert!(matches!(
        fee(None),
        Err(WalletError::Program(ProgramError::ProgramExecution {
            input_index: 0,
            ..
        }))
    ));

    // At 1000 sats/kvb, a quarter sat per witness byte
    assert_eq!(fee(Some(2_000))? - fee(Some(1_000))?, 250);

    Ok(())
}

#[simplex::unit]
fn external_witness_still_checks_the_spent_script(context: TestContext<UnitMode>) {
    let wallet_script = context.get_default_wallet().get_address().script_pubkey();
    let dt = sighash_digest_spend(&context, Some(wallet_script), Some(1_000));

    assert!(matches!(
        Wallet::estimate_strict_fee(&dt, context.get_network(), FEE_RATE),
        Err(WalletError::Program(ProgramError::ProgramExecution { source, .. }))
            if matches!(*source, ProgramError::ScriptPubkeyMismatch { .. })
    ));
}
