use std::sync::Arc;

use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::{Address, Script, Transaction, TxOut, taproot};
use simplicityhl::simplicity::bitcoin::secp256k1;
use simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplicityhl::simplicity::{RedeemNode, leaf_version};
use simplicityhl::{Parameters, WitnessTypes, WitnessValues};

use crate::elements::ElementsNetwork;
use crate::target::Elements;
use crate::utils::{check_budget, hash_script, tap_data_hash};

use crate::program::{Program, ProgramError, ProgramTrait, UnverifiedEnv};

impl ProgramTrait<Elements> for Program<Elements> {
    fn get_argument_types(&self) -> Result<Parameters, ProgramError> {
        self.get_argument_types()
    }

    fn get_witness_types(&self) -> Result<WitnessTypes, ProgramError> {
        self.get_witness_types()
    }

    fn get_env(
        &self,
        pst: &PartiallySignedTransaction,
        input_index: usize,
        network: &ElementsNetwork,
    ) -> Result<ElementsEnv<Arc<Transaction>>, ProgramError> {
        let genesis_hash = network.genesis_block_hash();
        let cmr = self.cmr()?;
        let utxos: Vec<TxOut> = pst
            .inputs()
            .iter()
            .enumerate()
            .map(|(input_index, input)| {
                input
                    .witness_utxo
                    .clone()
                    .ok_or(ProgramError::MissingWitnessUtxo { input_index })
            })
            .collect::<Result<_, _>>()?;

        if utxos.len() <= input_index {
            return Err(ProgramError::UtxoIndexOutOfBounds {
                input_index,
                utxo_count: utxos.len(),
            });
        }

        let target_utxo = &utxos[input_index];
        let script_pubkey = self.get_tr_address(network).script_pubkey();

        if target_utxo.script_pubkey != script_pubkey {
            return Err(ProgramError::ScriptPubkeyMismatch {
                expected_hash: script_pubkey.script_hash().to_string(),
                actual_hash: target_utxo.script_pubkey.script_hash().to_string(),
            });
        }

        Ok(ElementsEnv::new(
            Arc::new(pst.extract_tx()?),
            utxos
                .iter()
                .map(|utxo| ElementsUtxo {
                    script_pubkey: utxo.script_pubkey.clone(),
                    asset: utxo.asset,
                    value: utxo.value,
                })
                .collect(),
            u32::try_from(input_index)?,
            cmr,
            self.control_block()?,
            None,
            genesis_hash,
        ))
    }

    fn finalize(
        &self,
        pst: &PartiallySignedTransaction,
        witness: &WitnessValues,
        input_index: usize,
        network: &ElementsNetwork,
    ) -> Result<Vec<Vec<u8>>, ProgramError> {
        let env = self.get_env(pst, input_index, network)?;
        let pruned = self.prune(witness, input_index, &env)?;

        self.witness_stack(&pruned)
    }

    fn finalize_unverified(
        &self,
        pst: &PartiallySignedTransaction,
        witness: &WitnessValues,
        input_index: usize,
        network: &ElementsNetwork,
    ) -> Result<Vec<Vec<u8>>, ProgramError> {
        let env = self.get_env(pst, input_index, network)?;
        let pruned = self.prune(witness, input_index, &UnverifiedEnv::<Elements>::new(&env))?;

        self.witness_stack(&pruned)
    }
}

impl Program<Elements> {
    /// The program's unconfidential Taproot address on `network`.
    ///
    /// # Panics
    /// Panics if the program doesn't compile.
    #[must_use]
    pub fn get_tr_address(&self, network: &ElementsNetwork) -> Address {
        let spend_info = self.taproot_spending_info().unwrap_or_else(|error| panic!("{error}"));

        Address::p2tr(
            secp256k1::SECP256K1,
            spend_info.internal_key(),
            spend_info.merkle_root(),
            None,
            network.address_params(),
        )
    }

    /// The script of the program's address on `network`, which locks the outputs the program
    /// controls.
    ///
    /// # Panics
    /// Panics if the program doesn't compile.
    #[must_use]
    pub fn get_script_pubkey(&self, network: &ElementsNetwork) -> Script {
        self.get_tr_address(network).script_pubkey()
    }

    /// The SHA-256 hash of [`Program::get_script_pubkey`], as Esplora's `scripthash` endpoints
    /// and the `jet::output_script_hash` family use.
    ///
    /// # Panics
    /// Panics if the program doesn't compile.
    #[must_use]
    pub fn get_script_hash(&self, network: &ElementsNetwork) -> [u8; 32] {
        hash_script(&self.get_script_pubkey(network))
    }

    /// The tapleaf hash of the program's leaf. Storage doesn't affect this hash.
    ///
    /// # Panics
    /// Panics if the `SimplicityHL` compilation fails.
    #[must_use]
    pub fn get_tapleaf_hash(&self) -> [u8; 32] {
        let (script, version) = self.script_version().unwrap_or_else(|error| panic!("{error}"));

        taproot::TapLeafHash::from_script(&script, version).to_byte_array()
    }

    fn script_version(&self) -> Result<(Script, taproot::LeafVersion), ProgramError> {
        let cmr = self.cmr()?;
        let script = Script::from(cmr.as_ref().to_vec());

        Ok((script, leaf_version()))
    }

    fn taproot_spending_info(&self) -> Result<&taproot::TaprootSpendInfo, ProgramError> {
        if let Some(spend_info) = self.spend_info.get() {
            return Ok(spend_info);
        }

        let mut builder = taproot::TaprootBuilder::new();
        let (script, version) = self.script_version()?;
        let depths = Self::taproot_leaf_depths(1 + self.get_storage_len());

        builder = builder
            .add_leaf_with_ver(depths[0], script, version)
            .expect("tap tree should be valid");

        for (slot, depth) in self.get_storage().iter().zip(depths.into_iter().skip(1)) {
            builder = builder
                .add_hidden(
                    depth,
                    taproot::TapNodeHash::from_byte_array(tap_data_hash(slot).to_byte_array()),
                )
                .expect("tap tree should be valid");
        }

        let spend_info = builder
            .finalize(secp256k1::SECP256K1, self.pub_key)
            .expect("tap tree should be valid");

        Ok(self.spend_info.get_or_init(|| spend_info))
    }

    /// The witness stack of a spend with `pruned`, checked against its budget.
    fn witness_stack(&self, pruned: &RedeemNode) -> Result<Vec<Vec<u8>>, ProgramError> {
        let (simplicity_program_bytes, simplicity_witness_bytes) = pruned.to_vec_with_witness();
        let cmr = pruned.cmr();

        let stack = vec![
            simplicity_witness_bytes,
            simplicity_program_bytes,
            cmr.as_ref().to_vec(),
            self.control_block()?.serialize(),
        ];

        check_budget(pruned.bounds().cost, &stack)?;

        Ok(stack)
    }

    fn control_block(&self) -> Result<taproot::ControlBlock, ProgramError> {
        let info = self.taproot_spending_info()?;
        let script_ver = self.script_version()?;

        Ok(info.control_block(&script_ver).expect("control block should exist"))
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::Arguments;
    use simplicityhl::elements::pset::Input;
    use simplicityhl::elements::{AssetId, confidential};

    use crate::elements::Program;

    use super::*;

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
