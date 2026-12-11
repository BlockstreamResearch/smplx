use std::sync::Arc;

use simplicityhl::elements::Transaction;
use simplicityhl::simplicity::ffi::{CElementsTxEnv, CFrameItem};
use simplicityhl::simplicity::jet::elements::ElementsEnv;
use simplicityhl::simplicity::jet::{Elements as ElementsJet, JetEnvironment};

use crate::program::UnverifiedEnv;
use crate::target::Elements;

impl JetEnvironment for UnverifiedEnv<'_, Elements> {
    type Jet = ElementsJet;
    type CJetEnvironment = CElementsTxEnv;

    fn c_jet_env(&self) -> &CElementsTxEnv {
        self.0.c_jet_env()
    }

    fn c_jet_ptr(jet: &ElementsJet) -> fn(&mut CFrameItem, CFrameItem, &CElementsTxEnv) -> bool {
        match jet {
            ElementsJet::Bip0340Verify | ElementsJet::CheckSigVerify => Self::pass,
            _ => ElementsEnv::<Arc<Transaction>>::c_jet_ptr(jet),
        }
    }
}

impl UnverifiedEnv<'_, Elements> {
    fn pass(_: &mut CFrameItem, _: CFrameItem, _: &CElementsTxEnv) -> bool {
        true
    }
}
