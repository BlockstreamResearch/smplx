use std::convert::Infallible;
use std::sync::Arc;

use simplicityhl::ast::{BitcoinJetHinter, JetHinter};
use simplicityhl::simplicity::bitcoin::absolute::LockTime;
use simplicityhl::simplicity::bitcoin::{
    Address, Block, OutPoint, Psbt, ScriptBuf, Sequence, Transaction, TxOut, Txid,
};
use simplicityhl::simplicity::jet::bitcoin::BitcoinEnv;

use crate::bitcoin::{BitcoinNetwork, ChangeOutput, PartialInput, PartialOutput, Utxo};

use super::core::sealed::TargetHooks;
use super::core::{Target, TargetKind};

/// Bitcoin with Simplicity enabled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Bitcoin;

impl Target for Bitcoin {
    const KIND: TargetKind = TargetKind::Bitcoin;
    const ZERO_LOCKTIME: LockTime = LockTime::ZERO;
    const FINAL_SEQUENCE: Sequence = Sequence::MAX;
    const LOCKTIME_SEQUENCE: Sequence = Sequence::ENABLE_LOCKTIME_NO_RBF;
    const MIN_FEE: u64 = 110;
    const DUST_THRESHOLD: u64 = 330;
    const DEFAULT_FEE_RATE: f32 = 1000.0;
    const HAS_ASSETS: bool = false;

    type Network = BitcoinNetwork;
    type Transaction = Transaction;
    type Block = Block;
    type Txid = Txid;
    type OutPoint = OutPoint;
    type TxOut = TxOut;
    type Script = ScriptBuf;
    type Address = Address;
    type Sequence = Sequence;
    type LockTime = LockTime;
    type Pst = Psbt;
    type Env = BitcoinEnv<Arc<Transaction>>;

    type Utxo = Utxo;
    type PartialInput = PartialInput;
    type PartialOutput = PartialOutput;
    type ChangeOutput = ChangeOutput;
    type IssuanceInput = Infallible;

    fn jet_hinter() -> Box<dyn JetHinter> {
        Box::new(BitcoinJetHinter)
    }
}

impl TargetHooks for Bitcoin {}
