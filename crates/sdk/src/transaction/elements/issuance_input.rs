use simplicityhl::elements::pset::Input;
use simplicityhl::elements::{AssetEntropy, AssetId, OutPoint};

use crate::utils;

/// The assets an issuance creates, or a reissuance mints again.
///
/// Returned by [`FinalTransaction::add_issuance_input`](crate::transaction::FinalTransaction::add_issuance_input)
/// and [`FinalTransaction::add_program_issuance_input`](crate::transaction::FinalTransaction::add_program_issuance_input).
#[derive(Debug, Clone)]
pub struct IssuanceDetails {
    /// The issued asset.
    pub asset_id: AssetId,
    /// The reissuance token, which a later reissuance of the asset must spend.
    pub inflation_asset_id: AssetId,
    /// The asset entropy both IDs derive from. Pass its bytes to
    /// [`IssuanceInput::new_reissuance`] to reissue the asset.
    pub asset_entropy: AssetEntropy,
}

/// An asset issuance or reissuance carried by an input.
///
/// Issued amounts are always explicit.
#[derive(Clone, Debug)]
pub enum IssuanceInput {
    /// Issues a new asset, whose ID derives from the input's outpoint and `asset_entropy`.
    Issuance {
        /// The amount of the asset to issue.
        issuance_amount: u64,
        /// The amount of reissuance tokens to issue. With 0, the asset can't be reissued.
        inflation_amount: u64,
        /// The contract hash.
        asset_entropy: [u8; 32],
    },
    /// Mints more of an existing asset. The input must spend a confidential output that holds the
    /// asset's reissuance token.
    Reissuance {
        /// The amount of the asset to mint.
        issuance_amount: u64,
        /// The asset entropy, from [`IssuanceDetails::asset_entropy`].
        asset_entropy: [u8; 32],
    },
}

impl IssuanceInput {
    /// Issues `issuance_amount` of a new asset and `inflation_amount` of its reissuance token.
    ///
    /// `asset_entropy` is the contract hash. The asset's entropy derives from it and the
    /// outpoint of the input that carries the issuance.
    #[must_use]
    pub fn new_issuance(issuance_amount: u64, inflation_amount: u64, asset_entropy: [u8; 32]) -> Self {
        Self::Issuance {
            issuance_amount,
            inflation_amount,
            asset_entropy,
        }
    }

    /// Mints `issuance_amount` more of the asset whose entropy is `asset_entropy`.
    ///
    /// `asset_entropy` is the already derived entropy, such as
    /// `details.asset_entropy.to_byte_array()` for the [`IssuanceDetails`] of the first issuance.
    #[must_use]
    pub fn new_reissuance(issuance_amount: u64, asset_entropy: [u8; 32]) -> Self {
        Self::Reissuance {
            issuance_amount,
            asset_entropy,
        }
    }

    /// The issuance fields of a PSET input. The other fields are left at their defaults.
    #[must_use]
    pub fn to_input(&self) -> Input {
        let (issuance_amount, asset_entropy, inflation_amount) = match self {
            Self::Issuance {
                issuance_amount,
                inflation_amount,
                asset_entropy,
            } => {
                let inflation_amount = (*inflation_amount > 0).then_some(*inflation_amount);

                (*issuance_amount, *asset_entropy, inflation_amount)
            }
            Self::Reissuance {
                issuance_amount,
                asset_entropy,
            } => (*issuance_amount, *asset_entropy, None),
        };

        Input {
            // Elements encodes a zero amount as null, an explicit zero is invalid
            issuance_value_amount: (issuance_amount > 0).then_some(issuance_amount),
            issuance_asset_entropy: Some(AssetEntropy::from_byte_array(asset_entropy)),
            issuance_inflation_keys: inflation_amount,
            blinded_issuance: Some(0x00),
            ..Default::default()
        }
    }

    /// The assets an issuance spending `outpoint` creates, or a reissuance mints again.
    pub(crate) fn details(&self, outpoint: &OutPoint) -> IssuanceDetails {
        let asset_entropy = match self {
            Self::Issuance { asset_entropy, .. } => utils::asset_entropy(outpoint, *asset_entropy),
            Self::Reissuance { asset_entropy, .. } => AssetEntropy::from_byte_array(*asset_entropy),
        };

        IssuanceDetails {
            asset_id: AssetId::from_entropy(asset_entropy),
            inflation_asset_id: AssetId::reissuance_token_from_entropy(asset_entropy, false),
            asset_entropy,
        }
    }
}
