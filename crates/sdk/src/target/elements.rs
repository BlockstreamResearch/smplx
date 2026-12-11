use std::sync::Arc;

use simplicityhl::ast::{ElementsJetHinter, JetHinter};
use simplicityhl::elements;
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
    type Transaction = elements::Transaction;
    type Block = elements::Block;
    type Txid = elements::Txid;
    type OutPoint = elements::OutPoint;
    type TxOut = elements::TxOut;
    type Script = elements::Script;
    type Address = elements::Address;
    type Sequence = elements::Sequence;
    type LockTime = elements::LockTime;
    type Pst = elements::pset::PartiallySignedTransaction;
    type Env = ElementsEnv<Arc<elements::Transaction>>;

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
    type TaprootSpendInfo = elements::taproot::TaprootSpendInfo;
    type Blinding = Blinding;
}
