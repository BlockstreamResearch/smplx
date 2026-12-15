use std::sync::Arc;

use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::taproot::{ControlBlock, TapLeafHash, TapNodeHash, TaprootBuilder, TaprootSpendInfo};
use simplicityhl::elements::{Address, Script, Transaction, TxOut};
use simplicityhl::simplicity::bitcoin::XOnlyPublicKey;
use simplicityhl::simplicity::bitcoin::secp256k1::SECP256K1;
use simplicityhl::simplicity::jet::Elements as ElementsJet;
use simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplicityhl::simplicity::{Cmr, Cost, leaf_version};

use crate::elements::ElementsNetwork;
use crate::program::ProgramError;
use crate::program::hooks::ProgramHooks;
use crate::target::Elements;

impl ProgramHooks for Elements {
    type TaprootSpendInfo = TaprootSpendInfo;

    fn taproot_spend_info(
        internal_key: XOnlyPublicKey,
        cmr: Cmr,
        cmr_depth: usize,
        hidden: &[([u8; 32], usize)],
    ) -> TaprootSpendInfo {
        let mut builder = TaprootBuilder::new()
            .add_leaf_with_ver(cmr_depth, Self::cmr_script(cmr), leaf_version())
            .expect("tap tree should be valid");

        for (hash, depth) in hidden {
            builder = builder
                .add_hidden(*depth, TapNodeHash::from_byte_array(*hash))
                .expect("tap tree should be valid");
        }

        builder
            .finalize(SECP256K1, internal_key)
            .expect("tap tree should be valid")
    }

    fn tapleaf_hash(cmr: Cmr) -> [u8; 32] {
        TapLeafHash::from_script(&Self::cmr_script(cmr), leaf_version()).to_byte_array()
    }

    fn control_block(spend_info: &TaprootSpendInfo, cmr: Cmr) -> Vec<u8> {
        Self::cmr_control_block(spend_info, cmr).serialize()
    }

    fn tr_address(spend_info: &TaprootSpendInfo, network: &ElementsNetwork) -> Address {
        Address::p2tr(
            SECP256K1,
            spend_info.internal_key(),
            spend_info.merkle_root(),
            None,
            network.address_params(),
        )
    }

    fn output_script(txout: &TxOut) -> &Script {
        &txout.script_pubkey
    }

    fn spent_outputs(pst: &PartiallySignedTransaction) -> Result<Vec<TxOut>, ProgramError> {
        pst.inputs()
            .iter()
            .enumerate()
            .map(|(input_index, input)| {
                input
                    .witness_utxo
                    .clone()
                    .ok_or(ProgramError::MissingWitnessUtxo { input_index })
            })
            .collect()
    }

    fn env(
        pst: &PartiallySignedTransaction,
        spent_outputs: Vec<TxOut>,
        input_index: u32,
        cmr: Cmr,
        spend_info: &TaprootSpendInfo,
        network: &ElementsNetwork,
    ) -> Result<ElementsEnv<Arc<Transaction>>, ProgramError> {
        let utxos = spent_outputs
            .into_iter()
            .map(|txout| ElementsUtxo {
                script_pubkey: txout.script_pubkey,
                asset: txout.asset,
                value: txout.value,
            })
            .collect();

        Ok(ElementsEnv::new(
            Arc::new(pst.extract_tx()?),
            utxos,
            input_index,
            cmr,
            Self::cmr_control_block(spend_info, cmr),
            None,
            network.genesis_block_hash(),
        ))
    }

    fn sighash_all(env: &ElementsEnv<Arc<Transaction>>) -> [u8; 32] {
        env.c_tx_env().sighash_all().to_byte_array()
    }

    fn is_signature_jet(jet: &ElementsJet) -> bool {
        matches!(jet, ElementsJet::Bip0340Verify | ElementsJet::CheckSigVerify)
    }

    // A Simplicity leaf takes exactly two stack items, and Elements' policy rejects annexes
    fn pad_witness_stack(cost: Cost, stack: &mut Vec<Vec<u8>>) -> Result<(), ProgramError> {
        Err(ProgramError::insufficient_budget(cost, stack))
    }
}

impl Elements {
    fn cmr_script(cmr: Cmr) -> Script {
        Script::from(cmr.as_ref().to_vec())
    }

    fn cmr_control_block(spend_info: &TaprootSpendInfo, cmr: Cmr) -> ControlBlock {
        spend_info
            .control_block(&(Self::cmr_script(cmr), leaf_version()))
            .expect("control block should exist")
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::Arguments;
    use simplicityhl::elements::pset::{Input, PartiallySignedTransaction};
    use simplicityhl::elements::{AssetId, Script, TxOut, confidential};

    use crate::elements::{ElementsNetwork, Program};
    use crate::program::{ProgramError, ProgramTrait};

    const PROGRAM: &str = "fn main() {}";

    fn stateful(slots: usize) -> Program {
        Program::new(PROGRAM, Arguments::default()).with_storage_capacity(slots)
    }

    fn make_pset_with_script(script: Script) -> PartiallySignedTransaction {
        let txout = TxOut {
            asset: confidential::Asset::Explicit(AssetId::from_byte_array([0xAA; 32])),
            value: confidential::Value::Explicit(1000),
            script_pubkey: script,
            ..Default::default()
        };
        let input = Input {
            witness_utxo: Some(txout),
            ..Default::default()
        };

        let mut pst = PartiallySignedTransaction::new_v2();

        pst.add_input(input);

        pst
    }

    #[test]
    fn storage_changes_the_address_but_not_the_cmr() {
        let one = stateful(1);
        let network = ElementsNetwork::LiquidTestnet;
        let address = one.get_tr_address(&network);

        let mut other = one.clone();
        other.set_storage_at(0, vec![0x01; Program::STORAGE_SLOT_BYTES]);

        assert_ne!(address, other.get_tr_address(&network));
        assert_eq!(address, one.get_tr_address(&network));
        assert_eq!(one.get_cmr(), other.get_cmr());
        assert_eq!(one.get_tapleaf_hash(), other.get_tapleaf_hash());
    }

    #[test]
    fn get_env_checks_the_script_pubkey() {
        let program = stateful(0);
        let network = ElementsNetwork::default_regtest();

        let correct_script = program.get_script_pubkey(&network);
        let wrong_script = Script::new();

        let mut pst = make_pset_with_script(wrong_script);

        let correct_txout = TxOut {
            asset: confidential::Asset::Explicit(AssetId::from_byte_array([0xAA; 32])),
            value: confidential::Value::Explicit(1000),
            script_pubkey: correct_script,
            ..Default::default()
        };

        pst.add_input(Input {
            witness_utxo: Some(correct_txout),
            ..Default::default()
        });

        // Input 0 spends a script that is not the program's
        assert!(matches!(
            program.get_env(&pst, 0, &network).unwrap_err(),
            ProgramError::ScriptPubkeyMismatch { .. }
        ));

        assert!(program.get_env(&pst, 1, &network).is_ok());
    }

    #[test]
    fn input_without_witness_utxo_is_an_error() {
        let network = ElementsNetwork::default_regtest();
        let program = stateful(0);
        let mut pst = PartiallySignedTransaction::new_v2();

        pst.add_input(Input::default());
        pst.add_input(Input {
            witness_utxo: Some(TxOut {
                script_pubkey: program.get_script_pubkey(&network),
                ..Default::default()
            }),
            ..Default::default()
        });

        assert!(matches!(
            program.get_env(&pst, 1, &network).unwrap_err(),
            ProgramError::MissingWitnessUtxo { input_index: 0 }
        ));
    }

    #[test]
    fn max_storage_slots_fit_the_taproot_tree() {
        let network = ElementsNetwork::default_regtest();

        let _ = stateful(Program::MAX_STORAGE_SLOTS).get_tr_address(&network);
    }
}
