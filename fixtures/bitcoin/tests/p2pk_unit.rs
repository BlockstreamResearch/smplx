use simplex::bitcoin::{FinalTransaction, OutPoint, PartialInput, ProgramInput, TestContext, UnitMode, Utxo};
use simplex::transaction::ProgramSignature;
use simplex::{Outcome, Rejection};

use simplex_fixtures_bitcoin::artifacts::p2pk::P2pkProgram;
use simplex_fixtures_bitcoin::artifacts::p2pk::derived_p2pk::{P2pkArguments, P2pkWitness};

fn p2pk_spend(context: &TestContext<UnitMode>, public_key: [u8; 32]) -> FinalTransaction {
    let p2pk = P2pkProgram::new(P2pkArguments { public_key });
    let utxo = Utxo::new(OutPoint::null(), p2pk.get_script_pubkey(context.get_network()), 0);

    let mut transaction = FinalTransaction::new();
    transaction.add_program_input(
        PartialInput::new(utxo),
        ProgramInput::new(Box::new(p2pk.as_ref().clone()), P2pkWitness::default()),
        Some(ProgramSignature::new("SIGNATURE")),
    );

    transaction
}

#[simplex::unit]
fn p2pk_accepts_the_wallet_key(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let public_key = context.get_default_wallet().get_schnorr_public_key().serialize();

    assert_eq!(context.run_in(&p2pk_spend(&context, public_key), 0)?, Outcome::Accepted);

    Ok(())
}

#[simplex::unit]
fn p2pk_rejects_another_key(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let public_key = context.random_wallet().get_schnorr_public_key().serialize();

    assert_eq!(
        context.run_in(&p2pk_spend(&context, public_key), 0)?,
        Outcome::Rejected(Rejection::Assertion)
    );

    Ok(())
}
