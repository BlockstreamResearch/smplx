use smplx_sdk::elements::{ElementsNetwork, ElementsRpc};
use smplx_sdk::target::Elements;
use smplx_sdk::utils::btc2sat;

use crate::error::RegtestError;
use crate::target::RegtestTarget;

impl RegtestTarget for Elements {
    const NODE_BIN: &'static str = "elementsd";
    const ELECTRS_BIN: &'static str = "electrs";
    const ELECTRS_ZMQ: bool = true;
    const WATERFALLS_NETWORK: Option<&'static str> = Some("elements-regtest");
    const CHAIN: &'static str = "liquidregtest";
    const NODE_ARGS: &'static [&'static str] = &[
        "-chain=liquidregtest",
        "-fallbackfee=0.0001",
        "-dustrelayfee=0.00000001",
        "-acceptdiscountct=1",
        "-rest",
        "-evbparams=simplicity:-1:::",
        "-minrelaytxfee=0",
        "-blockmintxfee=0",
        "-txindex=1",
        "-validatepegin=0",
        "-initialfreecoins=2100000000000000",
        "-listen=1",
        "-multi_data_permitted",
    ];

    fn regtest_network() -> ElementsNetwork {
        ElementsNetwork::default_regtest()
    }

    /// Sweeps the `initialfreecoins` of the genesis block into the node's wallet first.
    fn fund(rpc: &ElementsRpc, address: &Self::Address, bitcoins: u64) -> Result<(), RegtestError> {
        rpc.generate_blocks(1)?;
        rpc.rescan_blockchain(None, None)?;
        rpc.sweep_initialfreecoins()?;
        rpc.generate_blocks(100)?;

        rpc.send_to_address(address, btc2sat(bitcoins), None)?;
        rpc.generate_blocks(1)?;

        Ok(())
    }
}
