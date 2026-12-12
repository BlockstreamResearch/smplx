use simplicityhl::simplicity::bitcoin::{Amount, OutPoint, ScriptBuf, TxOut};

/// An unspent output: its outpoint and the output itself.
///
/// `Utxo::default()` is a zero-value output locked by an empty script, at the null outpoint.
#[derive(Debug, Clone)]
pub struct Utxo {
    /// Where the output is: the transaction that created it and its index there.
    pub outpoint: OutPoint,
    /// The output.
    pub txout: TxOut,
}

impl Default for Utxo {
    fn default() -> Self {
        Self::new(OutPoint::null(), ScriptBuf::new(), 0)
    }
}

impl Utxo {
    /// Creates a UTXO of `amount` satoshis locked by `script`.
    #[must_use]
    pub fn new(outpoint: OutPoint, script: ScriptBuf, amount: u64) -> Self {
        Self {
            outpoint,
            txout: TxOut {
                value: Amount::from_sat(amount),
                script_pubkey: script,
            },
        }
    }

    /// The amount, in satoshis.
    #[must_use]
    pub fn amount(&self) -> u64 {
        self.txout.value.to_sat()
    }
}
