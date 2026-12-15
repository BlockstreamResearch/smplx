use smplx_sdk::bitcoin::BitcoinNetwork;

use wasm_bindgen::prelude::*;

/// Resolves a network name to the Simplex SDK's Bitcoin network enum.
pub(crate) fn network_from_str(network: &str) -> Result<BitcoinNetwork, JsError> {
    match network {
        "signet" | "bitcoin-signet" | "bitcoinsignet" => Ok(BitcoinNetwork::Signet),
        "regtest" | "bitcoin-regtest" | "bitcoinregtest" => Ok(BitcoinNetwork::Regtest),
        other => Err(JsError::new(&format!("Unknown network: {other}"))),
    }
}
