use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::{OutPoint, ScriptBuf, Sequence, Txid};

use crate::bitcoin::BitcoinNetwork;
use crate::target::Bitcoin;
use crate::transaction::UtxoError;
use crate::transaction::traits::{PartialInputTrait, PartialOutputTrait, UtxoTrait};
use crate::utils::hash_script;

use super::{PartialInput, PartialOutput, Utxo};

impl UtxoTrait<Bitcoin> for Utxo {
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
        Ok(Utxo::amount(self))
    }

    fn into_input(self) -> PartialInput {
        PartialInput::new(self)
    }
}

impl PartialInputTrait<Bitcoin> for PartialInput {
    fn outpoint(&self) -> OutPoint {
        self.outpoint
    }

    fn amount(&self) -> Option<u64> {
        Some(Self::amount(self))
    }

    fn script_pubkey(&self) -> &ScriptBuf {
        &self.witness_utxo.script_pubkey
    }

    fn script_pubkey_mut(&mut self) -> &mut ScriptBuf {
        &mut self.witness_utxo.script_pubkey
    }

    fn script_hash(&self) -> [u8; 32] {
        hash_script(self.witness_utxo.script_pubkey.as_bytes())
    }

    fn sequence(&self) -> Option<Sequence> {
        self.sequence
    }

    fn derivation_path(&self) -> Option<&DerivationPath> {
        self.derivation_path.as_ref()
    }

    fn with_sequence(self, sequence: Sequence) -> Self {
        Self::with_sequence(self, sequence)
    }

    fn with_derivation_path(self, derivation_path: DerivationPath) -> Self {
        Self::with_derivation_path(self, derivation_path)
    }
}

impl PartialOutputTrait<Bitcoin> for PartialOutput {
    fn explicit(script: ScriptBuf, amount: u64, _network: &BitcoinNetwork) -> Self {
        Self::new(script, amount)
    }

    fn new_metadata(data: &[u8]) -> Self {
        Self::new_metadata(data)
    }

    fn script_pubkey(&self) -> &ScriptBuf {
        &self.script_pubkey
    }

    fn script_pubkey_mut(&mut self) -> &mut ScriptBuf {
        &mut self.script_pubkey
    }

    fn script_hash(&self) -> [u8; 32] {
        hash_script(self.script_pubkey.as_bytes())
    }

    fn amount(&self) -> u64 {
        self.amount
    }

    fn amount_mut(&mut self) -> &mut u64 {
        &mut self.amount
    }
}
