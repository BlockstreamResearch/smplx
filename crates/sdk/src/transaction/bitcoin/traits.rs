use simplicityhl::simplicity::bitcoin::absolute::LockTime;
use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::{Address, OutPoint, ScriptBuf, Sequence, Txid};

use crate::bitcoin::BitcoinNetwork;
use crate::target::Bitcoin;
use crate::transaction::UtxoError;
use crate::transaction::traits::{
    AddressTrait, LockTimeTrait, PartialInputTrait, PartialOutputTrait, ScriptTrait, SequenceTrait, UtxoTrait,
};
use crate::utils::hash_script;

use super::{PartialInput, PartialOutput, Utxo};

impl ScriptTrait for ScriptBuf {
    fn from_bytes(bytes: Vec<u8>) -> Self {
        Self::from_bytes(bytes)
    }

    fn as_bytes(&self) -> &[u8] {
        self.as_script().as_bytes()
    }
}

impl AddressTrait<Bitcoin> for Address {
    fn script_pubkey(&self) -> ScriptBuf {
        Self::script_pubkey(self)
    }
}

impl LockTimeTrait for LockTime {
    fn from_consensus(locktime: u32) -> Self {
        Self::from_consensus(locktime)
    }

    fn to_consensus_u32(self) -> u32 {
        Self::to_consensus_u32(self)
    }
}

impl SequenceTrait for Sequence {
    fn from_consensus(sequence: u32) -> Self {
        Self::from_consensus(sequence)
    }

    fn to_consensus_u32(self) -> u32 {
        Self::to_consensus_u32(self)
    }
}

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

    fn asset(&self) -> Option<[u8; 32]> {
        None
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

    fn asset(&self) -> Option<[u8; 32]> {
        None
    }

    fn is_fee(&self) -> bool {
        false
    }

    fn min_amount(&self) -> u64 {
        0
    }
}
