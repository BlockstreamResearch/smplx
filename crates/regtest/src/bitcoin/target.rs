use smplx_sdk::bitcoin::{BitcoinNetwork, BitcoinRpc};
use smplx_sdk::target::Bitcoin;
use smplx_sdk::utils::btc2sat;

use crate::config::MAX_BITCOINS_ON_BITCOIN;
use crate::error::RegtestError;
use crate::target::RegtestTarget;

/// The bitcoins a regtest coinbase pays below the first halving, at height 150.
const COINBASE_BITCOINS: u64 = 50;
/// The confirmations a coinbase needs before the wallet can spend the coinbase.
const COINBASE_MATURITY: u64 = 100;

impl RegtestTarget for Bitcoin {
    const NODE_BIN: &'static str = "bitcoind-simplicity";
    const ELECTRS_BIN: &'static str = "electrs-bitcoin";
    // The plain electrs build predates `--zmq-addr`
    const ELECTRS_ZMQ: bool = false;
    // Not tried yet with the Simplicity fork of the node
    const WATERFALLS_NETWORK: Option<&'static str> = None;
    const CHAIN: &'static str = "regtest";
    const NODE_ARGS: &'static [&'static str] = &[
        "-regtest",
        // The indexer predates the block file XOR of Bitcoin Core 28
        "-blocksxor=0",
        "-vbparams=simplicity:-1:9223372036854775807",
        "-fallbackfee=0.0001",
        "-rest",
        "-minrelaytxfee=0",
        "-blockmintxfee=0",
        "-txindex=1",
        // Funding mines about 200 blocks in one call, and a disk sync for each can outlast the RPC timeout
        "-unsafesqlitesync=1",
        // Creating the wallet generates 1000 keys of each type by default
        "-keypool=1",
    ];

    fn regtest_network() -> BitcoinNetwork {
        BitcoinNetwork::Regtest
    }

    /// Mines only the coinbases `bitcoins` needs, plus one for the fee, and matures them.
    fn fund(rpc: &BitcoinRpc, address: &Self::Address, bitcoins: u64) -> Result<(), RegtestError> {
        if bitcoins > MAX_BITCOINS_ON_BITCOIN {
            return Err(RegtestError::TooManyBitcoins {
                bitcoins,
                max: MAX_BITCOINS_ON_BITCOIN,
            });
        }

        rpc.generate_blocks(bitcoins / COINBASE_BITCOINS + 1 + COINBASE_MATURITY)?;

        rpc.send_to_address(address, btc2sat(bitcoins))?;
        rpc.generate_blocks(1)?;

        Ok(())
    }
}
