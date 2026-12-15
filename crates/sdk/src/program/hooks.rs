use std::fmt::Debug;

use simplicityhl::simplicity::bitcoin::XOnlyPublicKey;
use simplicityhl::simplicity::jet::JetEnvironment;
use simplicityhl::simplicity::{Cmr, Cost};

use crate::target::Target;

use super::error::ProgramError;

/// Where programs differ between targets: the Taproot tree, the address and the environment.
#[doc(hidden)]
pub trait ProgramHooks {
    /// The Taproot spend data of a program's address.
    type TaprootSpendInfo: Clone + Debug + Send + Sync;

    /// The spend data of a tree with the CMR leaf at `cmr_depth` and the `hidden` node hashes at
    /// their depths, under `internal_key`.
    fn taproot_spend_info(
        internal_key: XOnlyPublicKey,
        cmr: Cmr,
        cmr_depth: usize,
        hidden: &[([u8; 32], usize)],
    ) -> Self::TaprootSpendInfo;

    /// The tapleaf hash of the CMR leaf.
    fn tapleaf_hash(cmr: Cmr) -> [u8; 32];

    /// The serialized control block of the CMR leaf.
    fn control_block(spend_info: &Self::TaprootSpendInfo, cmr: Cmr) -> Vec<u8>;

    /// The Taproot address of `spend_info` on `network`.
    fn tr_address(spend_info: &Self::TaprootSpendInfo, network: &Self::Network) -> Self::Address
    where
        Self: Target;

    /// The script `txout` pays to.
    fn output_script(txout: &Self::TxOut) -> &Self::Script
    where
        Self: Target;

    /// The outputs the inputs of `pst` spend, in input order.
    ///
    /// # Errors
    /// Returns `ProgramError::MissingWitnessUtxo` for an input that doesn't carry its output.
    fn spent_outputs(pst: &Self::Pst) -> Result<Vec<Self::TxOut>, ProgramError>
    where
        Self: Target;

    /// The environment of input `input_index` of `pst`, which spends the CMR leaf of `spend_info`.
    ///
    /// # Errors
    /// Returns a `ProgramError` if the transaction can't be extracted from `pst`.
    fn env(
        pst: &Self::Pst,
        spent_outputs: Vec<Self::TxOut>,
        input_index: u32,
        cmr: Cmr,
        spend_info: &Self::TaprootSpendInfo,
        network: &Self::Network,
    ) -> Result<Self::Env, ProgramError>
    where
        Self: Target;

    /// Simplicity's `sighash_all` in `env`.
    fn sighash_all(env: &Self::Env) -> [u8; 32]
    where
        Self: Target;

    /// Whether `jet` checks a signature, which an [`UnverifiedEnv`](super::UnverifiedEnv) passes.
    fn is_signature_jet(jet: &<Self::Env as JetEnvironment>::Jet) -> bool
    where
        Self: Target;

    /// Pads `stack`, whose witness budget doesn't cover `cost`.
    ///
    /// # Errors
    /// Returns `ProgramError::InsufficientBudget` on a target that can't pad, and
    /// `ProgramError::CostAboveConsensusMax` if no padding covers `cost`.
    fn pad_witness_stack(cost: Cost, stack: &mut Vec<Vec<u8>>) -> Result<(), ProgramError>;
}
