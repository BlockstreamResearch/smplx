# Testing contracts with Simplex

Use the generated SDK bindings to instantiate contracts with deployment arguments and supply spend-time witnesses. Inspect the generated types instead of guessing their names or encoding. The matching repository's `examples/basic/tests/basic_test.rs` shows funding a contract, constructing a `FinalTransaction`, adding a `ProgramInput` and requesting a `ProgramSignature`. Its confidential and fuzz tests demonstrate additional SDK workflows.

## Choose the test environment

- `simplex build` compiles the contract and generates Rust bindings. Confirm that metadata contains every intended entrypoint.
- `cargo check` checks the generated bindings. Offline use requires cached dependencies.
- `simplex test --no-simplex --show-output` runs ordinary Rust `#[test]` functions without starting Elements/Electrs. Such tests validate execution only if they actually execute the contract in an Elements transaction environment.
- `#[simplex::test]` functions receive a `simplex::TestContext`. Run them with `simplex test` for funded transactions, signing, broadcasting and confirmation through the local Elements/Electrs services.

Remove or replace the initializer's `todo!()` dummy test. A successful build or an empty test suite does not establish authorization behavior.

## Exercise the spending predicate

Include a valid case for every authorized path. Require rejected spends to fail for the intended policy check; malformed witness encodings and missing arguments do not prove a signature or arithmetic restriction works.

- **Signatures:** use real Schnorr signatures over the transaction's Simplicity digest. Test wrong keys, invalid signatures and changes to signed transaction fields. For optional multisig, enumerate signature-presence subsets and invalidate present signatures, including an extra signature beyond the threshold.
- **Key hashes:** compute the hash of the revealed 32-byte x-only key. Explicitly check that a negative test's hash differs from that value; do not guess which deterministic test key matches a supplied literal.
- **Timelocks:** test below, at and above the threshold, final/disabled/time sequence flags, old transaction versions and another input's delay. Program execution checks transaction fields; actual UTXO age and block inclusion require node validation.
- **Covenants:** construct the actual output scripts, assets, amounts and commitments. An environment with synthetic empty outputs cannot establish a value-preservation or successor-state property.

Keep compilation, witness satisfaction, program execution and node consensus results distinct. Report which stage rejected a negative case and any validation that could not run.
