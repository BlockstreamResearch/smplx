use simplex::bitcoin::{DraftTransaction, PartialInput, PartialOutput, ProgramInput, TestContext, Wallet};
use simplex::constants::DUMMY_SIGNATURE;
use simplex::either::Either;
use simplex::program::ProgramError;
use simplex::simplicityhl::simplicity::hashes::sha256;
use simplex::transaction::ProgramSignature;
use simplex::wallet::WalletError;

use simplex_fixtures_bitcoin::artifacts::sighash_digest::SighashDigestProgram;
use simplex_fixtures_bitcoin::artifacts::sighash_digest::derived_sighash_digest::{
    SighashDigestArguments, SighashDigestWitness,
};

const FEE_RATE: f32 = 1000.0;

const LOCKED: u64 = 50_000;

const MAX_STACK_BYTES: usize = 1_000;

/// Locks `LOCKED` to the program, then spends the output with the external witness the program
/// checks, first with a wrong digest and then with the right one. With `hybrid`, the wallet signs
/// too.
fn spend_with_external_witness(context: &TestContext, hybrid: bool) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let provider = context.get_default_provider();
    let network = context.get_network();
    let program = SighashDigestProgram::new(SighashDigestArguments {
        public_key: wallet.get_schnorr_public_key().serialize(),
    });
    let script = program.get_script_pubkey(network);
    let signature = if hybrid {
        Either::Right(DUMMY_SIGNATURE)
    } else {
        Either::Left(())
    };

    wallet.send(script.clone(), LOCKED)?.wait()?;

    let utxo = provider.fetch_scripthash_utxos(&script)?[0].clone();
    let spend = |fee: u64| {
        let mut dt = DraftTransaction::new();

        dt.add_program_input(
            PartialInput::new(utxo.clone()),
            ProgramInput::new(
                Box::new(program.as_ref().clone()),
                SighashDigestWitness {
                    digest: [0; 32],
                    signature,
                },
            )
            .with_external_witness(MAX_STACK_BYTES),
            hybrid.then(|| ProgramSignature::new("SIGNATURE").at_path(["Right"])),
        );
        dt.add_output(PartialOutput::new(wallet.get_address().script_pubkey(), LOCKED - fee));

        dt
    };

    let fee = Wallet::estimate_strict_fee(&spend(0), network, FEE_RATE)?;
    let mut prepared = wallet.prepare_strict_fee(&spend(fee), FEE_RATE)?;
    let [(index, sighash_all)] = prepared.external_inputs()[..] else {
        anyhow::bail!("expected one external input");
    };

    // The program rejects a wrong digest, and the witness can be set again under the same sighash
    prepared.set_witness(
        index,
        SighashDigestWitness {
            digest: [1; 32],
            signature,
        },
    )?;

    assert!(matches!(
        wallet.finalize_prepared(&prepared),
        Err(WalletError::Program(ProgramError::ProgramExecution {
            input_index: 0,
            ..
        }))
    ));

    prepared.set_witness(
        index,
        SighashDigestWitness {
            digest: sha256::Hash::hash(&sighash_all).to_byte_array(),
            signature,
        },
    )?;

    let (tx, paid) = wallet.finalize_prepared(&prepared)?;

    assert_eq!(paid, fee);

    provider.broadcast_transaction(&tx)?.wait()?;

    Ok(())
}

#[simplex::test]
fn external_witness_spend_confirms(context: TestContext) -> anyhow::Result<()> {
    spend_with_external_witness(&context, false)
}

#[simplex::test]
fn hybrid_external_witness_spend_confirms(context: TestContext) -> anyhow::Result<()> {
    spend_with_external_witness(&context, true)
}
