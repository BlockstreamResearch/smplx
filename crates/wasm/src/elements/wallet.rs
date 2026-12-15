use simplicityhl::elements::{Transaction, encode};

use smplx_sdk::target::Elements;

use wasm_bindgen::prelude::*;

use crate::signed_transaction::SignedTransaction;
use crate::wallet::GenericWallet;

use super::draft_transaction::DraftTransaction;
use super::network::network_from_str;
use super::prepared_transaction::PreparedTransaction;

/// A wallet that understands how to work with Simplicity on Elements.
#[wasm_bindgen(js_namespace = elements)]
pub struct Wallet {
    inner: GenericWallet<Elements>,
}

#[wasm_bindgen(js_namespace = elements)]
impl Wallet {
    /// Creates a wallet from an account mnemonic.
    ///
    /// # Errors
    /// Returns an error if the network name is unknown or the mnemonic doesn't parse.
    #[wasm_bindgen(constructor)]
    pub fn new(mnemonic: &str, network: &str) -> Result<Wallet, JsError> {
        Ok(Self {
            inner: GenericWallet::new(mnemonic, network_from_str(network)?)?,
        })
    }

    /// The WPKH address of the wallet's own key.
    #[wasm_bindgen(js_name = address)]
    #[must_use]
    pub fn address(&self) -> String {
        self.inner.address()
    }

    /// The confidential WPKH address of the wallet's own key.
    #[wasm_bindgen(js_name = confidentialAddress)]
    #[must_use]
    pub fn confidential_address(&self) -> String {
        self.inner.wallet.get_confidential_address().to_string()
    }

    /// The x-only public key used for Schnorr and taproot, as lowercase hex.
    #[wasm_bindgen(js_name = schnorrPublicKey)]
    #[must_use]
    pub fn schnorr_public_key(&self) -> String {
        self.inner.schnorr_public_key()
    }

    /// The compressed public key used for native inputs, as lowercase hex.
    #[wasm_bindgen(js_name = ecdsaPublicKey)]
    #[must_use]
    pub fn ecdsa_public_key(&self) -> String {
        self.inner.ecdsa_public_key()
    }

    /// The scriptPubKey of the wallet's own address, as lowercase hex.
    #[wasm_bindgen(js_name = scriptPubKeyHex)]
    #[must_use]
    pub fn script_pubkey_hex(&self) -> String {
        self.inner.script_pubkey_hex()
    }

    /// The blinding public key, as lowercase hex.
    #[wasm_bindgen(js_name = blindingPublicKey)]
    #[must_use]
    pub fn blinding_public_key(&self) -> String {
        hex::encode(self.inner.wallet.get_blinding_public_key().to_bytes())
    }

    /// The fee `finalizeStrict` would pay for an assembled transaction at `fee_rate` sats/kvb, in
    /// satoshis.
    ///
    /// # Errors
    /// Returns an error if the transaction cannot be completed or a program rejects the spend.
    #[wasm_bindgen(js_name = estimateStrict)]
    pub fn estimate_strict(&self, dt: &DraftTransaction, fee_rate: f32) -> Result<u64, JsError> {
        self.inner.estimate_strict(&dt.inner, fee_rate)
    }

    /// Blinds, signs and finalizes an assembled transaction, adding a change output and a fee
    /// output at `fee_rate` sats/kvb.
    ///
    /// # Errors
    /// Returns an error if the transaction cannot be balanced, blinded, signed or finalized.
    #[wasm_bindgen(js_name = finalizeStrict)]
    pub fn finalize_strict(&self, dt: &DraftTransaction, fee_rate: f32) -> Result<SignedTransaction, JsError> {
        let (transaction, fee_sats) = self.inner.finalize_strict(&dt.inner, fee_rate)?;

        Ok(Self::signed(&transaction, fee_sats))
    }

    /// Blinds, signs and finalizes an assembled transaction with no change output, paying its
    /// whole policy-asset surplus as the fee.
    ///
    /// The surplus must cover the fee `estimateStrictFee` returns at the same `fee_rate`. The fee
    /// paid is the inputs minus the outputs, so it is known before signing.
    ///
    /// # Errors
    /// Returns an error if the surplus is below that fee, or if the transaction cannot be
    /// balanced, blinded, signed or finalized.
    #[wasm_bindgen(js_name = finalizeStrictFee)]
    pub fn finalize_strict_fee(&self, dt: &DraftTransaction, fee_rate: f32) -> Result<SignedTransaction, JsError> {
        let (transaction, fee_sats) = self.inner.finalize_strict_fee(&dt.inner, fee_rate)?;

        Ok(Self::signed(&transaction, fee_sats))
    }

    /// Completes an assembled transaction as `finalizeStrict` does and prepares it for the caller
    /// to set each external witness: blinds, signs the native inputs and finalizes every other program
    /// input.
    ///
    /// # Errors
    /// Returns the errors of `finalizeStrict`, except those of the external programs.
    #[wasm_bindgen(js_name = prepareStrict)]
    pub fn prepare_strict(&self, dt: &DraftTransaction, fee_rate: f32) -> Result<PreparedTransaction, JsError> {
        Ok(PreparedTransaction {
            inner: self.inner.prepare_strict(&dt.inner, fee_rate)?,
        })
    }

    /// Completes an assembled transaction as `finalizeStrictFee` does and prepares it for the
    /// caller to set each external witness, as `prepareStrict` does.
    ///
    /// # Errors
    /// Returns the errors of `finalizeStrictFee`, except those of the external programs.
    #[wasm_bindgen(js_name = prepareStrictFee)]
    pub fn prepare_strict_fee(&self, dt: &DraftTransaction, fee_rate: f32) -> Result<PreparedTransaction, JsError> {
        Ok(PreparedTransaction {
            inner: self.inner.prepare_strict_fee(&dt.inner, fee_rate)?,
        })
    }

    /// Finalizes a prepared transaction once every external witness is set. Puts the wallet's
    /// Schnorr signature into each external witness that has a `programSignature`, then runs each
    /// external program. Leaves `prepared` as it was, so a failed call can be retried after
    /// another `setWitness`.
    ///
    /// # Errors
    /// Returns an error if an external witness was never set, a program rejects its witness, or a
    /// final witness stack is above its bound.
    #[wasm_bindgen(js_name = finalizePrepared)]
    pub fn finalize_prepared(&self, prepared: &PreparedTransaction) -> Result<SignedTransaction, JsError> {
        let (transaction, fee_sats) = self.inner.finalize_prepared(&prepared.inner)?;

        Ok(Self::signed(&transaction, fee_sats))
    }

    /// The fee `finalizeStrictFee` needs an assembled transaction to pay on `network` at
    /// `fee_rate` sats/kvb. Needs no key, so it can price a spend before the wallet is unlocked.
    ///
    /// Every program input runs with its signature checks passing, and every signature is
    /// measured at the largest size the wallet makes. Returns the fee even if the transaction's
    /// surplus can't cover the fee.
    ///
    /// # Errors
    /// Returns an error if the network name is unknown, an input's amount is unknown, an input is
    /// spent twice, a confidential input has no blinded output, or a program rejects the spend.
    #[wasm_bindgen(js_name = estimateStrictFee)]
    pub fn estimate_strict_fee(dt: &DraftTransaction, network: &str, fee_rate: f32) -> Result<u64, JsError> {
        GenericWallet::estimate_strict_fee(&dt.inner, &network_from_str(network)?, fee_rate)
    }

    fn signed(transaction: &Transaction, fee_sats: u64) -> SignedTransaction {
        SignedTransaction::new(
            encode::serialize_hex(transaction),
            transaction.txid().to_string(),
            fee_sats,
        )
    }
}
