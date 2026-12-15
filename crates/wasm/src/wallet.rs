use bip39::Mnemonic;

use smplx_sdk::target::Target;
use smplx_sdk::transaction::{AddressTrait, ScriptTrait};
use smplx_sdk::wallet::Wallet as SdkWallet;

use wasm_bindgen::prelude::*;

use crate::transaction_builder::GenericTransactionBuilder;

/// A wallet on target `T`, behind the `Wallet` class of each target.
pub(crate) struct GenericWallet<T: Target> {
    pub(crate) wallet: SdkWallet<T>,
}

impl<T: Target> GenericWallet<T> {
    pub(crate) fn new(mnemonic: &str, network: T::Network) -> Result<Self, JsError> {
        mnemonic
            .parse::<Mnemonic>()
            .map_err(|e| JsError::new(&format!("Invalid mnemonic: {e}")))?;

        Ok(Self {
            wallet: SdkWallet::from_mnemonic(mnemonic, network),
        })
    }

    pub(crate) fn address(&self) -> String {
        self.wallet.get_address().to_string()
    }

    pub(crate) fn schnorr_public_key(&self) -> String {
        hex::encode(self.wallet.get_schnorr_public_key().serialize())
    }

    pub(crate) fn ecdsa_public_key(&self) -> String {
        hex::encode(self.wallet.get_ecdsa_public_key().to_bytes())
    }

    pub(crate) fn script_pubkey_hex(&self) -> String {
        hex::encode(self.wallet.get_address().script_pubkey().as_bytes())
    }

    pub(crate) fn estimate_strict(
        &self,
        builder: &GenericTransactionBuilder<T>,
        fee_rate: f32,
    ) -> Result<u64, JsError> {
        self.wallet
            .estimate_strict(&builder.transaction, fee_rate)
            .map_err(|e| JsError::new(&format!("Could not estimate the transaction fee: {e}")))
    }

    pub(crate) fn finalize_strict(
        &self,
        builder: &GenericTransactionBuilder<T>,
        fee_rate: f32,
    ) -> Result<(T::Transaction, u64), JsError> {
        self.wallet
            .finalize_strict(&builder.transaction, fee_rate)
            .map_err(|e| JsError::new(&format!("Could not finalize the transaction: {e}")))
    }

    pub(crate) fn finalize_strict_fee(
        &self,
        builder: &GenericTransactionBuilder<T>,
        fee_rate: f32,
    ) -> Result<(T::Transaction, u64), JsError> {
        self.wallet
            .finalize_strict_fee(&builder.transaction, fee_rate)
            .map_err(|e| JsError::new(&format!("Could not finalize the transaction: {e}")))
    }

    pub(crate) fn estimate_strict_fee(
        builder: &GenericTransactionBuilder<T>,
        network: &T::Network,
        fee_rate: f32,
    ) -> Result<u64, JsError> {
        SdkWallet::estimate_strict_fee(&builder.transaction, network, fee_rate)
            .map_err(|e| JsError::new(&format!("Could not estimate the transaction fee: {e}")))
    }
}
