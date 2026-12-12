use std::str::FromStr;

use bitcoincore_rpc::RpcApi;

use serde_json::Value;

use simplicityhl::simplicity::bitcoin::amount::{Amount, Denomination};
use simplicityhl::simplicity::bitcoin::{Address, Txid};

use crate::target::Bitcoin;
use crate::utils::sat2btc;

use super::core::NodeRpc;
use super::error::RpcError;

impl NodeRpc<Bitcoin> {
    /// Requests a new wallet address from the node, mapped to the provided label.
    ///
    /// # Errors
    /// Returns an `RpcError` if the node fails to generate an address.
    ///
    /// # Panics
    /// Panics if the returned string cannot be parsed into a valid `Address`.
    pub fn get_new_address(&self, label: &str) -> Result<Address, RpcError> {
        let addr = self.new_address(label)?;

        Ok(Address::from_str(&addr)
            .unwrap_or_else(|error| panic!("`getnewaddress` returned `{addr}`: {error}"))
            .assume_checked())
    }

    /// Instructs the node to transfer funds directly to the target address.
    ///
    /// # Errors
    /// Returns an `RpcError` if the node returns an error.
    ///
    /// # Panics
    /// Panics if the satoshi amount cannot be converted to a valid BTC amount, if the returned
    /// JSON value is not a string, or if the string cannot be parsed into a valid `Txid`.
    pub fn send_to_address(&self, address: &Address, satoshi: u64) -> Result<Txid, RpcError> {
        const METHOD: &str = "sendtoaddress";

        let btc = Amount::from_btc(sat2btc(satoshi))
            .expect("a satoshi amount is a valid BTC amount")
            .to_string_in(Denomination::Bitcoin);

        let r = self
            .inner
            .call::<Value>(METHOD, &[address.to_string().into(), btc.into()])?;
        let txid = r.as_str().expect("`sendtoaddress` returns a string");

        Ok(Txid::from_str(txid).unwrap_or_else(|error| panic!("`sendtoaddress` returned `{txid}`: {error}")))
    }
}
