use smplx_sdk::elements::ElementsNetwork;

use wasm_bindgen::prelude::*;

/// Resolves a network name to the Simplex SDK's network enum.
pub(crate) fn network_from_str(network: &str) -> Result<ElementsNetwork, JsError> {
    match network {
        "liquid" => Ok(ElementsNetwork::Liquid),
        "liquid-testnet" | "liquidtestnet" => Ok(ElementsNetwork::LiquidTestnet),
        "elements-regtest" | "elementsregtest" | "regtest" => Ok(ElementsNetwork::default_regtest()),
        other => Err(JsError::new(&format!("Unknown network: {other}"))),
    }
}
