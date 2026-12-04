![](https://github.com/user-attachments/assets/c4661df7-6101-4c46-9376-dedaeef8056b)

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Tests](https://github.com/BlockstreamResearch/smplx/actions/workflows/crates.yml/badge.svg?branch=master)](https://github.com/BlockstreamResearch/smplx/workflows/crates.yml)
[![Integration](https://github.com/BlockstreamResearch/smplx/actions/workflows/fixtures.yml/badge.svg?branch=master)](https://github.com/BlockstreamResearch/smplx/workflows/fixtures.yml)
[![Community](https://img.shields.io/endpoint?color=neon&logo=telegram&label=Chat&url=https%3A%2F%2Ftg.sumanjay.workers.dev%2Fsimplicity_community)](https://t.me/simplicity_community)

# Smplx

**A blazingly-fast, ux-first Simplicity development framework.**

## What

Simplex is a Rust-based, comprehensive development framework for [SimplicityHL](https://github.com/BlockstreamResearch/SimplicityHL) smart contracts, aiming to provide a rich tooling suite for implementing, testing, fuzz testing, and deploying smart contract on [Liquid](https://liquid.net/).

- CLI for managing Simplicity-based projects.
- SDK with essential SimplicityHL utilities.
- SimplicityHL contracts unit and fuzz testing suite.
- Liquid regtest for local integration testing.
- Extensive framework configuration.

> [!WARNING]
> The framework is at the extremely early stage of development, unforeseen breaking changes and critical bugs are expected.

## Installation

```bash
curl -L https://smplx.simplicity-lang.org | bash
simplexup
```

See the [simplexup manual](simplexup/README.md) for more details.

## Getting started

Add `smplx-std` dependency to cargo:

```bash
cargo add --dev smplx-std
```

Optionally, initialize a new project:

```bash
simplex init <name>
```

## Usage

Simplex is a zero-config framework. However, it requires a `simplex.toml` file to exist in the project root. The default configuration is the following:

```toml
# Simplex config

[build]
src_dir = "./simf"
simf_files = ["*.simf"]
out_dir = "./src/artifacts"

[dependencies]
some_dep = { git = "<git url>", path = "<or relative path>", <tag | rev | branch> = "<tag name | commit | branch name>", package = "<dir path>" } 

[regtest]
mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
bitcoins = 10_000_000
rpc_port = 18443
esplora_port = 3000
rpc_user = "user"
rpc_password = "password"

[test]
mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
bitcoins = 10_000_000
verbosity = 0 # 0 - none, 1 - debug, 2 - trace

[test.fuzz]
cases = 10000
seed = 12345 # random by default
network = "<Liquid, LiquidTestnet, ElementsRegtest>"

[test.esplora]
url = "<esplora url>"
network = "<Liquid, LiquidTestnet, ElementsRegtest>"

[test.rpc]
url = "<rpc url>"
username = "<rpc username>"
password = "<rpc password>"
```

Where:

- `build` (`simplex build` config)
  - `src_dir` - The simplicity contracts source directory.
  - `simf_files` - A glob pattern indicating which contracts are in scope.
  - `out_dir` - The output directory where contracts artifacts are generated.
- `dependencies` (`simplex install` config)
  - The list of SimplicityHL dependencies to install.
- `regtest` (`simplex regtest` config)
  - `mnemonic` - The signer's mnemonic regtest will send initial funds to.
  - `bitcoins` - Initial coins available to the signer.
  - `rpc_port` - The port Elements regtest node will listen on.
  - `esplora_port` - The port Electrs will listen on.
  - `rpc_user` - Elements regtest RPC username.
  - `rpc_password` - Elements regtest RPC password.
- `test` (`simplex test` config)
  - `mnemonic` - The signer's mnemonic internal regtest will send initial funds to.
  - `bitcoins` - Initial coins available to the signer.
  - `verbosity` - Simplicity pruning log level.
  - `fuzz`
    - `cases` - The number of fuzz iterations to do.
    - `seed` - The fuzzer random seed.
    - `network` - Esplora network type (`Liquid`, `LiquidTestnet`, `ElementsRegtest`).
  - `esplora`
    - `url` - Esplora API endpoint url.
    - `network` - Esplora network type (`Liquid`, `LiquidTestnet`, `ElementsRegtest`).
  - `rpc`
    - `url` - Elements RPC endpoint url.
    - `username` - Elements RPC username.
    - `password` - Elements RPC password.

### CLI

Simplex CLI provides the following commands:

- `simplex init` - Initializes a new Simplex project.
- `simplex config` - Prints the current config.
- `simplex install <dep>` - Installs SimplicityHL dependencies. Without a `<dep>` provided, installs everything listed in the `[dependencies]` config section. With one or more `<dep>` arguments, appends new entries to the config and then installs everything. The bare name `std` pins the latest `SimplicityHL` [standard library](https://github.com/BlockstreamResearch/simplicityhl-std) release.
- `simplex build` - Generates simplicity artifacts.
- `simplex regtest` - Spins up local Electrs + Elements nodes.
- `simplex test` - Runs Simplex tests. Provide a `--fuzz` flag to run Simplex fuzz tests.
- `simplex clean` - Cleans up generated artifacts and installed dependencies.
- `simplex fmt` - Formats SimplicityHL files according to the specified `simfmt.toml` or default [configuration](https://github.com/BlockstreamResearch/simfmt/blob/master/simfmt.toml).  
- `simplex skill` - Prints the absolute directory of the bundled agent skill, including its references. Works without a Simplex project or network access.

To view the available options, run the help command:

```bash
simplex -h
```

### Agent skill

Ask your coding agent to run `simplex skill` and read `SKILL.md` in the
returned directory. References are relative to that directory.

The CLI embeds `SKILL.md` and its references from the root [`skills/`](skills/)
directory at compile time using an explicit resource list in
[`skill.rs`](crates/cli/src/commands/skill.rs). Unlisted files, including local
caches and generated output, are excluded.

On first use, it extracts the bundle to `~/.simplex/skills/<content-hash>/` and
prints only the directory path. Later calls reuse the same files. The location
follows `simplexup`: `SIMPLEX_DIR` overrides `~/.simplex`, and otherwise
`XDG_CONFIG_HOME`, when set, replaces the home directory. Different bundled
contents use different directories, so changing the active CLI version also
selects its bundled skill. The command does not install the skill into an
agent's configuration.

Edit files in the root `skills/` directory and rebuild to update the bundle;
there is no second source copy to maintain. When adding a resource, add it to
the explicit list as well. If an extracted file is missing or
modified, the command reports the affected bundle directory. Remove that
directory and rerun `simplex skill` to restore the packaged files.

### Example

Check out the complete project examples in the `examples` directory to learn more.

## Contributing

We are open to any mind-blowing ideas! Please take a look at our [contributing guidelines](CONTRIBUTING.md) to get involved.

## Future work

- [x] SimplicityHL storage compatibility.
- [x] SimplicityHL dependencies management.
- [x] Fuzz testing for SimplicityHL contracts.
- [x] Browser compatibility.
- [ ] SDK support for taproot signer and custom descriptors.
- [ ] SimplicityHL contracts static analyzer.
- [ ] Test coverage reporting.
- [ ] Local regtest 10x speedup.
- [ ] Regtest cheat codes.
- [ ] Comprehensive documentation.

Check out the full roadmap [here](https://github.com/orgs/BlockstreamResearch/projects/3).

## License

The framework is released under the MIT License.
