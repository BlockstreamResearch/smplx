use simplex::elements::{FinalTransaction, PartialInput, ProgramInput};

use simplex_fixtures::artifacts::dummy_panic::DummyPanicProgram;
use simplex_fixtures::artifacts::dummy_panic::derived_dummy_panic::{DummyPanicArguments, DummyPanicWitness};

fn setup_dummy(context: &simplex::elements::TestContext) -> (DummyPanicProgram, simplex::elements::Script) {
    let wallet = context.get_default_wallet();

    let dummy =
        DummyPanicProgram::new(DummyPanicArguments::default()).with_taproot_pubkey(wallet.get_schnorr_public_key());

    let script = dummy.get_script_pubkey(context.get_network());

    (dummy, script)
}

#[simplex::test]
fn failing_program_reports_its_error(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let provider = context.get_default_provider();
    let wallet = context.get_default_wallet();

    let (dummy, script) = setup_dummy(&context);

    let tx_receipt = wallet.send(script.clone(), 50)?;
    println!("Funded dummy script: {}", tx_receipt);

    let utxos = provider.fetch_scripthash_utxos(&script)?;

    let mut ft = FinalTransaction::new();

    ft.add_program_input(
        PartialInput::new(utxos[0].clone()),
        ProgramInput::new(Box::new(dummy.as_ref().clone()), DummyPanicWitness::default()),
        None,
    );

    let result = wallet.broadcast(&ft);

    assert!(result.is_err(), "expected assert!(false) program to fail execution");
    println!("{}", result.err().unwrap());

    Ok(())
}
