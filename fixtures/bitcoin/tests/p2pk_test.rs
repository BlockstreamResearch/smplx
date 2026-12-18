use simplex::bitcoin::{DraftTransaction, PartialInput, ProgramInput, TestContext};
use simplex::transaction::ProgramSignature;

use simplex_fixtures_bitcoin::artifacts::p2pk::P2pkProgram;
use simplex_fixtures_bitcoin::artifacts::p2pk::derived_p2pk::{P2pkArguments, P2pkWitness};

#[simplex::test]
fn p2pk_spend_confirms(context: TestContext) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let p2pk = P2pkProgram::new(P2pkArguments {
        public_key: wallet.get_schnorr_public_key().serialize(),
    });
    let p2pk_script = p2pk.get_script_pubkey(context.get_network());

    wallet.send(p2pk_script.clone(), 50_000)?.wait()?;

    let utxos = context.get_default_provider().fetch_scripthash_utxos(&p2pk_script)?;

    let mut dt = DraftTransaction::new();
    dt.add_program_input(
        PartialInput::new(utxos[0].clone()),
        ProgramInput::new(Box::new(p2pk.as_ref().clone()), P2pkWitness::default()),
        Some(ProgramSignature::new("SIGNATURE")),
    );

    wallet.broadcast(&dt)?.wait()?;

    Ok(())
}
