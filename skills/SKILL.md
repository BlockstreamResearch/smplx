---
name: simplicityhl-simplex
description: Write, debug, and audit SimplicityHL contracts and Simplex projects for Liquid, including signatures, witnesses, timelocks, covenants, oracle messages, and asset conservation.
---

# SimplicityHL with Simplex

Write `.simf` spending conditions for Liquid using Simplex. SimplicityHL resembles Rust but has different syntax, types, and consensus semantics. Treat a contract as a predicate on a spending transaction: successful completion authorizes the spend; failed assertions reject it.

Run `simplex skill` to locate this complete skill package. Resolve `references/` relative to the returned directory, not the project directory.

For an audit, read [audit.md](references/audit.md). Start from the supplied intended behavior and existing source. Preserve the audited source while constructing counterexamples; do not replace an audit with implementing a different policy. Read language, timelock, or testing references only as needed for the relevant checks.

## Workflow

1. Initialize a real project with `simplex init NAME` when starting a project. Inspect the generated `Cargo.toml`, `src/lib.rs`, and tests together. Edit the existing scaffolding: the initializer already declares `pub mod artifacts;`, so do not append it again. Replace the generated dummy test and sample contract as needed. Identify deployment parameters (`param::NAME`), spend-time witnesses (`witness::NAME`), and the authorization conditions of each branch. Deployment keys must not come from an unbound witness. Preserve exact numeric thresholds and literal hashes.
2. Check that the requested behavior is expressible. The contract cannot read current chain height or UTXO age. Timelocks enforce transaction lower bounds via consensus, not an upper deadline. Explain any mismatch explicitly and label a closest implementation as an approximation.
3. Write a self-contained contract using jets for small predicates. Read [language.md](references/language.md) for syntax and signature/hash patterns. Read [timelocks.md](references/timelocks.md) for any height/delay logic. Read [simplex.md](references/simplex.md) for project files, imports, generated bindings, and testing.
4. Build with `simplex build` from the project directory. Fix diagnostics from the actual pinned compiler. Built-in aliases such as `Pubkey` and `Signature` already exist; do not redeclare them. Confirm the intended contract appears in generated metadata: source discovery warns about unparseable files. Read the artifact-coverage check in [simplex.md](references/simplex.md).
5. Write and run acceptance/rejection tests with the generated SDK bindings; see [testing.md](references/testing.md). Test real signatures and transaction environments, including mutations of signed fields. Establish fixture data before labeling a case positive or negative: compute a public-key hash rather than guessing whether it matches a supplied literal. Run `cargo check` after building to verify the generated Rust bindings. Use `--offline` only when dependencies are cached. Distinguish compilation, program execution and blockchain consensus validation.

Keep the implementation small. Prefer fixed tuple/array destructuring and small functions over speculative abstractions. Define callees before callers. Parameterize keys when the user has not supplied values. Do not invent live keys or private keys.

## Authorization

- `jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)` verifies a BIP340 Schnorr signature over the complete Simplicity transaction digest. It returns `()`, failing on an invalid signature. Do not use it as a boolean.
- A `Pubkey` is the 32-byte x-only key (`u256`); `Signature` is a 64-byte value (`[u8; 64]`). Hash a revealed key's 32 bytes, not a compressed 33-byte encoding.
- If the user asks for exactly N signatures, every present signature must verify and the count must equal N. An invalid present signature must reject, even if N other signatures verify. Do not replace equality with a minimum threshold.
- Use `Option<Signature>` for optional signatures and `Either<...>` to encode mutually exclusive spend paths. An explicit `match` is evaluated only on the chosen branch.

## Covenants and state

Transaction outputs can be constrained using jets such as `num_outputs`, `output_script_hash`, and `output_amount`; unwrap optional output values and compare at the correct bit width. Matching only a script hash does not preserve asset or amount. State is carried by UTXOs; changing it requires spending and creating an output with an enforced new commitment. Avoid adding output restrictions when the user requests only a signature gate.

Sources and pinned versions: [provenance.md](references/provenance.md). This bundle targets Simplex 0.2.0 with SimplicityHL 0.8.0. Its files are shipped with the CLI version that exposes them.
