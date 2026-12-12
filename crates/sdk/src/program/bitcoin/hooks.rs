use std::sync::Arc;

use simplicityhl::simplicity::Cmr;
use simplicityhl::simplicity::bitcoin::hashes::Hash;
use simplicityhl::simplicity::bitcoin::secp256k1::SECP256K1;
use simplicityhl::simplicity::bitcoin::taproot::{
    ControlBlock, LeafVersion, TapLeafHash, TapNodeHash, TaprootBuilder, TaprootSpendInfo,
};
use simplicityhl::simplicity::bitcoin::{Address, Network, Psbt, ScriptBuf, Transaction, TxOut, XOnlyPublicKey};
use simplicityhl::simplicity::jet::Bitcoin as BitcoinJet;
use simplicityhl::simplicity::jet::bitcoin::BitcoinEnv;

use crate::bitcoin::BitcoinNetwork;
use crate::program::ProgramError;
use crate::program::hooks::ProgramHooks;
use crate::target::Bitcoin;

impl ProgramHooks for Bitcoin {
    type TaprootSpendInfo = TaprootSpendInfo;

    fn taproot_spend_info(
        internal_key: XOnlyPublicKey,
        cmr: Cmr,
        cmr_depth: usize,
        hidden: &[([u8; 32], usize)],
    ) -> TaprootSpendInfo {
        let mut builder = TaprootBuilder::new()
            .add_leaf_with_ver(Self::depth(cmr_depth), Self::cmr_script(cmr), Self::leaf_version())
            .expect("tap tree should be valid");

        for (hash, depth) in hidden {
            builder = builder
                .add_hidden_node(Self::depth(*depth), TapNodeHash::assume_hidden(*hash))
                .expect("tap tree should be valid");
        }

        builder
            .finalize(SECP256K1, internal_key)
            .expect("tap tree should be valid")
    }

    fn tapleaf_hash(cmr: Cmr) -> [u8; 32] {
        TapLeafHash::from_script(&Self::cmr_script(cmr), Self::leaf_version()).to_byte_array()
    }

    fn control_block(spend_info: &TaprootSpendInfo, cmr: Cmr) -> Vec<u8> {
        Self::cmr_control_block(spend_info, cmr).serialize()
    }

    fn tr_address(spend_info: &TaprootSpendInfo, network: &BitcoinNetwork) -> Address {
        Address::p2tr(
            SECP256K1,
            spend_info.internal_key(),
            spend_info.merkle_root(),
            Network::from(*network),
        )
    }

    fn address_script(address: &Address) -> ScriptBuf {
        address.script_pubkey()
    }

    fn script_bytes(script: &ScriptBuf) -> &[u8] {
        script.as_bytes()
    }

    fn output_script(txout: &TxOut) -> &ScriptBuf {
        &txout.script_pubkey
    }

    fn spent_outputs(pst: &Psbt) -> Result<Vec<TxOut>, ProgramError> {
        pst.inputs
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
        pst: &Psbt,
        spent_outputs: Vec<TxOut>,
        input_index: u32,
        cmr: Cmr,
        spend_info: &TaprootSpendInfo,
        _network: &BitcoinNetwork,
    ) -> Result<BitcoinEnv<Arc<Transaction>>, ProgramError> {
        Ok(BitcoinEnv::new(
            Arc::new(pst.unsigned_tx.clone()),
            &spent_outputs,
            input_index,
            cmr,
            Self::cmr_control_block(spend_info, cmr),
        ))
    }

    fn sighash_all(env: &BitcoinEnv<Arc<Transaction>>) -> [u8; 32] {
        env.c_tx_env().sighash_all().to_byte_array()
    }

    fn is_signature_jet(jet: &BitcoinJet) -> bool {
        matches!(jet, BitcoinJet::Bip0340Verify | BitcoinJet::CheckSigVerify)
    }
}

impl Bitcoin {
    fn leaf_version() -> LeafVersion {
        LeafVersion::from_consensus(0xbe).expect("constant leaf version")
    }

    fn depth(depth: usize) -> u8 {
        u8::try_from(depth).expect("tap tree depth should be at most 128")
    }

    fn cmr_script(cmr: Cmr) -> ScriptBuf {
        ScriptBuf::from_bytes(cmr.as_ref().to_vec())
    }

    fn cmr_control_block(spend_info: &TaprootSpendInfo, cmr: Cmr) -> ControlBlock {
        spend_info
            .control_block(&(Self::cmr_script(cmr), Self::leaf_version()))
            .expect("control block should exist")
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::simplicity::bitcoin::absolute::LockTime;
    use simplicityhl::simplicity::bitcoin::transaction::Version;
    use simplicityhl::simplicity::bitcoin::{Amount, TxIn};
    use simplicityhl::{Arguments, WitnessValues};

    use crate::bitcoin::Program;
    use crate::elements::{ElementsNetwork, Program as ElementsProgram};
    use crate::program::ProgramTrait;

    use super::*;

    const PROGRAM: &str = "fn main() {}";

    #[test]
    fn cmr_matches_elements_but_address_differs() {
        let program = Program::new(PROGRAM, Arguments::default()).with_debug_symbols(false);
        let elements = ElementsProgram::new(PROGRAM, Arguments::default()).with_debug_symbols(false);

        assert_eq!(program.get_cmr(), elements.get_cmr());
        assert_ne!(
            program.get_script_pubkey(&BitcoinNetwork::Regtest).as_bytes(),
            elements
                .get_script_pubkey(&ElementsNetwork::default_regtest())
                .as_bytes()
        );
    }

    #[test]
    fn program_runs_on_bitcoin_env() {
        let network = BitcoinNetwork::Regtest;
        let program = Program::new(PROGRAM, Arguments::default());

        let tx = Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![TxIn::default()],
            output: Vec::new(),
        };
        let mut pst = Psbt::from_unsigned_tx(tx).unwrap();

        pst.inputs[0].witness_utxo = Some(TxOut {
            value: Amount::from_sat(1000),
            script_pubkey: program.get_script_pubkey(&network),
        });

        let stack = program.finalize(&pst, &WitnessValues::default(), 0, &network).unwrap();

        assert_eq!(stack.len(), 4);
        assert_eq!(stack[3][0] & 0xfe, 0xbe);
    }
}
