use std::str::FromStr;

use bitcoincore_rpc::RpcApi;

use serde_json::Value;

use simplicityhl::simplicity::bitcoin::amount::{Amount, Denomination};
use simplicityhl::simplicity::bitcoin::{Address, Txid};

use crate::provider::rpc::core::NodeRpc;
use crate::provider::rpc::error::RpcError;
use crate::target::Bitcoin;

impl NodeRpc<Bitcoin> {
    /// Requests a new wallet address from the node, mapped to the provided label.
    ///
    /// # Errors
    /// Returns an `RpcError` if the node fails to generate an address or doesn't return a valid one.
    pub fn get_new_address(&self, label: &str) -> Result<Address, RpcError> {
        let addr = self.new_address(label)?;

        Address::from_str(&addr)
            .map(Address::assume_checked)
            .map_err(|_| RpcError::UnexpectedReturn("getnewaddress".into()))
    }

    /// Instructs the node to transfer funds directly to the target address.
    ///
    /// # Errors
    /// Returns an `RpcError` if the node returns an error or doesn't return a valid `Txid`.
    pub fn send_to_address(&self, address: &Address, satoshi: u64) -> Result<Txid, RpcError> {
        const METHOD: &str = "sendtoaddress";

        let btc = Amount::from_sat(satoshi).to_string_in(Denomination::Bitcoin);

        self.inner
            .call::<Value>(METHOD, &[address.to_string().into(), btc.into()])?
            .as_str()
            .and_then(|txid| Txid::from_str(txid).ok())
            .ok_or_else(|| RpcError::UnexpectedReturn(METHOD.into()))
    }
}
