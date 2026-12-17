![](https://github.com/user-attachments/assets/c4661df7-6101-4c46-9376-dedaeef8056b)

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Tests](https://github.com/BlockstreamResearch/smplx/actions/workflows/crates.yml/badge.svg?branch=master)](https://github.com/BlockstreamResearch/smplx/workflows/crates.yml)
[![Integration](https://github.com/BlockstreamResearch/smplx/actions/workflows/fixtures.yml/badge.svg?branch=master)](https://github.com/BlockstreamResearch/smplx/workflows/fixtures.yml)
[![Community](https://img.shields.io/endpoint?color=neon&logo=telegram&label=Chat&url=https%3A%2F%2Ftg.sumanjay.workers.dev%2Fsimplicity_community)](https://t.me/simplicity_community)

# Smplx

**A blazingly-fast, UX-first Simplicity development framework for Elements and Bitcoin.**

## What

Simplex is a Rust-based, comprehensive development framework for [SimplicityHL](https://github.com/BlockstreamResearch/SimplicityHL) smart contracts, aiming to provide a rich tooling suite for implementing, testing, fuzz testing, and deploying smart contracts on [Liquid](https://liquid.net/) and [Bitcoin Signet](https://signet.simplicity-lang.org/).

- CLI for managing Simplicity-based projects.
- SDK with essential SimplicityHL utilities.
- SimplicityHL contracts unit, integration, and fuzz testing suite.
- Liquid and Bitcoin regtest for local integration testing.
- Extensive framework configuration.

> [!WARNING]
> The framework is at an early stage of development: unforeseen breaking changes and critical bugs are expected.

## Installation

```bash
curl -L https://smplx.simplicity-lang.org | bash
simplexup
```

See the [simplexup manual](simplexup/README.md) for more details.

## Getting started

Add the `smplx-std` dependency to Cargo:

```bash
cargo add smplx-std
```

Optionally, initialize a new project:

```bash
simplex init <name> --target <elements|bitcoin>
```

## Usage

Simplex is a zero-config framework. However, it requires a `Simplex.toml` file to exist in the project root.

The example below keeps the default settings. Dependencies, regtest ports, fuzz options, and external providers are optional, so their examples are commented out.

```toml
# Simplex configuration.

[project]
target = "elements" # "elements" or "bitcoin".

# [lib]
# targets = ["elements", "bitcoin"] # If a project is a library, targets it supports. All by default.

[build]
src_dir = "simf"
simf_files = ["**/*.simf"]
out_dir = "src/artifacts"
unstable_features = [] # "imports", "enums" or "raw_hash".

[dependencies]
# my_lib = { path = "../my_lib" }
# std = { git = "https://github.com/BlockstreamResearch/simplicityhl-std.git", tag = "v0.2.0" }

[regtest]
mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
bitcoins = 5_000 # at most 7_400 on Bitcoin.
# Ports are assigned automatically. Authentication uses the node's cookie.
# rpc_port = 18443
# esplora_port = 3000
# rpc_user = "user"
# rpc_password = "password"
# auto_mine = true # mine as soon as transactions arrive.
# block_time = 60  # mine when 60 seconds pass without a block.
# waterfalls = true # also start Waterfalls. Elements only.
# waterfalls_port = 3102

[test]
mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
bitcoins = 5_000 # at most 7_400 on Bitcoin.
verbosity = "None" # "None", "Debug", or "Trace".

# [test.fuzz]
# cases = 10000
# seed = 12345 # random by default.
# network = "ElementsRegtest" # "Liquid", "LiquidTestnet", "ElementsRegtest"; or "BitcoinRegtest", "BitcoinSignet" on Bitcoin.

# [test.esplora]
# url = "http://localhost:3000"
# network = "ElementsRegtest" # "Liquid", "LiquidTestnet", "ElementsRegtest"; or "BitcoinRegtest", "BitcoinSignet" on Bitcoin.

# [test.rpc]
# url = "http://localhost:18443"
# username = "user"
# password = "password"
```

Where:

- `project`
  - `target` - The chain the project targets, `"elements"` (the default) or `"bitcoin"`. Network names in `test` must belong to that target.
- `lib` (read when the project is a dependency)
  - `targets` - If the project is a library, targets it supports. All by default.
- `build` (`simplex build` config)
  - `src_dir` - The Simplicity contracts source directory.
  - `simf_files` - A list of glob patterns indicating which contracts are in scope.
  - `out_dir` - The output directory where contract artifacts are generated.
  - `unstable_features` - The unstable SimplicityHL features the sources require. None by default.
- `dependencies` (`simplex install` config)
  - The list of SimplicityHL dependencies to install. Each entry uses either `path` or `git` as its source.
    - A Git dependency can select one `tag`, `rev`, or `branch`. An optional `package` field selects the repository subdirectory containing `Simplex.toml`.
- `regtest` (`simplex regtest` config)
  - `mnemonic` - The wallet's mnemonic regtest will send initial funds to.
  - `bitcoins` - Initial coins available to the wallet, 5000 by default and at most 7400 on Bitcoin.
  - `rpc_port` - Optional fixed node RPC port. A port is assigned automatically when omitted.
  - `esplora_port` - Optional fixed Electrs HTTP port. A port is assigned automatically when omitted.
  - `rpc_user` and `rpc_password` - Optional node RPC credentials. Set both to use username/password authentication instead of the node's cookie, also for Waterfalls.
  - `auto_mine` - Mines a block as soon as transactions arrive in the mempool. Off by default.
  - `block_time` - Optional number of seconds from the tip, after which a new block is mined.
  - `waterfalls` - Also starts Waterfalls, the indexer LWK wallets query for their UTXOs, with CORS headers for web wallets. Elements only, off by default.
  - `waterfalls_port` - Optional fixed Waterfalls HTTP port on `127.0.0.1`. A port is assigned automatically when omitted.
- `test` (`simplex test` config)
  - `mnemonic` - The wallet's mnemonic internal regtest will send initial funds to.
  - `bitcoins` - Initial coins available to the wallet, 5000 by default and at most 7400 on Bitcoin.
  - `verbosity` - Simplicity execution log level (`"None"`, `"Debug"`, or `"Trace"`).
  - `fuzz`
    - `cases` - The number of fuzz iterations to do.
    - `seed` - The fuzzer random seed.
    - `network` - Network type for local fuzz transactions (`Liquid`, `LiquidTestnet`, `ElementsRegtest`; or `BitcoinRegtest`, `BitcoinSignet` on Bitcoin).
  - `esplora`
    - `url` - Esplora API endpoint URL.
    - `network` - Esplora network type (`Liquid`, `LiquidTestnet`, `ElementsRegtest`; or `BitcoinRegtest`, `BitcoinSignet` on Bitcoin).
  - `rpc`
    - `url` - Node RPC endpoint URL.
    - `username` - Node RPC username.
    - `password` - Node RPC password.

### Targets

Simplex supports Elements and Bitcoin, selected with `target = "elements"` or `target = "bitcoin"` in the `[project]` section. Both targets share one API: import the types from `simplex::elements` or `simplex::bitcoin`, without changing the rest of the code:

```rust
// On Elements: use simplex::elements::{DraftTransaction, TestContext};
use simplex::bitcoin::{DraftTransaction, TestContext};

#[simplex::test]
fn spends_a_contract(context: TestContext) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let dt = DraftTransaction::new();

    wallet.broadcast(&dt)?.wait()?;

    Ok(())
}
```

Bitcoin has no assets, issuance, or confidential transactions, and Bitcoin contracts can't use Elements-specific jets. If your project is a library, list its supported targets in `[lib] targets`.

### CLI

Simplex CLI provides the following commands:

- **`simplex init`**

Initializes a new Simplex project. Provide the `--target` flag to target `elements` or `bitcoin`. Without the flag, the project targets Elements.

- **`simplex config`**

Prints the current config.

- **`simplex install <dep>`**

Installs SimplicityHL dependencies. Without a `<dep>` provided, installs everything listed in the `[dependencies]` config section. With one or more `<dep>` arguments, appends new entries to the config and then installs everything.

The bare name `std` references the latest SimplicityHL [standard library](https://github.com/BlockstreamResearch/simplicityhl-std) release.

- **`simplex build`**

Generates Simplicity artifacts: compiles the contracts selected in `[build]` for the project's target and writes their Rust bindings to `out_dir`.

Unstable SimplicityHL features, such as `imports`, must be enabled in `[build] unstable_features`. The project and its dependencies are flattened into one program, so a feature enabled by any package applies to the whole project.

- **`simplex regtest`**

Spins up a local node and Electrs indexer for the project's target: `elementsd` and `electrs` on Elements, `bitcoind-simplicity` and `electrs-bitcoin` on Bitcoin.

Provide the `--target` flag to override the config. Without `auto_mine` or `block_time` (or the `--auto-mine` and `--block-time` flags), only transactions sent through Simplex get mined.

With `waterfalls` (or the `--waterfalls` flag), Waterfalls also indexes the Elements node, so LWK wallets, such as a web app, can query it like a Waterfalls server of Liquid.

- **`simplex test`**

Runs Simplex unit, integration, and fuzz tests. By default, runs the `#[simplex::test]` integration tests and the `#[simplex::unit]` tests. Provide a `--unit` flag to run only unit tests, a `--fuzz` flag to run only `#[simplex::fuzz]` tests, or `--no-simplex` to run plain Rust tests.

Each integration test gets its own regtest node, or uses the network set in `[test.esplora]`. Unit and fuzz tests execute programs locally on the Bit Machine, without a node. Add `-v` or `-vv` to log program execution.

- **`simplex clean`**

Cleans up generated artifacts. Add `--all` to also remove installed dependencies. Other directories in `deps`, such as `path` libraries, are kept.

- **`simplex fmt`**

Formats SimplicityHL files according to the specified `simfmt.toml` or default [configuration](https://github.com/BlockstreamResearch/simfmt/blob/master/simfmt.toml).

To view the available options, run the help command:

```bash
simplex -h
```

### Example

Check out the complete example projects to learn more: [`examples/elements`](examples/elements) for Elements and [`examples/bitcoin`](examples/bitcoin) for Bitcoin.

## Contributing

We are open to any mind-blowing ideas! Please take a look at our [contributing guidelines](CONTRIBUTING.md) to get involved.

## Future work

- [x] SimplicityHL storage compatibility.
- [x] SimplicityHL dependencies management.
- [x] Fuzz testing for SimplicityHL contracts.
- [x] Browser compatibility.
- [x] Bitcoin support.
- [ ] SDK support for Taproot signer and custom descriptors.
- [ ] SimplicityHL contracts static analyzer.
- [ ] Test coverage reporting.
- [ ] Local regtest 10x speedup.
- [ ] Regtest cheat codes.
- [ ] Comprehensive documentation.

Check out the full [roadmap here](https://github.com/orgs/BlockstreamResearch/projects/3).

## License

The framework is released under the MIT License.
