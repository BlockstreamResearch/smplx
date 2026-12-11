use simplex::elements::{FinalTransaction, PartialInput, ProgramInput};

use simplex_fixtures::artifacts::pruning::PruningProgram;
use simplex_fixtures::artifacts::pruning::derived_pruning::{PruningArguments, PruningWitness};

#[simplex::test]
fn node_accepts_a_spend_with_a_pruned_branch(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let signer = context.get_default_signer();
    let program = PruningProgram::new(PruningArguments {});
    let script = program.get_script_pubkey(context.get_network());

    signer.send(script.clone(), 50)?;

    let utxo = context.get_default_provider().fetch_scripthash_utxos(&script)?[0].clone();
    let witness = PruningWitness {
        a: 0,
        b: 0,
        is_zero: true,
    };
    let mut ft = FinalTransaction::new();

    ft.add_program_input(
        PartialInput::new(utxo),
        ProgramInput::new(Box::new(program.as_ref().clone()), witness),
        None,
    );

    signer.broadcast(&ft)?;

    Ok(())
}
