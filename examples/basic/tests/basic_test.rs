use simplex::elements::{FinalTransaction, PartialInput, ProgramInput, Script, TxReceipt};

use simplex::transaction::ProgramSignature;

use simplex_example::artifacts::p2pk::P2pkProgram;
use simplex_example::artifacts::p2pk::derived_p2pk::{P2pkArguments, P2pkWitness};

fn get_p2pk(context: &simplex::elements::TestContext) -> (P2pkProgram, Script) {
    let wallet = context.get_default_wallet();

    let arguments = P2pkArguments {
        public_key: wallet.get_schnorr_public_key().serialize(),
    };

    let p2pk = P2pkProgram::new(arguments);
    let p2pk_script = p2pk.get_script_pubkey(context.get_network());

    (p2pk, p2pk_script)
}

fn spend_p2wpkh(context: &simplex::elements::TestContext) -> anyhow::Result<TxReceipt<'_>> {
    let wallet = context.get_default_wallet();

    let (_, p2pk_script) = get_p2pk(context);

    let tx_receipt = wallet.send(p2pk_script.clone(), 50)?;
    println!("Broadcast: {}", tx_receipt);

    Ok(tx_receipt)
}

fn spend_p2pk(context: &simplex::elements::TestContext) -> anyhow::Result<TxReceipt<'_>> {
    let wallet = context.get_default_wallet();
    let provider = context.get_default_provider();

    let (p2pk, p2pk_script) = get_p2pk(context);

    let p2pk_utxos = provider.fetch_scripthash_utxos(&p2pk_script)?;

    let mut ft = FinalTransaction::new();

    let witness = P2pkWitness::default();

    ft.add_program_input(
        PartialInput::new(p2pk_utxos[0].clone()),
        ProgramInput::new(Box::new(p2pk.as_ref().clone()), witness.clone()),
        Some(ProgramSignature::new("SIGNATURE")),
    );

    let tx_receipt = wallet.broadcast(&ft)?;
    println!("Broadcast: {}", tx_receipt);

    Ok(tx_receipt)
}

#[simplex::test]
fn basic_test(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let tx_receipt = spend_p2wpkh(&context)?;

    tx_receipt.wait()?;
    println!("Confirmed");

    let tx_receipt = spend_p2pk(&context)?;

    tx_receipt.wait()?;
    println!("Confirmed");

    Ok(())
}
