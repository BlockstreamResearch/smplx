use std::fmt::{Debug, Formatter};

use simplicityhl::elements::{AssetId, OutPoint, Script, TxOut, TxOutSecrets};

use crate::transaction::UtxoError;

/// An unspent output: its outpoint, the output itself, and its unblinded secrets if it is
/// confidential.
///
/// `Utxo::default()` is a zero-value explicit output of the all-zero asset, locked by an empty
/// script, at the null outpoint.
///
/// `Debug` doesn't print the secrets.
#[derive(Clone)]
pub struct Utxo {
    /// Where the output is: the transaction that created it and its index there.
    pub outpoint: OutPoint,
    /// The output.
    pub txout: TxOut,
    /// The unblinded asset, amount and blinding factors, for a confidential output that has been
    /// unblinded. `None` for an explicit output and for a confidential one that hasn't been
    /// unblinded.
    pub secrets: Option<TxOutSecrets>,
}

impl Debug for Utxo {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Utxo")
            .field("outpoint", &self.outpoint)
            .field("txout", &self.txout)
            .field("secrets", &self.secrets.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

impl Default for Utxo {
    fn default() -> Self {
        Self::explicit(OutPoint::default(), Script::new(), 0, AssetId::default())
    }
}

impl Utxo {
    /// Creates a UTXO with an explicit amount and asset, locked by `script`.
    #[must_use]
    pub fn explicit(outpoint: OutPoint, script: Script, amount: u64, asset: AssetId) -> Self {
        let mut txout = TxOut::new_fee(amount, asset);
        txout.script_pubkey = script;

        Self {
            outpoint,
            txout,
            secrets: None,
        }
    }

    /// Checks if both the asset and the amount are explicit.
    #[must_use]
    pub fn is_explicit(&self) -> bool {
        self.txout.asset.is_explicit() && self.txout.value.is_explicit()
    }

    /// Checks if the asset or the amount is blinded. This is still true once the UTXO has
    /// `secrets`.
    #[must_use]
    pub fn is_confidential(&self) -> bool {
        self.txout.asset.is_confidential() || self.txout.value.is_confidential()
    }

    /// Retrieves the explicit `AssetId` from the transaction output (`txout`).
    ///
    /// # Panics
    /// This function will panic if the UTXO's asset is confidential.
    #[must_use]
    pub fn explicit_asset(&self) -> AssetId {
        self.txout.asset.explicit().expect("The UTXO's asset is not explicit")
    }

    /// Retrieves the explicit amount contained within the transaction output (UTXO).
    ///
    /// # Panics
    /// This function will panic if the UTXO's amount is confidential.
    #[must_use]
    pub fn explicit_amount(&self) -> u64 {
        self.txout.value.explicit().expect("The UTXO's amount is not explicit")
    }

    /// Retrieves the unblinded `AssetId` from `secrets`.
    ///
    /// # Panics
    /// Panics if `secrets` is `None`, which is the case for an explicit UTXO and for a
    /// confidential one that hasn't been unblinded.
    #[must_use]
    pub fn unblinded_asset(&self) -> AssetId {
        self.secrets.expect("The UTXO is not unblinded").asset
    }

    /// Retrieves the unblinded amount from `secrets`.
    ///
    /// # Panics
    /// Panics if `secrets` is `None`, which is the case for an explicit UTXO and for a
    /// confidential one that hasn't been unblinded.
    #[must_use]
    pub fn unblinded_amount(&self) -> u64 {
        self.secrets.expect("The UTXO is not unblinded").value
    }

    /// Retrieves the asset ID from unblinding secrets or the explicit output field.
    ///
    /// # Errors
    /// Returns `UtxoError::UnknownAsset` if the asset is confidential or null and
    /// no unblinding secrets are available.
    pub fn asset(&self) -> Result<AssetId, UtxoError> {
        self.secrets
            .map(|secrets| secrets.asset)
            .or_else(|| self.txout.asset.explicit())
            .ok_or(UtxoError::UnknownAsset(self.outpoint))
    }

    /// Retrieves the amount from unblinding secrets or the explicit output field.
    ///
    /// # Errors
    /// Returns `UtxoError::UnknownAmount` if the value is confidential or null and
    /// no unblinding secrets are available.
    pub fn amount(&self) -> Result<u64, UtxoError> {
        self.secrets
            .map(|secrets| secrets.value)
            .or_else(|| self.txout.value.explicit())
            .ok_or(UtxoError::UnknownAmount(self.outpoint))
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::elements::Txid;
    use simplicityhl::elements::confidential::{Asset, Value};
    use simplicityhl::elements::confidential::{AssetBlindingFactor, ValueBlindingFactor};
    use simplicityhl::elements::secp256k1_zkp::Secp256k1;

    use crate::elements::{ElementsNetwork, Wallet};

    use crate::utils::TEST_MNEMONIC;

    use super::*;

    #[test]
    fn explicit_and_unblinded_accessors_select_the_right_values() {
        let asset = AssetId::from_byte_array([1; 32]);
        let explicit = Utxo {
            outpoint: OutPoint::default(),
            txout: TxOut {
                asset: Asset::Explicit(asset),
                value: Value::Explicit(42),
                ..Default::default()
            },
            secrets: None,
        };

        assert_eq!(explicit.asset(), Ok(asset));
        assert_eq!(explicit.amount(), Ok(42));

        let unblinded = Utxo {
            outpoint: OutPoint::default(),
            txout: TxOut::default(),
            secrets: Some(TxOutSecrets::new(
                asset,
                AssetBlindingFactor::zero(),
                99,
                ValueBlindingFactor::zero(),
            )),
        };

        assert_eq!(unblinded.unblinded_asset(), asset);
        assert_eq!(unblinded.unblinded_amount(), 99);
        assert_eq!(unblinded.asset(), Ok(asset));
        assert_eq!(unblinded.amount(), Ok(99));
    }

    fn explicit(network: &ElementsNetwork, amount: u64) -> Utxo {
        let wallet = Wallet::from_mnemonic(TEST_MNEMONIC, *network);

        Utxo {
            outpoint: OutPoint::new(Txid::from_byte_array(Default::default()), 0),
            txout: TxOut {
                script_pubkey: wallet.get_address().script_pubkey(),
                ..TxOut::new_fee(amount, network.policy_asset())
            },
            secrets: None,
        }
    }

    #[test]
    fn unresolved_utxo_accessors_do_not_panic() {
        let network = ElementsNetwork::default_regtest();

        let mixed = {
            let asset_bf = AssetBlindingFactor::new(&mut bip39::rand::thread_rng());

            let mut utxo = explicit(&network, 600);
            utxo.txout.asset = Asset::new_confidential(&Secp256k1::new(), network.policy_asset(), asset_bf);

            // An explicit value has no rangeproof to rewind for the asset blinding factor.
            assert!(utxo.txout.witness.rangeproof.is_empty());

            utxo
        };

        let null_asset = {
            let mut utxo = explicit(&network, 600);
            utxo.txout.asset = Asset::Null;

            utxo
        };

        for utxo in [mixed, null_asset] {
            assert_eq!(utxo.asset(), Err(UtxoError::UnknownAsset(utxo.outpoint)));
        }
    }

    #[test]
    fn unresolved_utxo_value_does_not_panic() {
        let network = ElementsNetwork::default_regtest();

        let mut utxo = explicit(&network, 600);
        utxo.txout.value = Value::Null;

        assert_eq!(utxo.amount(), Err(UtxoError::UnknownAmount(utxo.outpoint)));
    }

    #[test]
    fn known_secrets_resolve_an_asset_only_commitment() {
        let asset = AssetId::from_byte_array(Default::default());
        let asset_bf = AssetBlindingFactor::new(&mut bip39::rand::thread_rng());

        let mut utxo = Utxo {
            outpoint: OutPoint::new(Txid::from_byte_array(Default::default()), 0),
            txout: TxOut {
                asset: Asset::new_confidential(&Secp256k1::new(), asset, asset_bf),
                value: Value::Explicit(600),
                ..Default::default()
            },
            secrets: None,
        };

        // The visible amount cannot reveal the committed asset ID.
        assert_eq!(utxo.amount(), Ok(600));
        assert_eq!(utxo.asset(), Err(UtxoError::UnknownAsset(utxo.outpoint)));

        utxo.secrets = Some(TxOutSecrets::new(asset, asset_bf, 600, ValueBlindingFactor::zero()));
        assert_eq!(utxo.asset(), Ok(asset));
        assert_eq!(utxo.amount(), Ok(600));
    }
}
