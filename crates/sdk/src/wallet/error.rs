use crate::program::ProgramError;
use crate::provider::ProviderError;
use crate::signer::SignerError;
use crate::transaction::error::ProgramInputError;
use crate::transaction::{DraftTransactionError, PartialInputError, UtxoError, WitnessWrappingError};

/// Errors from a [`Wallet`](super::Wallet).
///
/// A contract that rejects a spend fails with `Program(ProgramError::ProgramExecution { .. })`
/// before anything is broadcast.
/// A transaction that is broadcast and refused fails with
/// `Provider(ProviderError::BroadcastRejected { .. })`.
#[derive(Debug, thiserror::Error)]
pub enum WalletError {
    /// The signer failed. A program error from signing arrives as `Program` instead.
    #[error(transparent)]
    Signer(SignerError),

    /// A program failed.
    ///
    /// - `ProgramError::ProgramExecution`: a program input failed to run while the transaction was
    ///   measured or finalized.
    /// - Any other variant: the program doesn't compile, or the input doesn't spend its address.
    ///   The wallet finds this while signing for a
    ///   [`ProgramSignature`](crate::transaction::ProgramSignature), before the program runs.
    #[error(transparent)]
    Program(#[from] ProgramError),

    /// Errors originating from provider network interactions.
    #[error(transparent)]
    Provider(#[from] ProviderError),

    /// A UTXO is missing its asset or amount and has no unblinding secrets.
    #[error(transparent)]
    Utxo(#[from] UtxoError),

    /// An input's asset and amount are unknown, or its unblinding secrets don't open the output it
    /// spends.
    #[error(transparent)]
    PartialInput(#[from] PartialInputError),

    /// Errors originating from transaction construction or validation.
    #[error(transparent)]
    DraftTransaction(#[from] DraftTransactionError),

    /// Error indicating a provider-backed operation was requested on a wallet built without one.
    #[cfg(feature = "provider")]
    #[error("This wallet was constructed without a provider")]
    ProviderUnavailable,

    /// Errors encountered when attempting to inject or wrap witness fields.
    #[error(transparent)]
    WitnessInjectError(#[from] WitnessWrappingError),

    /// Error indicating the transaction is not balanced.
    #[error("Transaction is not balanced or malformed")]
    Unbalanced,

    /// Error indicating the transaction inputs cover an amount that is lower than the dust limit.
    #[error("Fee amount is too low: {0}")]
    DustAmount(i64),

    /// Error indicating the defined fee amount cannot cover the calculated transaction costs.
    #[error("Not enough fee amount {0} to cover transaction costs: {1}")]
    NotEnoughFeeAmount(i64, u64),

    /// Error indicating a fee rate that is not a finite, non-negative number of sats/kvb.
    #[error("Invalid fee rate: {0} sats/kvb")]
    InvalidFeeRate(f32),

    /// Error indicating that the available UTXO funds are not enough to cover total costs.
    #[error("Not enough funds on account to cover transaction costs: {0}")]
    NotEnoughFunds(u64),

    /// Error indicating a confidential input was left with no blinded output to balance against.
    ///
    /// Raised when a transaction spending confidential inputs has an explicit change target, or is
    /// finalized without change, which the node would reject as `bad-txns-in-ne-out`.
    #[error("A confidential input needs at least one blinded output to balance against")]
    ConfidentialInputWithoutBlindedOutput,

    /// Error indicating that a transaction without confidential inputs blinds exactly one output.
    #[error("The only blinded output of a transaction without confidential inputs can't hide its amount or asset")]
    SingleBlindedOutput,

    /// A completed Bitcoin transaction has no outputs, which consensus rejects as
    /// `bad-txns-vout-empty`.
    #[error("The transaction has no outputs")]
    NoOutputs,

    /// A completed Bitcoin transaction is smaller, without witnesses, than the 65 bytes nodes relay.
    /// Nodes reject the transaction as `tx-size-small`.
    #[error("The transaction is {0} bytes without witnesses, below the 65 bytes nodes relay")]
    TransactionTooSmall(usize),
}

impl From<SignerError> for WalletError {
    fn from(err: SignerError) -> Self {
        match err {
            SignerError::Program(err) => Self::Program(err),
            err => Self::Signer(err),
        }
    }
}

impl From<ProgramInputError> for WalletError {
    fn from(err: ProgramInputError) -> Self {
        match err {
            ProgramInputError::Program(err) => Self::Program(err),
            ProgramInputError::Injection(err) => Self::WitnessInjectError(err),
        }
    }
}
