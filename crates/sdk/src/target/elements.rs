use std::sync::Arc;

use simplicityhl::ast::{ElementsJetHinter, JetHinter};
use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::{Address, Block, LockTime, OutPoint, Script, Sequence, Transaction, TxOut, Txid};
use simplicityhl::simplicity::jet::elements::ElementsEnv;

use crate::elements::{ChangeOutput, ElementsNetwork, IssuanceInput, PartialInput, PartialOutput, Utxo};

use super::core::sealed::TargetHooks;
use super::core::{Target, TargetKind};

/// Elements and Liquid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Elements;

impl Target for Elements {
    const KIND: TargetKind = TargetKind::Elements;
    const ZERO_LOCKTIME: LockTime = LockTime::ZERO;
    const FINAL_SEQUENCE: Sequence = Sequence::MAX;
    const LOCKTIME_SEQUENCE: Sequence = Sequence::ENABLE_LOCKTIME_NO_RBF;
    const MIN_FEE: u64 = 10;
    const DUST_THRESHOLD: u64 = 22;
    const DEFAULT_FEE_RATE: f32 = 100.0;
    const HAS_ASSETS: bool = true;

    type Network = ElementsNetwork;
    type Transaction = Transaction;
    type Block = Block;
    type Txid = Txid;
    type OutPoint = OutPoint;
    type TxOut = TxOut;
    type Script = Script;
    type Address = Address;
    type Sequence = Sequence;
    type LockTime = LockTime;
    type Pst = PartiallySignedTransaction;
    type Env = ElementsEnv<Arc<Transaction>>;

    type Utxo = Utxo;
    type PartialInput = PartialInput;
    type PartialOutput = PartialOutput;
    type ChangeOutput = ChangeOutput;
    type IssuanceInput = IssuanceInput;

    fn jet_hinter() -> Box<dyn JetHinter> {
        Box::new(ElementsJetHinter)
    }
}

impl TargetHooks for Elements {}
