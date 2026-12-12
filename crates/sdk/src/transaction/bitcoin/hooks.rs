use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::{OutPoint, Psbt, ScriptBuf, Transaction, Txid, Witness};

use crate::bitcoin::BitcoinNetwork;
use crate::target::Bitcoin;
use crate::transaction::hooks::{PartialInputHooks, PartialOutputHooks, TransactionHooks};
use crate::transaction::utxo::Utxo;
use crate::transaction::{FinalTransaction, FinalTransactionError, PartialInputError, UtxoError};

use super::{PartialInput, PartialOutput, UTXO};

impl TransactionHooks for Bitcoin {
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

impl Utxo<Bitcoin> for UTXO {
    fn explicit(outpoint: OutPoint, script: ScriptBuf, amount: u64, _network: &BitcoinNetwork) -> Self {
        Self::new(outpoint, script, amount)
    }

    fn outpoint(&self) -> OutPoint {
        self.outpoint
    }

    fn txid(&self) -> Txid {
        self.outpoint.txid
    }

    fn amount(&self) -> Result<u64, UtxoError> {
        Ok(UTXO::amount(self))
    }

    fn into_input(self) -> PartialInput {
        PartialInput::new(self)
    }
}

impl PartialInputHooks<Bitcoin> for PartialInput {
    fn outpoint(&self) -> OutPoint {
        self.outpoint
    }

    fn derivation_path(&self) -> Option<&DerivationPath> {
        self.derivation_path.as_ref()
    }

    fn fee_amount(&self, _network: &BitcoinNetwork) -> Option<u64> {
        Some(self.amount())
    }
}

impl PartialOutputHooks<Bitcoin> for PartialOutput {
    fn new_payment(to: ScriptBuf, amount: u64, _network: &BitcoinNetwork) -> Self {
        PartialOutput::new(to, amount)
    }

    fn fee_amount(&self, _network: &BitcoinNetwork) -> u64 {
        self.amount
    }

    fn amount_mut(&mut self) -> &mut u64 {
        &mut self.amount
    }
}
