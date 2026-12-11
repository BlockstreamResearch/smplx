use std::sync::Arc;

use simplicityhl::ast::{ElementsJetHinter, JetHinter};
use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::taproot::TaprootSpendInfo;
use simplicityhl::elements::{Address, Block, LockTime, OutPoint, Script, Sequence, Transaction, TxOut, Txid};
use simplicityhl::simplicity::jet::elements::ElementsEnv;

use crate::elements::{ChangeOutput, ElementsNetwork, IssuanceInput, PartialInput, PartialOutput, UTXO};
use crate::signer::elements::Blinding;

use super::core::sealed::TargetHooks;
use super::core::{Target, TargetKind};

/// Elements and Liquid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Elements;

impl Target for Elements {
    const KIND: TargetKind = TargetKind::Elements;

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

    type Utxo = UTXO;
    type PartialInput = PartialInput;
    type PartialOutput = PartialOutput;
    type ChangeOutput = ChangeOutput;
    type IssuanceInput = IssuanceInput;

    fn jet_hinter() -> Box<dyn JetHinter> {
        Box::new(ElementsJetHinter)
    }
}

impl TargetHooks for Elements {
    type TaprootSpendInfo = TaprootSpendInfo;
    type Blinding = Blinding;
}
