use simplicityhl::elements::{Address, LockTime, OutPoint, Script, Sequence, Txid};

use elements_miniscript::bitcoin::bip32::DerivationPath;

use crate::provider::elements::ElementsNetwork;
use crate::target::Elements;
use crate::transaction::UtxoError;
use crate::transaction::traits::{
    AddressTrait, LockTimeTrait, PartialInputTrait, PartialOutputTrait, ScriptTrait, SequenceTrait, UtxoTrait,
};
use crate::utils::hash_script;

use super::{PartialInput, PartialOutput, Utxo};

impl ScriptTrait for Script {
    fn from_bytes(bytes: Vec<u8>) -> Self {
        Self::from(bytes)
    }

    fn as_bytes(&self) -> &[u8] {
        Self::as_bytes(self)
    }
}

impl AddressTrait<Elements> for Address {
    fn script_pubkey(&self) -> Script {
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

impl UtxoTrait<Elements> for Utxo {
    fn explicit(outpoint: OutPoint, script: Script, amount: u64, network: &ElementsNetwork) -> Self {
        Self::explicit(outpoint, script, amount, network.policy_asset())
    }

    fn outpoint(&self) -> OutPoint {
        self.outpoint
    }

    fn txid(&self) -> Txid {
        self.outpoint.txid
    }

    fn amount(&self) -> Result<u64, UtxoError> {
        Utxo::amount(self)
    }

    fn into_input(self) -> PartialInput {
        PartialInput::new(self)
    }
}

impl PartialInputTrait<Elements> for PartialInput {
    fn outpoint(&self) -> OutPoint {
        self.outpoint
    }

    fn amount(&self) -> Option<u64> {
        self.asset_and_amount().map(|(_, amount)| amount)
    }

    fn asset(&self) -> Option<[u8; 32]> {
        self.asset_and_amount().map(|(asset, _)| asset.to_byte_array())
    }

    fn script_pubkey(&self) -> &Script {
        &self.witness_utxo.script_pubkey
    }

    fn script_pubkey_mut(&mut self) -> &mut Script {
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

impl PartialOutputTrait<Elements> for PartialOutput {
    fn explicit(script: Script, amount: u64, network: &ElementsNetwork) -> Self {
        Self::new(script, amount, network.policy_asset())
    }

    fn new_metadata(data: &[u8]) -> Self {
        Self::new_metadata(data)
    }

    fn script_pubkey(&self) -> &Script {
        &self.script_pubkey
    }

    fn script_pubkey_mut(&mut self) -> &mut Script {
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
        Some(self.asset.to_byte_array())
    }

    fn is_fee(&self) -> bool {
        self.script_pubkey.is_empty()
    }

    fn min_amount(&self) -> u64 {
        u64::from(self.blinding_key.is_some())
    }
}
