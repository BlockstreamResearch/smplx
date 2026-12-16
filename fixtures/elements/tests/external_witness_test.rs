use std::collections::HashMap;

use simplex::constants::DUMMY_SIGNATURE;
use simplex::either::Either;
use simplex::elements::{
    DraftTransaction, OutPoint, PartialInput, PartialOutput, PreparedTransaction, ProgramInput, Script, TestContext,
    UnitMode, Utxo, Wallet,
};
use simplex::program::ProgramError;
use simplex::simplicityhl::simplicity::hashes::sha256;
use simplex::simplicityhl::value::ValueConstructible;
use simplex::simplicityhl::{TemplateProgramWitness, Value, WitnessNameToValueMap, WitnessValues};
use simplex::transaction::{ExternalWitness, ProgramSignature};
use simplex::wallet::WalletError;

use simplex_fixtures::artifacts::sighash_digest::SighashDigestProgram;
use simplex_fixtures::artifacts::sighash_digest::derived_sighash_digest::{
    SighashDigestArguments, SighashDigestWitness,
};

const FEE_RATE: f32 = 1000.0;

const LOCKED: u64 = 50_000;

const MAX_STACK_BYTES: usize = 1_000;

fn sighash_digest(wallet: &Wallet) -> SighashDigestProgram {
    SighashDigestProgram::new(SighashDigestArguments {
        public_key: wallet.get_schnorr_public_key().serialize(),
    })
}

/// A spend of `utxo`, locked to `program`, back to `wallet` with `fee` left over. With
/// `max_stack_bytes`, the input has an external witness. With `hybrid`, the wallet signs too.
fn spend(
    program: &SighashDigestProgram,
    utxo: Utxo,
    wallet: &Wallet,
    max_stack_bytes: Option<usize>,
    hybrid: bool,
    fee: u64,
) -> DraftTransaction {
    let network = wallet.get_network();
    let mut program_input = ProgramInput::new(
        Box::new(program.as_ref().clone()),
        SighashDigestWitness {
            digest: [0; 32],
            signature: signature_placeholder(hybrid),
        },
    );

    if let Some(max_stack_bytes) = max_stack_bytes {
        program_input = program_input.with_external_witness(max_stack_bytes);
    }

    let mut dt = DraftTransaction::new();

    dt.add_program_input(
        PartialInput::new(utxo),
        program_input,
        hybrid.then(|| ProgramSignature::new("SIGNATURE").at_path(["Right"])),
    );
    dt.add_output(PartialOutput::new(
        wallet.get_address().script_pubkey(),
        LOCKED - fee,
        network.policy_asset(),
    ));

    dt
}

/// A UTXO at `script` that no node knows, for unit tests.
fn unit_utxo(wallet: &Wallet, script: Script) -> Utxo {
    Utxo::explicit(OutPoint::default(), script, LOCKED, wallet.get_network().policy_asset())
}

fn signature_placeholder(hybrid: bool) -> Either<(), [u8; 64]> {
    if hybrid {
        Either::Right(DUMMY_SIGNATURE)
    } else {
        Either::Left(())
    }
}

/// Locks `LOCKED` to the program, then spends the output with the external witness the program
/// checks, first with a wrong digest and then with the right one.
fn spend_with_external_witness(context: &TestContext, hybrid: bool) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let provider = context.get_default_provider();
    let network = context.get_network();
    let program = sighash_digest(wallet);
    let script = program.get_script_pubkey(network);

    wallet.send(script.clone(), LOCKED)?.wait()?;

    let utxo = provider.fetch_scripthash_utxos(&script)?[0].clone();
    let fee = Wallet::estimate_strict_fee(
        &spend(&program, utxo.clone(), wallet, Some(MAX_STACK_BYTES), hybrid, 0),
        network,
        FEE_RATE,
    )?;
    let mut prepared = wallet.prepare_strict_fee(
        &spend(&program, utxo, wallet, Some(MAX_STACK_BYTES), hybrid, fee),
        FEE_RATE,
    )?;
    let [(index, sighash_all)] = prepared.external_inputs()[..] else {
        anyhow::bail!("expected one external input");
    };
    let signature = signature_placeholder(hybrid);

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

#[simplex::unit]
fn external_witness_is_priced_at_its_bound(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let program = sighash_digest(wallet);
    let utxo = unit_utxo(wallet, program.get_script_pubkey(context.get_network()));
    let fee = |max_stack_bytes| {
        Wallet::estimate_strict_fee(
            &spend(&program, utxo.clone(), wallet, max_stack_bytes, false, 0),
            context.get_network(),
            FEE_RATE,
        )
    };

    assert!(matches!(
        fee(None),
        Err(WalletError::Program(ProgramError::ProgramExecution {
            input_index: 0,
            ..
        }))
    ));

    // At 1000 sats/kvb, a quarter sat per witness byte
    assert_eq!(fee(Some(2_000))? - fee(Some(1_000))?, 250);

    Ok(())
}

#[simplex::unit]
fn external_witness_still_checks_the_spent_script(context: TestContext<UnitMode>) {
    let wallet = context.get_default_wallet();
    let program = sighash_digest(wallet);
    let utxo = unit_utxo(wallet, wallet.get_address().script_pubkey());
    let dt = spend(&program, utxo, wallet, Some(MAX_STACK_BYTES), false, 0);

    assert!(matches!(
        Wallet::estimate_strict_fee(&dt, context.get_network(), FEE_RATE),
        Err(WalletError::Program(ProgramError::ProgramExecution { source, .. }))
            if matches!(*source, ProgramError::ScriptPubkeyMismatch { .. })
    ));
}

/// A spend of a unit UTXO locked to the program, with an external witness of at most
/// `max_stack_bytes`, prepared at the fee its estimate gives.
fn prepare_unit_spend(
    context: &TestContext<UnitMode>,
    max_stack_bytes: usize,
) -> anyhow::Result<(DraftTransaction, PreparedTransaction)> {
    let wallet = context.get_default_wallet();
    let program = sighash_digest(wallet);
    let utxo = unit_utxo(wallet, program.get_script_pubkey(context.get_network()));
    let fee = Wallet::estimate_strict_fee(
        &spend(&program, utxo.clone(), wallet, Some(max_stack_bytes), false, 0),
        context.get_network(),
        FEE_RATE,
    )?;
    let dt = spend(&program, utxo, wallet, Some(max_stack_bytes), false, fee);
    let prepared = wallet.prepare_strict_fee(&dt, FEE_RATE)?;

    Ok((dt, prepared))
}

#[simplex::unit]
fn unset_external_witness_is_refused(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let (dt, prepared) = prepare_unit_spend(&context, MAX_STACK_BYTES)?;

    assert!(matches!(
        wallet.finalize_strict_fee(&dt, FEE_RATE),
        Err(WalletError::MissingExternalWitness(0))
    ));
    assert!(matches!(
        wallet.finalize_prepared(&prepared),
        Err(WalletError::MissingExternalWitness(0))
    ));

    Ok(())
}

#[simplex::unit]
fn set_witness_checks_the_input_and_the_types(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let (_, mut prepared) = prepare_unit_spend(&context, MAX_STACK_BYTES)?;
    let wrong_type = WitnessValues::from_map(HashMap::from([(
        TemplateProgramWitness::witness_from_str("DIGEST"),
        Value::u8(1),
    )]));

    assert!(matches!(
        prepared.set_witness(1, SighashDigestWitness::default()),
        Err(WalletError::NotExternalInput(1))
    ));
    assert!(matches!(
        prepared.set_witness(0, wrong_type),
        Err(WalletError::Program(ProgramError::WitnessSatisfaction(_)))
    ));

    Ok(())
}

#[simplex::unit]
fn unusable_bounds_are_refused_before_signing(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let network = context.get_network();
    let program = sighash_digest(wallet);
    let utxo = unit_utxo(wallet, program.get_script_pubkey(network));
    let fee = Wallet::estimate_strict_fee(
        &spend(&program, utxo.clone(), wallet, Some(MAX_STACK_BYTES), false, 0),
        network,
        FEE_RATE,
    )?;
    let below_fixed_parts = spend(&program, utxo.clone(), wallet, Some(10), false, fee);
    let above_standard = spend(
        &program,
        utxo,
        wallet,
        Some(ExternalWitness::MAX_STACK_BYTES + 1),
        false,
        fee,
    );

    assert!(matches!(
        wallet.prepare_strict_fee(&below_fixed_parts, FEE_RATE),
        Err(WalletError::ExternalStackTooLarge {
            input_index: 0,
            max_stack_bytes: 10,
            ..
        })
    ));
    assert!(matches!(
        Wallet::estimate_strict_fee(&above_standard, network, FEE_RATE),
        Err(WalletError::ExternalStackBoundTooLarge { input_index: 0, .. })
    ));

    Ok(())
}

#[simplex::unit]
fn stack_above_its_bound_is_refused(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    // Above the fixed parts of the stack, below the full stack
    let (_, mut prepared) = prepare_unit_spend(&context, 100)?;
    let digest = sha256::Hash::hash(&prepared.external_inputs()[0].1).to_byte_array();

    prepared.set_witness(
        0,
        SighashDigestWitness {
            digest,
            signature: Either::Left(()),
        },
    )?;

    assert!(matches!(
        wallet.finalize_prepared(&prepared),
        Err(WalletError::ExternalStackTooLarge {
            input_index: 0,
            max_stack_bytes: 100,
            ..
        })
    ));

    Ok(())
}
