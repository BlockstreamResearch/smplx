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

    /// A native input asks for a sighash type other than `SIGHASH_ALL`, the only one the signer signs.
    #[error("Input {0} asks for a sighash type other than SIGHASH_ALL")]
    UnsupportedSighashType(usize),

    /// Error indicating failure to construct the sighash of a native input, with the reason.
    #[error("Failed to compute the sighash of a native input: {0}")]
    SighashConstruction(String),

    /// A derivation path doesn't have exactly two unhardened steps, such as `0/5`.
    #[error("The derivation path `{0}` must have exactly two unhardened steps, such as 0/5")]
    InvalidDerivationPath(DerivationPath),

    /// A native input spends an output other than the P2WPKH output of the key at its derivation
    /// path.
    #[error("Input {0} isn't the P2WPKH output of the key at its derivation path")]
    KeyMismatch(usize),
}
