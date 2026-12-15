use bip39::Mnemonic;

use smplx_sdk::target::Target;
use smplx_sdk::transaction::{AddressTrait, ScriptTrait};
use smplx_sdk::wallet::Wallet as SdkWallet;

use wasm_bindgen::prelude::*;

use crate::draft_transaction::GenericDraftTransaction;
use crate::prepared_transaction::GenericPreparedTransaction;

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

    pub(crate) fn estimate_strict(&self, dt: &GenericDraftTransaction<T>, fee_rate: f32) -> Result<u64, JsError> {
        self.wallet
            .estimate_strict(&dt.transaction, fee_rate)
            .map_err(|e| JsError::new(&format!("Could not estimate the transaction fee: {e}")))
    }

    pub(crate) fn finalize_strict(
        &self,
        dt: &GenericDraftTransaction<T>,
        fee_rate: f32,
    ) -> Result<(T::Transaction, u64), JsError> {
        self.wallet
            .finalize_strict(&dt.transaction, fee_rate)
            .map_err(|e| JsError::new(&format!("Could not finalize the transaction: {e}")))
    }

    pub(crate) fn finalize_strict_fee(
        &self,
        dt: &GenericDraftTransaction<T>,
        fee_rate: f32,
    ) -> Result<(T::Transaction, u64), JsError> {
        self.wallet
            .finalize_strict_fee(&dt.transaction, fee_rate)
            .map_err(|e| JsError::new(&format!("Could not finalize the transaction: {e}")))
    }

    pub(crate) fn prepare_strict(
        &self,
        dt: &GenericDraftTransaction<T>,
        fee_rate: f32,
    ) -> Result<GenericPreparedTransaction<T>, JsError> {
        self.wallet
            .prepare_strict(&dt.transaction, fee_rate)
            .map(GenericPreparedTransaction::new)
            .map_err(|e| JsError::new(&format!("Could not prepare the transaction: {e}")))
    }

    pub(crate) fn prepare_strict_fee(
        &self,
        dt: &GenericDraftTransaction<T>,
        fee_rate: f32,
    ) -> Result<GenericPreparedTransaction<T>, JsError> {
        self.wallet
            .prepare_strict_fee(&dt.transaction, fee_rate)
            .map(GenericPreparedTransaction::new)
            .map_err(|e| JsError::new(&format!("Could not prepare the transaction: {e}")))
    }

    pub(crate) fn finalize_prepared(
        &self,
        prepared: &GenericPreparedTransaction<T>,
    ) -> Result<(T::Transaction, u64), JsError> {
        self.wallet
            .finalize_prepared(&prepared.prepared)
            .map_err(|e| JsError::new(&format!("Could not finalize the transaction: {e}")))
    }

    pub(crate) fn estimate_strict_fee(
        dt: &GenericDraftTransaction<T>,
        network: &T::Network,
        fee_rate: f32,
    ) -> Result<u64, JsError> {
        SdkWallet::estimate_strict_fee(&dt.transaction, network, fee_rate)
            .map_err(|e| JsError::new(&format!("Could not estimate the transaction fee: {e}")))
    }
}
