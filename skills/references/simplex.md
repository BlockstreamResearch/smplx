# Simplex project and validation

Target toolchain: Simplex 0.2.0 / SimplicityHL 0.8.0. The binary is `simplex`, although the upstream repository is named `smplx` and Rust packages are `smplx-*`.

## Project layout

`Simplex.toml` (capital S; exact filename used by the pinned CLI):

```toml
[build]
src_dir = "./simf"
simf_files = ["*.simf"]
out_dir = "./src/artifacts"
```

Place the spending program in `simf/contract.simf`. Run `simplex build` in the project directory. For valid discovered source files, this command resolves/typechecks the source, compiles using default parameters, flattens imports, and emits Rust bindings plus `src/artifacts/metadata.json`. No chain daemon or network is required for a self-contained program. The metadata CMR uses default arguments, and is not the deployed CMR of a contract with real public keys. Instantiate with actual arguments to derive its deployment commitment/address.

**Check artifact coverage, not just the exit code.** Source discovery warns about files that its parser rejects; these warnings do not prove that every intended contract was built. Confirm that `metadata.json` contains every intended entrypoint and that its matching Rust binding exists. Missing coverage needs investigation even when the command exits successfully.

`simplex build` does not require a Cargo project when only generating artifacts. For a Rust SDK project, add these files:

```toml
# Cargo.toml
[package]
name = "contract-example"
version = "0.1.0"
edition = "2024"

[dependencies]
smplx-std = "=0.2.0"
```

```rust
// src/lib.rs
pub mod artifacts;
```

The Rust crate name exposed by `smplx-std` is `simplex`. Inspect the generated binding to get the actual program/argument/witness struct names and fields; the generator derives them from the source filename and witness names. Do not guess them. The binding embeds a flattened `.simf` program, supports instantiation with arguments, and supplies typed witness conversion.

`simplex init NAME` creates a Rust SDK project and fetches crates.io package-version metadata. For an offline setup, create the files above manually and ensure the Cargo dependencies are already cached. Self-contained jet-based predicates need no SimplicityHL `std` module dependency.

The initializer already writes `pub mod artifacts;` in `src/lib.rs`; keep that single declaration instead of appending another. The initializer supplies a sample `simf/p2pk.simf` and a dummy `tests/p2pk_test.rs` with `todo!()`. Remove or replace unused scaffolding. Run the build before cargo checks/tests so `src/artifacts` exists. Pin `smplx-std = "=0.2.0"`; the Rust crate exposed by that package is `simplex`.

## Imports when needed

Only exported symbols can be imported. Use `pub fn helper(...) { ... }` in a module file and `use crate::module::helper;` in the caller. A subdirectory module requires the matching `mod.simf`. Dependency imports use configured remappings in `[dependencies]`; installation happens separately before building. If using `std`, pin the SimplicityHL standard library revision and install it before going offline. Avoid dependencies for a handful of signature/hash/lock checks.

## Testing levels

- Build: `simplex build`. Confirm exit status, fresh artifacts, and an entry in metadata for every intended contract. Never accept an empty `sources` map for a project containing an entrypoint.
- Rust bindings: `cargo check` after building. Add `--offline` when dependencies are cached.
- Execution: instantiate a `simplicityhl::TemplateAst` with `Arguments`, resolve its `WitnessValues`, build an `ElementsEnv` with the spending transaction/UTXOs/CMR/control block/genesis hash, then execute the satisfied redeem node with `BitMachine`. Real Schnorr signatures must be calculated over that environment's `sig_all_hash`.
- Integration: Rust functions marked `#[simplex::test]` receive a `simplex::TestContext`; `simplex test` orchestrates local Elements/Electrs and requires the corresponding binaries/cargo dependencies. It may start services and is distinct from the offline build.
- Local behavior tests: ordinary Rust `#[test]` functions run under `simplex test --no-simplex --show-output` without starting Elements/Electrs. Dependencies must be cached for offline use. See [testing.md](testing.md) for test design and SDK examples.

Test valid and invalid signatures against actual transaction hashes. For multisig, enumerate all presence subsets; verify all present signatures, including a deliberately invalid extra signature. For a refund branch, test delay below/at/above the value, disabled/time sequences, old transaction versions, and unrelated delayed inputs. Document the absence of chain-height upper bounds rather than fabricating a test that claims to enforce one.
