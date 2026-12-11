use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::program::ProgramError;

/// Errors from a [`Signer`](super::Signer).
#[derive(Debug, thiserror::Error)]
pub enum SignerError {
    /// The program doesn't compile, or the input doesn't spend its address.
    #[error(transparent)]
    Program(#[from] ProgramError),

    /// Error indicating an incorrectly formatted mnemonic phrase.
    #[error("Failed to parse a mnemonic: {0}")]
    Mnemonic(String),

    /// Error thrown when PSET transaction extraction fails.
    #[error("Failed to extract tx from pst: {0}")]
    TxExtraction(#[from] simplicityhl::elements::pset::Error),

    /// Error indicating failure to construct sighash for input spending.
    #[error("Failed to construct a message for the input spending: {0}")]
    SighashConstruction(#[from] elements_miniscript::psbt::SighashError),

    /// Error indicating failure to construct the sighash of a Bitcoin PSBT input.
    #[error("Failed to construct a message for the input spending: {0}")]
    PsbtSighash(#[from] simplicityhl::simplicity::bitcoin::psbt::SignError),

    /// A derivation path doesn't have exactly two unhardened steps, such as `0/5`.
    #[error("The derivation path `{0}` must have exactly two unhardened steps, such as 0/5")]
    InvalidDerivationPath(DerivationPath),

    /// A native input spends a P2WPKH output locked to a different key than the one at its
    /// derivation path.
    #[error("Input {0} is locked to a different key than the one at its derivation path")]
    KeyMismatch(usize),
}
