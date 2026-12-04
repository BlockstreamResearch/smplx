use simplex::simplicityhl::WitnessValues;
use simplex::simplicityhl::elements::OutPoint;
use simplex::transaction::{FinalTransaction, PartialInput, ProgramInput, ProgramSignature, UTXO};
use simplex::{Outcome, Rejection, TestConfig, TestContext, UnitMode};

use simplex_fixtures::artifacts::dummy_accept::DummyAcceptProgram;
use simplex_fixtures::artifacts::dummy_accept::derived_dummy_accept::{DummyAcceptArguments, DummyAcceptWitness};
use simplex_fixtures::artifacts::failure_test::FailureTestProgram;
use simplex_fixtures::artifacts::failure_test::derived_failure_test::{FailureTestArguments, FailureTestWitness};
use simplex_fixtures::artifacts::p2pk::P2pkProgram;
use simplex_fixtures::artifacts::p2pk::derived_p2pk::{P2pkArguments, P2pkWitness};
use simplex_fixtures::artifacts::requires_input::RequiresInputProgram;
use simplex_fixtures::artifacts::requires_input::derived_requires_input::{
    RequiresInputArguments, RequiresInputWitness,
};

const FAILURE_VALUE: [u8; 32] = [7; 32];

fn context() -> TestContext<UnitMode> {
    TestContext::from_config(TestConfig::default()).unwrap().unit()
}

fn failure_test() -> FailureTestProgram {
    FailureTestProgram::new(FailureTestArguments {
        failure_value: FAILURE_VALUE,
    })
}

fn p2pk_spend(context: &TestContext<UnitMode>, public_key: [u8; 32]) -> FinalTransaction {
    let program = P2pkProgram::new(P2pkArguments { public_key });
    let network = context.get_network();
    let utxo = UTXO::explicit(
        OutPoint::default(),
        program.get_script_pubkey(network),
        0,
        network.policy_asset(),
    );

    let mut transaction = FinalTransaction::new();
    transaction.add_program_input(
        PartialInput::new(utxo),
        ProgramInput::new(Box::new(program.as_ref().clone()), P2pkWitness::default()),
        Some(ProgramSignature::new("SIGNATURE")),
    );

    transaction
}

#[test]
fn checks_match_outcomes() {
    let context = context();

    context.accepts(
        DummyAcceptProgram::new(DummyAcceptArguments::default()),
        DummyAcceptWitness::default(),
    );
    context.accepts(failure_test(), FailureTestWitness { cmp_value: [0; 32] });
    context.rejects(
        failure_test(),
        FailureTestWitness {
            cmp_value: FAILURE_VALUE,
        },
    );
    context.rejects_with(
        failure_test(),
        FailureTestWitness {
            cmp_value: FAILURE_VALUE,
        },
        Rejection::Assertion,
    );
    // The default spend has no second input to read
    context.rejects_with(
        RequiresInputProgram::new(RequiresInputArguments::default()),
        RequiresInputWitness::default(),
        Rejection::Unwrap,
    );
}

#[test]
#[should_panic(expected = "expected rejected, got accepted")]
fn rejects_panics_on_acceptance() {
    context().rejects(
        DummyAcceptProgram::new(DummyAcceptArguments::default()),
        DummyAcceptWitness::default(),
    );
}

#[test]
#[should_panic(expected = "expected rejected (unwrap), got rejected (assertion)")]
fn rejects_with_panics_on_another_reason() {
    context().rejects_with(
        failure_test(),
        FailureTestWitness {
            cmp_value: FAILURE_VALUE,
        },
        Rejection::Unwrap,
    );
}

#[test]
fn missing_witness_is_a_setup_error() {
    let error = context().run(failure_test(), WitnessValues::default()).unwrap_err();

    assert!(error.to_string().starts_with("The test setup is broken"), "got {error}");
}

#[test]
fn run_in_signs_with_the_default_signer() {
    let context = context();
    let public_key = context.get_default_signer().get_schnorr_public_key().serialize();

    assert_eq!(
        context.run_in(&p2pk_spend(&context, public_key), 0).unwrap(),
        Outcome::Accepted
    );
}

#[test]
fn run_in_signed_by_signs_with_a_custom_signer() {
    let context = context();
    let signer = context.random_signer();
    let transaction = p2pk_spend(&context, signer.get_schnorr_public_key().serialize());

    assert_eq!(
        context.run_in_signed_by(&transaction, 0, &signer).unwrap(),
        Outcome::Accepted
    );
    assert_eq!(
        context.run_in(&transaction, 0).unwrap(),
        Outcome::Rejected(Rejection::Assertion)
    );
}
