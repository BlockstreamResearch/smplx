use simplex::bitcoin::{FinalTransaction, PartialInput, ProgramInput, ScriptBuf, TestContext};
use simplex::constants::DUMMY_SIGNATURE;
use simplex::either::Either;
use simplex::transaction::ProgramSignature;

use simplex_fixtures_bitcoin::artifacts::budget::BudgetProgram;
use simplex_fixtures_bitcoin::artifacts::budget::derived_budget::{BudgetArguments, BudgetWitness};

fn get_budget(context: &TestContext) -> (BudgetProgram, ScriptBuf) {
    let wallet = context.get_default_wallet();

    let program = BudgetProgram::new(BudgetArguments {
        public_key: wallet.get_schnorr_public_key().serialize(),
    });
    let script = program.get_script_pubkey(context.get_network());

    (program, script)
}

/// Funds the budget program and assembles a spend of it along `sig_path`.
fn spend_budget(context: &TestContext, sig_path: &str) -> anyhow::Result<FinalTransaction> {
    let wallet = context.get_default_wallet();
    let provider = context.get_default_provider();

    let (program, script) = get_budget(context);

    wallet.send(script.clone(), 50_000)?.wait()?;

    let utxos = provider.fetch_scripthash_utxos(&script)?;

    let signature = if sig_path == "Left" {
        Either::Left(DUMMY_SIGNATURE)
    } else {
        Either::Right(DUMMY_SIGNATURE)
    };

    let mut ft = FinalTransaction::new();
    ft.add_program_input(
        PartialInput::new(utxos[0].clone()),
        ProgramInput::new(Box::new(program.as_ref().clone()), BudgetWitness { signature }),
        Some(ProgramSignature::new("SIGNATURE").at_path([sig_path])),
    );

    Ok(ft)
}

/// A program within its budget spends without padding.
#[simplex::test]
fn within_budget_spends_without_padding(context: TestContext) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let ft = spend_budget(&context, "Left")?;

    let (tx, _fee) = wallet.finalize(&ft)?;
    assert_eq!(tx.input[0].witness.len(), 4);

    wallet.broadcast(&ft)?.wait()?;

    Ok(())
}

/// The node accepts an over-budget program once the witness stack carries the zero padding.
#[simplex::test]
fn over_budget_spends_with_padding(context: TestContext) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let ft = spend_budget(&context, "Right")?;

    let (tx, _fee) = wallet.finalize(&ft)?;
    let witness = &tx.input[0].witness;
    assert_eq!(witness.len(), 5);
    assert!(witness.nth(0).unwrap().iter().all(|byte| *byte == 0));

    wallet.broadcast(&ft)?.wait()?;

    Ok(())
}
