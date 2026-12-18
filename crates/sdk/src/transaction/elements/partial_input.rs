use std::fmt::{Debug, Formatter};

use elements_miniscript::bitcoin::bip32::DerivationPath;

use simplicityhl::elements::confidential::{self, AssetBlindingFactor, ValueBlindingFactor};
use simplicityhl::elements::pset::Input;
use simplicityhl::elements::secp256k1_zkp::SECP256K1;
use simplicityhl::elements::{AssetId, OutPoint, Sequence, TxOut, TxOutSecrets};

use crate::transaction::PartialInputError;

use super::Utxo;

/// The output an input spends, with the input's own sequence and signing key.
///
/// Create one from a [`Utxo`] with [`PartialInput::new`].
///
/// `Debug` doesn't print the secrets.
#[derive(Clone)]
pub struct PartialInput {
    /// The outpoint of the UTXO being spent.
    pub outpoint: OutPoint,
    /// The output being spent.
    pub witness_utxo: TxOut,
    /// This input's sequence. `None` takes the transaction's,
    /// [`DraftTransaction::sequence`](crate::transaction::DraftTransaction::sequence).
    pub sequence: Option<Sequence>,
    /// The unblinded asset, amount and blinding factors of a confidential output.
    ///
    /// A confidential input needs these, because the wallet must know every input's asset and
    /// amount. `Wallet::get_utxos` and its siblings return wallet UTXOs with them already set.
    pub secrets: Option<TxOutSecrets>,
    /// The path of the key that signs this input, relative to the wallet's account path
    /// `m/84h/{coin}h/0h`. `None` means the default path, `0/0`.
    ///
    /// A wallet whose UTXOs sit at different derivation indices must set this on each input, or
    /// the wallet signs with the wrong key.
    pub derivation_path: Option<DerivationPath>,
}

impl Debug for PartialInput {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PartialInput")
            .field("outpoint", &self.outpoint)
            .field("witness_utxo", &self.witness_utxo)
            .field("sequence", &self.sequence)
            .field("secrets", &self.secrets.as_ref().map(|_| "<redacted>"))
            .field("derivation_path", &self.derivation_path)
            .finish()
    }
}

impl Default for PartialInput {
    /// An input spending the default `Utxo`.
    fn default() -> Self {
        Self::new(Utxo::default())
    }
}

impl PartialInput {
    /// Creates an input that spends `utxo`, keeping its secrets, with no sequence or derivation
    /// path of its own.
    #[must_use]
    pub fn new(utxo: Utxo) -> Self {
        Self {
            outpoint: utxo.outpoint,
            witness_utxo: utxo.txout,
            sequence: None,
            secrets: utxo.secrets,
            derivation_path: None,
        }
    }

    /// Sets the path of the key that signs this input, relative to the wallet's account path
    /// `m/84h/{coin}h/0h`.
    ///
    /// The path must have exactly two unhardened steps, such as `0/5`. The signer returns
    /// `SignerError::InvalidDerivationPath` for any other path when it signs the input.
    #[must_use]
    pub fn with_derivation_path(mut self, derivation_path: DerivationPath) -> Self {
        self.derivation_path = Some(derivation_path);

        self
    }

    /// Sets this input's sequence, overriding the transaction's.
    #[must_use]
    pub fn with_sequence(mut self, sequence: Sequence) -> Self {
        self.sequence = Some(sequence);

        self
    }

    /// The asset and amount of the spent UTXO, from its explicit value or its unblinding secrets.
    /// `None` for a confidential UTXO without secrets.
    #[must_use]
    pub fn asset_and_amount(&self) -> Option<(AssetId, u64)> {
        match self.secrets {
            Some(secrets) => Some((secrets.asset, secrets.value)),
            None => self.explicit_asset().zip(self.explicit_amount()),
        }
    }

    /// Checks that [`PartialInput::asset_and_amount`] can be trusted: the asset and amount of the
    /// spent UTXO are known, and the unblinding secrets, if any, open the UTXO. Opening means the
    /// secrets rebuild its asset and amount, whether blinded or explicit. An explicit asset or
    /// amount needs a zero blinding factor.
    ///
    /// # Errors
    /// Returns `PartialInputError::UnknownAmount` if the UTXO is confidential and has no secrets,
    /// `PartialInputError::AssetMismatch` if the secrets don't open the asset, and
    /// `PartialInputError::AmountMismatch` if they open the asset but not the amount.
    pub fn check_asset_and_amount(&self) -> Result<(), PartialInputError> {
        let Some(secrets) = self.secrets else {
            return self
                .asset_and_amount()
                .map(|_| ())
                .ok_or(PartialInputError::UnknownAmount(self.outpoint));
        };

        let opens_asset = match self.witness_utxo.asset {
            confidential::Asset::Explicit(asset) => {
                asset == secrets.asset && secrets.asset_bf == AssetBlindingFactor::zero()
            }
            committed => committed == confidential::Asset::new_confidential(SECP256K1, secrets.asset, secrets.asset_bf),
        };

        if !opens_asset {
            return Err(PartialInputError::AssetMismatch(self.outpoint));
        }

        let opens_amount = match self.witness_utxo.value {
            confidential::Value::Explicit(value) => {
                value == secrets.value && secrets.value_bf == ValueBlindingFactor::zero()
            }
            committed => {
                committed
                    == confidential::Value::new_confidential_from_assetid(
                        SECP256K1,
                        secrets.value,
                        secrets.asset,
                        secrets.value_bf,
                        secrets.asset_bf,
                    )
            }
        };

        if !opens_amount {
            return Err(PartialInputError::AmountMismatch(self.outpoint));
        }

        Ok(())
    }

    /// Converts this input into a PSET input.
    ///
    /// An unset sequence becomes `Sequence::MAX`. The transaction-wide sequence and the locktime
    /// aren't applied here;
    /// [`DraftTransaction::extract_pset`](crate::transaction::DraftTransaction::extract_pset) applies them.
    #[must_use]
    pub fn to_input(&self) -> Input {
        Input {
            previous_txid: self.outpoint.txid,
            previous_output_index: self.outpoint.vout,
            witness_utxo: Some(self.witness_utxo.clone()),
            sequence: Some(self.sequence.unwrap_or_default()),
            amount: self.explicit_amount(),
            asset: self.explicit_asset(),
            ..Default::default()
        }
    }

    /// The amount of the spent UTXO, `None` when it is confidential.
    fn explicit_amount(&self) -> Option<u64> {
        self.witness_utxo.value.explicit()
    }

    /// The asset of the spent UTXO, `None` when it is confidential.
    fn explicit_asset(&self) -> Option<AssetId> {
        self.witness_utxo.asset.explicit()
    }
}

#[cfg(test)]
mod tests {
    use bip39::rand::thread_rng;

    use super::*;

    #[test]
    fn secrets_must_open_the_spent_utxo() {
        let asset = AssetId::from_byte_array([0x01; 32]);
        let other_asset = AssetId::from_byte_array([0x02; 32]);
        let asset_bf = AssetBlindingFactor::new(&mut thread_rng());
        let value_bf = ValueBlindingFactor::new(&mut thread_rng());

        let blinded = TxOut {
            asset: confidential::Asset::new_confidential(SECP256K1, asset, asset_bf),
            value: confidential::Value::new_confidential_from_assetid(SECP256K1, 1000, asset, value_bf, asset_bf),
            ..TxOut::default()
        };
        let explicit = TxOut::new_fee(1000, asset);
        let check = |txout: &TxOut, secrets: TxOutSecrets| {
            PartialInput::new(Utxo {
                outpoint: OutPoint::default(),
                txout: txout.clone(),
                secrets: Some(secrets),
            })
            .check_asset_and_amount()
        };

        assert_eq!(
            check(&blinded, TxOutSecrets::new(asset, asset_bf, 1000, value_bf)),
            Ok(())
        );
        assert_eq!(
            check(&blinded, TxOutSecrets::new(other_asset, asset_bf, 1000, value_bf)),
            Err(PartialInputError::AssetMismatch(OutPoint::default()))
        );
        assert_eq!(
            check(
                &blinded,
                TxOutSecrets::new(asset, asset_bf, 1000, ValueBlindingFactor::zero())
            ),
            Err(PartialInputError::AmountMismatch(OutPoint::default()))
        );

        // Secrets of an explicit UTXO state its asset and amount with zero factors
        assert_eq!(
            check(
                &explicit,
                TxOutSecrets::new(asset, AssetBlindingFactor::zero(), 1000, ValueBlindingFactor::zero())
            ),
            Ok(())
        );
        assert_eq!(
            check(
                &explicit,
                TxOutSecrets::new(asset, AssetBlindingFactor::zero(), 999, ValueBlindingFactor::zero())
            ),
            Err(PartialInputError::AmountMismatch(OutPoint::default()))
        );
    }

    #[test]
    fn debug_redacts_the_secrets() {
        let asset_bf = AssetBlindingFactor::new(&mut thread_rng());
        let value_bf = ValueBlindingFactor::new(&mut thread_rng());
        let utxo = Utxo {
            outpoint: OutPoint::default(),
            txout: TxOut::default(),
            secrets: Some(TxOutSecrets::new(AssetId::default(), asset_bf, 1000, value_bf)),
        };

        for printed in [format!("{utxo:?}"), format!("{:?}", PartialInput::new(utxo.clone()))] {
            assert!(printed.contains("secrets: Some(\"<redacted>\")"), "{printed}");
            assert!(!printed.contains(&asset_bf.to_string()), "{printed}");
            assert!(!printed.contains(&value_bf.to_string()), "{printed}");
        }
    }
}
