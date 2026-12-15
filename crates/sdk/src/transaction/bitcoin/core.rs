use std::collections::BTreeMap;

use simplicityhl::simplicity::bitcoin::psbt::{Input, Output};
use simplicityhl::simplicity::bitcoin::transaction::Version;
use simplicityhl::simplicity::bitcoin::{Amount, Psbt, ScriptBuf, Transaction, TxIn, TxOut, Witness};

use crate::target::Bitcoin;
use crate::transaction::FinalTransaction;

impl FinalTransaction<Bitcoin> {
    /// Converts the transaction into an unsigned version 2 PSBT, with `witness_utxo` set on every
    /// input.
    ///
    /// The transaction takes [`FinalTransaction::locktime`], and each input without its own
    /// sequence gets [`FinalTransaction::sequence`]. Outputs are converted as they are: this
    /// doesn't add a change output.
    ///
    /// This is where code that signs outside the [`Wallet`](crate::wallet::Wallet) takes over.
    #[must_use]
    pub fn extract_psbt(&self) -> Psbt {
        let sequence = self.sequence();

        let tx = Transaction {
            version: Version::TWO,
            lock_time: self.locktime,
            input: self
                .inputs
                .iter()
                .map(|input| TxIn {
                    previous_output: input.partial_input.outpoint,
                    script_sig: ScriptBuf::new(),
                    sequence: input.partial_input.sequence.unwrap_or(sequence),
                    witness: Witness::new(),
                })
                .collect(),
            output: self
                .outputs
                .iter()
                .map(|output| TxOut {
                    value: Amount::from_sat(output.amount),
                    script_pubkey: output.script_pubkey.clone(),
                })
                .collect(),
        };

        Psbt {
            unsigned_tx: tx,
            version: 0,
            xpub: BTreeMap::new(),
            proprietary: BTreeMap::new(),
            unknown: BTreeMap::new(),
            inputs: self
                .inputs
                .iter()
                .map(|input| Input {
                    witness_utxo: Some(input.partial_input.witness_utxo.clone()),
                    ..Default::default()
                })
                .collect(),
            outputs: vec![Output::default(); self.outputs.len()],
        }
    }

    /// The fee as the sum of the input amounts minus the sum of the output amounts.
    /// Returns `None` if the outputs exceed the inputs or the fee overflows `u64`.
    #[must_use]
    pub fn fee(&self) -> Option<u64> {
        let inputs: u128 = self
            .inputs
            .iter()
            .map(|input| u128::from(input.partial_input.amount()))
            .sum();
        let outputs: u128 = self.outputs.iter().map(|output| u128::from(output.amount)).sum();

        inputs.checked_sub(outputs).and_then(|fee| u64::try_from(fee).ok())
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::simplicity::bitcoin::absolute::LockTime;
    use simplicityhl::simplicity::bitcoin::hashes::Hash;
    use simplicityhl::simplicity::bitcoin::{OutPoint, Sequence, Txid};

    use crate::bitcoin::{BitcoinNetwork, FinalTransaction, PartialInput, PartialOutput, Utxo};
    use crate::transaction::FinalTransactionError;

    use super::*;

    fn utxo(txid_byte: u8, amount: u64) -> Utxo {
        Utxo::new(
            OutPoint::new(Txid::from_byte_array([txid_byte; 32]), 0),
            ScriptBuf::new(),
            amount,
        )
    }

    #[test]
    fn extract_psbt_carries_inputs_outputs_and_locktime() {
        let mut ft = FinalTransaction::new();

        ft.add_input(PartialInput::new(utxo(0x01, 5000)), None);
        ft.add_input(PartialInput::new(utxo(0x02, 3000)).with_sequence(Sequence::ZERO), None);
        ft.add_output(PartialOutput::new(ScriptBuf::new(), 7000));
        ft.set_locktime(LockTime::from_height(100).unwrap());

        let psbt = ft.extract_psbt();
        let tx = &psbt.unsigned_tx;

        assert_eq!(tx.version, Version::TWO);
        assert_eq!(tx.lock_time, LockTime::from_height(100).unwrap());
        assert_eq!(tx.input[0].sequence, Sequence::ENABLE_LOCKTIME_NO_RBF);
        assert_eq!(tx.input[1].sequence, Sequence::ZERO);
        assert_eq!(tx.output[0].value, Amount::from_sat(7000));
        assert_eq!(
            psbt.inputs[1].witness_utxo.as_ref().map(|txout| txout.value),
            Some(Amount::from_sat(3000))
        );
    }

    #[test]
    fn surplus_is_the_fee_delta_and_balances() {
        let mut ft = FinalTransaction::new();

        ft.add_input(PartialInput::new(utxo(0x01, 5000)), None);
        ft.add_output(PartialOutput::new(ScriptBuf::new(), 4000));

        assert_eq!(ft.calculate_fee_delta(&BitcoinNetwork::Regtest).unwrap(), 1000);
        assert_eq!(ft.fee(), Some(1000));
        assert!(ft.is_balanced().unwrap());

        ft.add_output(PartialOutput::new(ScriptBuf::new(), 2000));

        assert_eq!(ft.fee(), None);
        assert!(!ft.is_balanced().unwrap());
    }

    #[test]
    fn duplicate_input_is_reported_by_index() {
        let mut ft = FinalTransaction::new();

        ft.add_input(PartialInput::new(utxo(0x01, 5000)), None);
        ft.add_input(PartialInput::new(utxo(0x02, 5000)), None);
        ft.add_input(PartialInput::new(utxo(0x01, 5000)), None);

        assert_eq!(
            ft.check_unique_inputs(),
            Err(FinalTransactionError::DuplicateInput { input_index: 2 })
        );
    }
}
