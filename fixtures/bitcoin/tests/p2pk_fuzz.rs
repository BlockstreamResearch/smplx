use simplex::bitcoin::{
    FinalTransaction, FuzzMode, OutPoint, PartialInput, PartialOutput, ProgramInput, Scenario, ScriptBuf, TestContext,
    Utxo,
};
use simplex::fuzz::Mutations;
use simplex::transaction::ProgramSignature;

use simplex_fixtures_bitcoin::artifacts::p2pk::P2pkProgram;
use simplex_fixtures_bitcoin::artifacts::p2pk::derived_p2pk::{P2pkArguments, P2pkWitness};

fn p2pk_scenario(public_key: [u8; 32]) -> Scenario {
    let mut transaction = FinalTransaction::new();
    transaction.add_program_input(
        PartialInput::new(Utxo::new(OutPoint::null(), ScriptBuf::new(), 10_000)),
        ProgramInput::new(
            Box::new(P2pkProgram::new(P2pkArguments { public_key }).as_ref().clone()),
            P2pkWitness::default(),
        ),
        Some(ProgramSignature::new("SIGNATURE")),
    );
    transaction.add_output(PartialOutput::new(ScriptBuf::from(vec![0x51]), 4_000));
    transaction.add_output(PartialOutput::new(ScriptBuf::from(vec![0x52]), 5_000));

    let mut scenario = Scenario::new(transaction);
    scenario
        .add::<P2pkProgram>("p2pk")
        .spends(0)
        .bind_arguments(move |arguments, _| arguments.public_key = public_key);

    scenario
}

#[simplex::fuzz]
fn p2pk_accepts_its_signature(context: TestContext<FuzzMode>) {
    let public_key = context.get_default_wallet().get_schnorr_public_key().serialize();

    context.engine(p2pk_scenario(public_key)).run();
}

#[simplex::fuzz]
fn p2pk_accepts_mutated_transactions(context: TestContext<FuzzMode>) {
    let public_key = context.get_default_wallet().get_schnorr_public_key().serialize();

    context
        .engine(p2pk_scenario(public_key))
        .mutations(Mutations::default().layout().everywhere())
        .run();
}
