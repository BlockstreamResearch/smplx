use simplex::elements::{FinalTransaction, OutPoint, PartialInput, ProgramInput, TestContext, UTXO, UnitMode};
use simplex::transaction::ProgramSignature;
use simplex::{Outcome, Rejection};

use simplex_example::artifacts::mocks::verify_sig::VerifySigProgram;
use simplex_example::artifacts::mocks::verify_sig::derived_verify_sig::{VerifySigArguments, VerifySigWitness};

// Spends the `verify_sig` mock with the wallet's `SIGNATURE` over the spending transaction
fn verify_sig_spend(context: &TestContext<UnitMode>, public_key: [u8; 32]) -> FinalTransaction {
    let program = VerifySigProgram::new(VerifySigArguments::default());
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
        ProgramInput::new(
            Box::new(program.as_ref().clone()),
            VerifySigWitness {
                public_key,
                signature: [0; 64],
            },
        ),
        Some(ProgramSignature::new("SIGNATURE")),
    );

    transaction
}

#[simplex::unit]
fn verify_sig_accepts_the_wallet_key(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let public_key = context.get_default_wallet().get_schnorr_public_key().serialize();

    assert_eq!(
        context.run_in(&verify_sig_spend(&context, public_key), 0)?,
        Outcome::Accepted
    );

    Ok(())
}

#[simplex::unit]
fn verify_sig_rejects_another_key(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let public_key = context.random_wallet().get_schnorr_public_key().serialize();

    assert_eq!(
        context.run_in(&verify_sig_spend(&context, public_key), 0)?,
        Outcome::Rejected(Rejection::Assertion)
    );

    Ok(())
}

#[simplex::unit]
fn verify_sig_rejects_a_dummy_signature(context: TestContext<UnitMode>) {
    let public_key = context.get_default_wallet().get_schnorr_public_key().serialize();

    context.rejects_with(
        VerifySigProgram::new(VerifySigArguments::default()),
        VerifySigWitness {
            public_key,
            signature: [0; 64],
        },
        Rejection::Assertion,
    );
}
