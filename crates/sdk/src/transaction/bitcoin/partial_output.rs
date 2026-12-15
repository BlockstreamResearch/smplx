use simplicityhl::simplicity::bitcoin::ScriptBuf;
use simplicityhl::simplicity::bitcoin::script::PushBytes;

/// An output of a [`FinalTransaction`](crate::transaction::FinalTransaction).
#[derive(Debug, Clone, Default)]
pub struct PartialOutput {
    /// The script the output pays to.
    pub script_pubkey: ScriptBuf,
    /// The amount, in satoshis.
    pub amount: u64,
}

impl PartialOutput {
    /// Creates an output paying `amount` satoshis to `script`.
    #[must_use]
    pub fn new(script: ScriptBuf, amount: u64) -> Self {
        Self {
            script_pubkey: script,
            amount,
        }
    }

    /// Creates a zero-value `OP_RETURN` output carrying `data`.
    ///
    /// # Panics
    /// Panics if `data` is 4 GiB or longer, more than one script push can hold.
    #[must_use]
    pub fn new_metadata(data: &[u8]) -> Self {
        let data = <&PushBytes>::try_from(data).expect("the data fits one script push");

        Self::new(ScriptBuf::new_op_return(data), 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_output_is_an_op_return_of_the_data() {
        let output = PartialOutput::new_metadata(b"simplex");

        assert!(output.script_pubkey.is_op_return());
        assert_eq!(output.script_pubkey.as_bytes()[2..], *b"simplex");
        assert_eq!(output.amount, 0);
    }
}
