# smplx-sdk

The `smplx-sdk` crate is a standalone set of modules of a larger [Smplx](https://github.com/BlockstreamResearch/smplx) framework that can be used separately to interact with Simplicity smart contracts.

It also streamlines building, signing, and broadcasting Simplicity transactions on Liquid and Bitcoin.

## Functionality

- `Wallet` - Finalize and sign transactions. With the `provider` feature, also broadcast transactions and discover the wallet's UTXOs.
- `Signer` - Parse BIP39 mnemonics, hold the private keys, derive the addresses, and sign.
- `Provider` - Connect to existing Elements or Bitcoin nodes via RPC or Esplora APIs to query UTXOs and broadcast transactions. Requires the `provider` feature.
- `Program` - Load and interact with Simplicity (`.simf`) smart contracts.
- `DraftTransaction` - Transaction under construction, made of `Utxo`, `PartialInput`, `ProgramInput`, and `PartialOutput`.
- `PreparedTransaction` - Transaction whose sighashes are final, waiting for the caller to set the witnesses the wallet can't make, such as hash-based signatures.

The `smplx-sdk` is generic over the target chain. The `smplx_sdk::elements` and `smplx_sdk::bitcoin` modules provide each target's types.

## Features

- `provider` (default) - The RPC and Esplora providers, with the wallet methods that need a provider: `send`, `broadcast`, `finalize`, `prepare`, `estimate`, and the UTXO queries.

The `provider` feature makes the SDK wasm-incompatible, so disable the feature for wasm builds. Without a provider, the wallet takes the fee rate explicitly through `finalize_strict`, `prepare_strict` and `estimate_strict`.

## Quick Start

Read the [Smplx README](https://github.com/BlockstreamResearch/smplx/blob/master/README.md).

## Disclaimer

Secure DeFi. On Bitcoin.
