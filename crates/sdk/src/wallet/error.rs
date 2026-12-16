use crate::program::ProgramError;
use crate::provider::ProviderError;
use crate::signer::SignerError;
use crate::transaction::error::ProgramInputError;
use crate::transaction::{DraftTransactionError, ExternalWitness, PartialInputError, UtxoError, WitnessWrappingError};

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

    /// An external input's witness was never set with
    /// [`PreparedTransaction::set_witness`](crate::transaction::PreparedTransaction::set_witness).
    /// The `finalize*` methods and `sign_tx` fail with this on any external input.
    #[error("The external witness of input {0} was never set")]
    MissingExternalWitness(usize),

    /// [`PreparedTransaction::set_witness`](crate::transaction::PreparedTransaction::set_witness)
    /// was called on an input without an external witness.
    #[error("Input {0} has no external witness")]
    NotExternalInput(usize),

    /// The witness stack of an external input, padding included, is above its bound.
    ///
    /// The `prepare*` methods check the parts of the stack that don't depend on the witness, the
    /// CMR and the control block, before signing. `finalize_prepared` checks the full stack.
    #[error("The witness stack of input {input_index} needs {stack_bytes} bytes, above its bound of {max_stack_bytes}")]
    ExternalStackTooLarge {
        /// The index of the external input.
        input_index: usize,
        /// The serialized size of the stack: of its fixed parts in `prepare*` and of the full stack in `finalize_prepared`.
        stack_bytes: usize,
        /// The bound the input's external witness sets.
        max_stack_bytes: usize,
    },

    /// The bound of an external input is above [`ExternalWitness::MAX_STACK_BYTES`].
    #[error(
        "The witness stack bound of input {input_index} is {max_stack_bytes} bytes, above the {} a standard transaction can hold",
        ExternalWitness::MAX_STACK_BYTES
    )]
    ExternalStackBoundTooLarge {
        /// The index of the external input.
        input_index: usize,
        /// The bound the input's external witness sets.
        max_stack_bytes: usize,
    },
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
