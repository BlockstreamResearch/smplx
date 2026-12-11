use simplicityhl::simplicity::bitcoin::absolute::LockTime;
use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::{OutPoint, Sequence, TxOut};

use super::UTXO;

/// The output an input spends, with the input's own sequence, locktime and signing key.
///
/// Create one from a [`UTXO`] with [`PartialInput::new`].
#[derive(Debug, Clone)]
pub struct PartialInput {
    /// The outpoint of the UTXO being spent.
    pub outpoint: OutPoint,
    /// The output being spent.
    pub witness_utxo: TxOut,
    /// This input's sequence. `None` takes the transaction's,
    /// [`FinalTransaction::sequence`](crate::transaction::FinalTransaction::sequence).
    pub sequence: Option<Sequence>,
    /// This input's locktime. `None` takes the transaction's,
    /// [`FinalTransaction::locktime`](crate::transaction::FinalTransaction::locktime).
    pub locktime: Option<LockTime>,
    /// The path of the key that signs this input, relative to the signer's account path
    /// `m/84h/1h/0h`. `None` means the default path, `0/0`.
    pub derivation_path: Option<DerivationPath>,
}

impl Default for PartialInput {
    /// An input spending the default `UTXO`.
    fn default() -> Self {
        Self::new(UTXO::default())
    }
}

impl PartialInput {
    /// Creates an input that spends `utxo`, with no sequence, locktime or derivation path of its
    /// own.
    #[must_use]
    pub fn new(utxo: UTXO) -> Self {
        Self {
            outpoint: utxo.outpoint,
            witness_utxo: utxo.txout,
            sequence: None,
            locktime: None,
            derivation_path: None,
        }
    }

    /// Sets the path of the key that signs this input, relative to the signer's account path
    /// `m/84h/1h/0h`.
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

    /// Sets this input's locktime, overriding the transaction's.
    #[must_use]
    pub fn with_locktime(mut self, locktime: LockTime) -> Self {
        self.locktime = Some(locktime);

        self
    }

    /// The amount of the spent UTXO, in satoshis.
    #[must_use]
    pub fn amount(&self) -> u64 {
        self.witness_utxo.value.to_sat()
    }
}
