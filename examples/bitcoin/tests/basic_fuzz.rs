use simplex::bitcoin::{DraftTransaction, FuzzMode, PartialInput, ProgramInput, Scenario, TestContext};

use simplex::fuzz::proptest::test_runner::RngSeed;
use simplex::transaction::ProgramSignature;

use simplex_example_bitcoin::artifacts::exceptional_contract::ExceptionalContractProgram;
use simplex_example_bitcoin::artifacts::p2pk::P2pkProgram;
use simplex_example_bitcoin::artifacts::p2pk::derived_p2pk::{P2pkArguments, P2pkWitness};

#[simplex::fuzz]
fn p2pk_fuzz_test(context: TestContext<FuzzMode>) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();

    let public_key = wallet.get_schnorr_public_key().serialize();
    let program = P2pkProgram::new(P2pkArguments { public_key }).as_ref().clone();

    // Ask the wallet to replace each fuzzed `SIGNATURE` with a valid signature.
    let mut transaction = DraftTransaction::new();
    transaction.add_program_input(
        PartialInput::default(),
        ProgramInput::new(Box::new(program), P2pkWitness::default()),
        Some(ProgramSignature::new("SIGNATURE")),
    );

    let mut scenario = Scenario::new(transaction);
    // Keep the wallet's public key fixed while fuzzing the witness.
    scenario
        .add::<P2pkProgram>("p2pk")
        .spends(0)
        .bind_arguments(move |arguments, _| arguments.public_key = public_key);

    context.engine(scenario).run();

    Ok(())
}

#[should_panic(expected = "const CMP_VALUE: u16 = 1337;")]
#[simplex::fuzz]
fn test_panic(test_context: TestContext<FuzzMode>) {
    let mut config = test_context.get_fuzz_config().clone();
    config.cases = 66_000;
    config.rng_seed = RngSeed::Fixed(0x0000_0034);

    let mut scenario = Scenario::default();
    scenario.add::<ExceptionalContractProgram>("exceptional").spends(0);

    test_context.engine(scenario).with_custom_config(config).run();
}
