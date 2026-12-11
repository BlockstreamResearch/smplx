use simplicityhl::simplicity::bitcoin::ScriptBuf;

/// Where a transaction's change should go.
///
/// Without this the wallet would send change to the single address it derives internally.
#[derive(Debug, Clone)]
pub struct ChangeOutput {
    /// The script the change output pays to.
    pub script_pubkey: ScriptBuf,
}

impl ChangeOutput {
    /// Creates a change target paying to `script_pubkey`.
    #[must_use]
    pub fn new(script_pubkey: ScriptBuf) -> Self {
        Self { script_pubkey }
    }
}
