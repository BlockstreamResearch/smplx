use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::{OutPoint, Psbt, ScriptBuf, Transaction, Txid, Witness};

use crate::bitcoin::BitcoinNetwork;
use crate::target::Bitcoin;
use crate::transaction::hooks::TransactionHooks;
use crate::transaction::{FinalInput, FinalTransaction, FinalTransactionError, PartialInputError, UtxoError};

use super::{PartialInput, PartialOutput, UTXO};

impl TransactionHooks for Bitcoin {
    fn utxo_outpoint(utxo: &UTXO) -> OutPoint {
        utxo.outpoint
    }

    fn utxo_amount(utxo: &UTXO) -> Result<u64, UtxoError> {
        Ok(utxo.amount())
    }

    fn outpoint_txid(outpoint: OutPoint) -> Txid {
        outpoint.txid
    }

    fn utxo_input(utxo: UTXO) -> PartialInput {
        PartialInput::new(utxo)
    }

    fn input_outpoint(input: &PartialInput) -> OutPoint {
        input.outpoint
    }

    fn input_derivation_path(input: &PartialInput) -> Option<&DerivationPath> {
        input.derivation_path.as_ref()
    }

    fn payment_output(to: ScriptBuf, amount: u64, _network: &BitcoinNetwork) -> PartialOutput {
        PartialOutput::new(to, amount)
    }

    fn output_amount_mut(output: &mut PartialOutput) -> &mut u64 {
        &mut output.amount
    }

    fn input_fee_amount(
        input: &FinalInput<Bitcoin>,
        _input_index: usize,
        _network: &BitcoinNetwork,
    ) -> Result<u64, FinalTransactionError> {
        Ok(input.partial_input.amount())
    }

    fn output_fee_amount(output: &PartialOutput, _network: &BitcoinNetwork) -> u64 {
        output.amount
    }

    fn is_balanced(tx: &FinalTransaction<Bitcoin>) -> Result<bool, FinalTransactionError> {
        let inputs: u128 = tx
            .inputs
            .iter()
            .map(|input| u128::from(input.partial_input.amount()))
            .sum();
        let outputs: u128 = tx.outputs.iter().map(|output| u128::from(output.amount)).sum();

        Ok(outputs <= inputs)
    }

    fn check_inputs(_tx: &FinalTransaction<Bitcoin>) -> Result<(), PartialInputError> {
        Ok(())
    }

    fn add_fee_output(_tx: &mut FinalTransaction<Bitcoin>, _amount: u64, _network: &BitcoinNetwork) {}

    fn set_fee(_tx: &mut FinalTransaction<Bitcoin>, _fee: u64) {}

    fn extract_pst(tx: &FinalTransaction<Bitcoin>) -> Result<Psbt, FinalTransactionError> {
        Ok(tx.extract_psbt())
    }

    fn set_final_witness(pst: &mut Psbt, input_index: usize, stack: Vec<Vec<u8>>) {
        pst.inputs[input_index].final_script_witness = Some(Witness::from(stack));
    }

    fn extract_tx(pst: &Psbt) -> Result<Transaction, FinalTransactionError> {
        Ok(pst.clone().extract_tx_unchecked_fee_rate())
    }

    fn fee_weight(tx: &Transaction) -> usize {
        tx.weight()
            .to_wu()
            .try_into()
            .expect("a transaction's weight fits usize")
    }
}
