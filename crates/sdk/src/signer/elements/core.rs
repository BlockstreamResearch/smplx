use std::ops::Deref;

#[cfg(feature = "provider")]
use simplicityhl::elements::AssetId;
use simplicityhl::elements::pset::PartiallySignedTransaction;
use simplicityhl::elements::secp256k1_zkp::ecdsa;
use simplicityhl::elements::{Address, Script, Transaction};

use elements_miniscript::bitcoin::bip32::DerivationPath;
use elements_miniscript::bitcoin::{PrivateKey, PublicKey};
use elements_miniscript::elements::sighash::SighashCache;
use elements_miniscript::psbt::PsbtExt;

#[cfg(feature = "provider")]
use crate::elements::UTXO;
use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::target::Elements;

/// The blinding key of an Elements signer and its confidential address.
#[doc(hidden)]
pub struct Blinding {
    pub(super) key: PrivateKey,
    pub(super) confidential_address: Address,
}

impl Signer<Elements> {
    /// The wallet's address with its SLIP-77 blinding key. Funds sent here arrive confidential.
    #[must_use]
    pub fn get_confidential_address(&self) -> Address {
        self.blinding.confidential_address.clone()
    }

    /// The public key of [`Signer::get_blinding_private_key`].
    #[must_use]
    pub fn get_blinding_public_key(&self) -> PublicKey {
        self.get_blinding_private_key().public_key(&self.secp)
    }

    /// The private key linked to confidential payload blinding, derived from the master SLIP77 key
    /// and the script public key of the address.
    #[must_use]
    pub fn get_blinding_private_key(&self) -> PrivateKey {
        self.blinding.key
    }

    /// Finds usable UTXOs belonging to the specific `AssetId`, skipping unreadable outputs.
    ///
    /// # Errors
    /// Returns a `SignerError` if querying the provider fails.
    #[cfg(feature = "provider")]
    pub fn get_utxos_asset(&self, asset: AssetId) -> Result<Vec<UTXO>, SignerError> {
        self.get_utxos_filter(&|utxo| utxo.asset().is_ok_and(|id| id == asset), &|utxo| {
            utxo.asset().is_ok_and(|id| id == asset)
        })
    }

    /// The wallet's explicit UTXOs that pass `explicit_filter`, followed by its unblinded
    /// confidential UTXOs that pass `confidential_filter`.
    ///
    /// Outputs with null fields, unresolved partial commitments, or proofs that
    /// cannot be rewound with the wallet key are skipped. Already supplied secrets
    /// are preserved. A single unreadable payment must not block usable funds.
    ///
    /// # Errors
    /// Returns a `SignerError` if retrieving remote outputs fails.
    #[cfg(feature = "provider")]
    pub fn get_utxos_filter(
        &self,
        explicit_filter: &dyn Fn(&UTXO) -> bool,
        confidential_filter: &dyn Fn(&UTXO) -> bool,
    ) -> Result<Vec<UTXO>, SignerError> {
        // Fetch explicit and confidential utxos
        let fetched_utxos = self
            .get_provider()?
            .fetch_address_utxos(&self.get_confidential_address())?;

        let mut all_utxos = Vec::new();
        let mut confidential_utxos = Vec::new();

        for mut utxo in fetched_utxos {
            if utxo.txout.asset.is_null() || utxo.txout.value.is_null() {
                continue;
            }

            if utxo.is_explicit() {
                all_utxos.push(utxo);
                continue;
            }

            if utxo.secrets.is_none() {
                let blinding_key = self.get_blinding_private_key();
                let Ok(secrets) = utxo.txout.unblind(&self.secp, blinding_key.inner) else {
                    // Payments to this script may use a foreign blinding key or
                    // an asset-only commitment. Neither can fund this wallet.
                    continue;
                };

                utxo.secrets = Some(secrets);
            }

            confidential_utxos.push(utxo);
        }

        all_utxos.retain(explicit_filter);
        confidential_utxos.retain(confidential_filter);

        all_utxos.extend(confidential_utxos);

        Ok(all_utxos)
    }

    pub(super) fn sign_input_with(
        &self,
        pst: &PartiallySignedTransaction,
        sighash_cache: &mut SighashCache<impl Deref<Target = Transaction>>,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<(PublicKey, ecdsa::Signature), SignerError> {
        let message = pst
            .sighash_msg(input_index, sighash_cache, None, self.network.genesis_block_hash())?
            .to_secp_msg();

        let private_key = self.get_private_key_at(derivation_path)?;
        let public_key = private_key.public_key(&self.secp);

        let script_pubkey = pst.inputs()[input_index]
            .witness_utxo
            .as_ref()
            .map(|utxo| &utxo.script_pubkey);

        if let Some(script_pubkey) = script_pubkey.filter(|script| script.is_v0_p2wpkh())
            && *script_pubkey != Script::new_v0_wpkh(&public_key.wpubkey_hash().expect("the key is compressed"))
        {
            return Err(SignerError::KeyMismatch(input_index));
        }

        let signature = self.secp.sign_ecdsa_low_r(&message, &private_key.inner);

        Ok((public_key, signature))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::str::FromStr;

    use bip39::rand::thread_rng;

    use simplicityhl::WitnessValues;
    use simplicityhl::elements::confidential::{Asset, AssetBlindingFactor, Value, ValueBlindingFactor};
    use simplicityhl::elements::{OutPoint, TxOut, TxOutSecrets, Txid};

    use crate::elements::{
        ChangeOutput, ElementsNetwork, EsploraProvider, FinalTransaction, PartialInput, PartialOutput, Signer,
        TxReceipt,
    };
    use crate::program::ProgramTrait;
    use crate::provider::{ProviderError, ProviderTrait};
    use crate::transaction::{FinalTransactionError, NativeSignature, PartialInputError};
    use crate::utils::random_mnemonic;

    use super::*;

    const MNEMONIC: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    struct StubProvider {
        network: ElementsNetwork,
        utxos: Vec<UTXO>,
    }

    impl ProviderTrait<Elements> for StubProvider {
        fn get_network(&self) -> &ElementsNetwork {
            &self.network
        }

        fn fetch_address_utxos(&self, _: &Address) -> Result<Vec<UTXO>, ProviderError> {
            Ok(self.utxos.clone())
        }

        fn fetch_fee_estimates(&self) -> Result<HashMap<String, f64>, ProviderError> {
            Ok(HashMap::from([("1".to_string(), 0.1)]))
        }

        fn broadcast_transaction(&self, _: &Transaction) -> Result<TxReceipt<'_>, ProviderError> {
            unimplemented!()
        }

        fn wait(&self, _: &Txid) -> Result<(), ProviderError> {
            unimplemented!()
        }

        fn fetch_tip_height(&self) -> Result<u32, ProviderError> {
            unimplemented!()
        }

        fn fetch_tip_block_hash(&self) -> Result<String, ProviderError> {
            unimplemented!()
        }

        fn fetch_tip_timestamp(&self) -> Result<u64, ProviderError> {
            unimplemented!()
        }

        fn fetch_block_hash_at_height(&self, _: u32) -> Result<String, ProviderError> {
            unimplemented!()
        }

        fn fetch_block_txids(&self, _: &str) -> Result<Vec<Txid>, ProviderError> {
            unimplemented!()
        }

        fn fetch_block(&self, _: &str) -> Result<simplicityhl::elements::Block, ProviderError> {
            unimplemented!()
        }

        fn fetch_transaction(&self, _: &Txid) -> Result<Transaction, ProviderError> {
            unimplemented!()
        }

        fn fetch_scripthash_utxos(&self, _: &Script) -> Result<Vec<UTXO>, ProviderError> {
            unimplemented!()
        }
    }

    fn wallet_with(utxos: impl FnOnce(&Signer) -> Vec<UTXO>) -> Signer {
        let network = ElementsNetwork::default_regtest();
        let utxos = utxos(&Signer::from_mnemonic(MNEMONIC, network));

        Signer::new(MNEMONIC, Box::new(StubProvider { network, utxos }))
    }

    fn explicit_coin(signer: &Signer, vout: u32, amount: u64) -> UTXO {
        UTXO::explicit(
            OutPoint::new(Txid::from_byte_array([0x02; 32]), vout),
            signer.get_address().script_pubkey(),
            amount,
            signer.network.policy_asset(),
        )
    }

    fn confidential_coin(signer: &Signer, vout: u32, amount: u64) -> UTXO {
        let asset = signer.network.policy_asset();
        let spent = [TxOutSecrets::new(
            asset,
            AssetBlindingFactor::zero(),
            amount,
            ValueBlindingFactor::zero(),
        )];
        let (txout, ..) = TxOut::new_not_last_confidential(
            &mut thread_rng(),
            &signer.secp,
            amount,
            &signer.get_confidential_address(),
            asset,
            &spent,
        )
        .unwrap();

        UTXO {
            outpoint: OutPoint::new(Txid::from_byte_array([0x02; 32]), vout),
            txout,
            secrets: None,
        }
    }

    fn create_signer() -> Signer {
        let url = "https://blockstream.info/liquidtestnet/api".to_string();
        let network = ElementsNetwork::Liquid;

        Signer::new(random_mnemonic().as_str(), Box::new(EsploraProvider::new(url, network)))
    }

    fn confidential_input(signer: &Signer, value: u64) -> PartialInput {
        use simplicityhl::elements::confidential::{AssetBlindingFactor, ValueBlindingFactor};
        use simplicityhl::elements::{TxOut, TxOutSecrets};

        let asset = signer.network.policy_asset();
        let asset_bf = AssetBlindingFactor::new(&mut thread_rng());
        let value_bf = ValueBlindingFactor::new(&mut thread_rng());

        PartialInput::new(UTXO {
            outpoint: OutPoint::new(Txid::from_byte_array([0x01; 32]), 0),
            txout: TxOut {
                asset: Asset::new_confidential(&signer.secp, asset, asset_bf),
                value: Value::new_confidential_from_assetid(&signer.secp, value, asset, value_bf, asset_bf),
                ..TxOut::default()
            },
            secrets: Some(TxOutSecrets::new(asset, asset_bf, value, value_bf)),
        })
    }

    #[test]
    fn inputs_whose_secrets_do_not_open_them_are_refused() {
        let signer = create_signer();
        let mut input = confidential_input(&signer, 100_000);

        input.secrets.as_mut().unwrap().value = 100_001;

        let mut ft = FinalTransaction::new();

        ft.add_input(input, Some(NativeSignature::Ecdsa));
        ft.add_output(
            PartialOutput::new(
                signer.get_address().script_pubkey(),
                50_000,
                signer.network.policy_asset(),
            )
            .with_blinding_key(signer.get_blinding_public_key()),
        );

        for result in [
            signer.estimate_strict(&ft, 1.0).map(|_| ()),
            signer.sign_witnesses(&ft).map(|_| ()),
        ] {
            assert!(matches!(
                result,
                Err(SignerError::PartialInput(PartialInputError::AmountMismatch(_)))
            ));
        }
    }

    #[test]
    fn explicit_change_target_cannot_balance_a_confidential_input() {
        let signer = create_signer();
        let mut ft = FinalTransaction::new();

        ft.add_input(confidential_input(&signer, 100_000), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(
            signer.get_address().script_pubkey(),
            50_000,
            signer.network.policy_asset(),
        ));
        ft.add_change(ChangeOutput::new(signer.get_address().script_pubkey()));

        assert!(matches!(
            signer.estimate_strict(&ft, 1.0),
            Err(SignerError::ConfidentialInputWithoutBlindedOutput)
        ));
    }

    #[test]
    fn explicit_change_target_is_allowed_with_a_blinded_output() {
        let signer = create_signer();
        let mut ft = FinalTransaction::new();

        ft.add_input(confidential_input(&signer, 100_000), Some(NativeSignature::Ecdsa));
        ft.add_output(
            PartialOutput::new(
                signer.get_address().script_pubkey(),
                50_000,
                signer.network.policy_asset(),
            )
            .with_blinding_key(signer.get_blinding_public_key()),
        );
        ft.add_change(ChangeOutput::new(signer.get_address().script_pubkey()));

        assert!(!matches!(
            signer.estimate_strict(&ft, 1.0),
            Err(SignerError::ConfidentialInputWithoutBlindedOutput)
        ));
    }

    #[test]
    fn default_change_target_balances_a_confidential_input() {
        let signer = create_signer();
        let mut ft = FinalTransaction::new();

        ft.add_input(confidential_input(&signer, 100_000), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(
            signer.get_address().script_pubkey(),
            50_000,
            signer.network.policy_asset(),
        ));

        assert!(!matches!(
            signer.estimate_strict(&ft, 1.0),
            Err(SignerError::ConfidentialInputWithoutBlindedOutput)
        ));
    }

    #[test]
    fn strict_fee_refuses_a_single_blinded_output_of_explicit_inputs() {
        let signer = create_signer();
        let blinded = PartialOutput::new(
            signer.get_address().script_pubkey(),
            50_000,
            signer.network.policy_asset(),
        )
        .with_blinding_key(signer.get_blinding_public_key());
        let mut ft = FinalTransaction::new();

        ft.add_input(
            PartialInput::new(explicit_coin(&signer, 0, 100_000)),
            Some(NativeSignature::Ecdsa),
        );
        ft.add_output(blinded.clone());

        assert!(matches!(
            Signer::estimate_strict_fee(&ft, &signer.network, 1.0),
            Err(SignerError::SingleBlindedOutput)
        ));

        ft.add_output(blinded);

        assert!(Signer::estimate_strict_fee(&ft, &signer.network, 1.0).is_ok());
    }

    #[test]
    fn keys_correspond_to_address() {
        let signer = create_signer();

        let address = signer.get_address();
        let pubkey = signer.get_ecdsa_public_key();

        let derived_addr = Address::p2wpkh(
            &pubkey,
            None,
            signer.get_provider().unwrap().get_network().address_params(),
        );

        assert_eq!(derived_addr.to_string(), address.to_string());
    }

    #[test]
    fn prints_addresses() {
        let signer = create_signer();

        println!("{}", signer.get_address());
        println!("{}", signer.get_confidential_address());
    }

    #[test]
    fn input_without_known_amount_is_an_error() {
        use simplicityhl::elements::TxOut;

        let signer = create_signer();
        let outpoint = OutPoint::new(Txid::from_byte_array([0x03; 32]), 1);

        let mut ft = FinalTransaction::new();
        ft.add_input(
            PartialInput::new(UTXO {
                outpoint,
                txout: TxOut::default(),
                secrets: None,
            }),
            Some(NativeSignature::Ecdsa),
        );

        assert!(matches!(
            signer.sign_witnesses(&ft),
            Err(SignerError::PartialInput(PartialInputError::UnknownAmount(unknown))) if unknown == outpoint
        ));
    }

    #[test]
    fn sign_witnesses_leaves_failing_programs_for_the_caller_to_execute() {
        use simplicityhl::Arguments;

        use simplicityhl::simplicity::bit_machine::ExecutionError;

        use crate::elements::Program;
        use crate::program::ProgramError;
        use crate::transaction::ProgramInput;

        let signer = create_signer();
        let program = Program::new("fn main() { assert!(false); }", Arguments::default());

        let mut ft = FinalTransaction::new();
        // A native input first, so the program sits at index 1
        ft.add_input(
            PartialInput::new(UTXO::explicit(
                OutPoint::new(Txid::from_byte_array([0x01; 32]), 0),
                Script::new(),
                1000,
                signer.network.policy_asset(),
            )),
            Some(NativeSignature::Ecdsa),
        );
        ft.add_program_input(
            PartialInput::new(UTXO::explicit(
                OutPoint::new(Txid::from_byte_array([0x02; 32]), 0),
                program.get_script_pubkey(&signer.network),
                1000,
                signer.network.policy_asset(),
            )),
            ProgramInput::new(Box::new(program.clone()), WitnessValues::default()),
            None,
        );

        let (pst, signed_witnesses) = signer.sign_witnesses(&ft).unwrap();

        assert_eq!(signed_witnesses.len(), 1);
        assert!(signed_witnesses.contains_key(&1));
        assert!(pst.inputs()[0].final_script_witness.is_some());
        assert!(pst.inputs()[1].final_script_witness.is_none());

        // The caller executes against the signed transaction and observes the program's own failure
        assert!(matches!(
            program.finalize(&pst, &signed_witnesses[&1], 1, &signer.network),
            Err(ProgramError::Pruning(ExecutionError::JetFailed(_)))
        ));

        assert!(matches!(
            signer.sign_tx(&ft),
            Err(SignerError::Program(ProgramError::ProgramExecution {
                input_index: 1,
                ..
            }))
        ));
    }

    #[test]
    fn unresolved_inputs_are_rejected_before_signing() {
        let signer = create_signer();
        let network = signer.network;
        let (amount_in, amount_out, fee_rate) = (100_000, 10_000, 100.);

        let script = signer.get_address().script_pubkey();
        let funding = UTXO {
            outpoint: OutPoint::new(Txid::from_byte_array(Default::default()), 0),
            txout: TxOut {
                script_pubkey: script.clone(),
                ..TxOut::new_fee(amount_in, network.policy_asset())
            },
            secrets: None,
        };

        let mut ft = FinalTransaction::new();
        ft.add_input(PartialInput::new(funding.clone()), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(script.clone(), amount_out, network.policy_asset()));

        // The signer can finalize valid caller-selected inputs successfully.
        let (funded, _) = signer.finalize_strict(&ft, fee_rate).unwrap();
        assert_eq!(funded.input.len(), 1);
        funded.verify_tx_amt_proofs(&signer.secp, &[funding.txout]).unwrap();

        // Adding a malformed input.
        let mixed = UTXO {
            outpoint: OutPoint::new(Txid::from_byte_array(Default::default()), 0),
            txout: TxOut {
                asset: Asset::new_confidential(
                    &signer.secp,
                    network.policy_asset(),
                    AssetBlindingFactor::new(&mut thread_rng()),
                ),
                value: Value::Explicit(600),
                script_pubkey: script,
                ..Default::default()
            },
            secrets: None,
        };
        ft.add_input(PartialInput::new(mixed), Some(NativeSignature::Ecdsa));

        // Direct accounting reports the unresolved input's position.
        assert_eq!(
            ft.calculate_fee_delta(&network),
            Err(FinalTransactionError::MissingInputSecrets { input_index: 1 })
        );
        assert_eq!(
            ft.is_balanced(),
            Err(FinalTransactionError::MissingInputSecrets { input_index: 1 })
        );
        assert!(matches!(
            ft.extract_pset(),
            Err(FinalTransactionError::MissingInputSecrets { input_index: 1 })
        ));

        // Signer entry points preserve the error identifying the unresolved outpoint.
        for result in [
            signer.estimate_strict(&ft, 100.0).map(|_| ()),
            signer.finalize_strict(&ft, 100.0).map(|_| ()),
            signer.sign_witnesses(&ft).map(|_| ()),
            signer.sign_tx(&ft).map(|_| ()),
        ] {
            assert!(matches!(
                result,
                Err(SignerError::PartialInput(PartialInputError::UnknownAmount(_)))
            ));
        }
    }

    #[test]
    fn coin_selection_skips_a_coin_listed_twice() {
        let signer = wallet_with(|owner| vec![explicit_coin(owner, 0, 100_000), explicit_coin(owner, 0, 100_000)]);

        let mut ft = FinalTransaction::new();
        ft.add_output(PartialOutput::new(
            signer.get_address().script_pubkey(),
            150_000,
            signer.network.policy_asset(),
        ));

        assert!(matches!(signer.finalize(&ft), Err(SignerError::NotEnoughFunds(_))));
    }

    #[test]
    fn explicit_change_skips_confidential_coins() {
        let signer = wallet_with(|owner| vec![explicit_coin(owner, 0, 50_000), confidential_coin(owner, 1, 100_000)]);
        let script = signer.get_address().script_pubkey();

        let mut ft = FinalTransaction::new();
        ft.add_output(PartialOutput::new(
            script.clone(),
            10_000,
            signer.network.policy_asset(),
        ));
        ft.add_change(ChangeOutput::new(script));

        let (tx, _) = signer.finalize(&ft).unwrap();

        assert_eq!(tx.input.len(), 1);
        assert_eq!(tx.input[0].previous_output.vout, 0);
    }

    #[test]
    fn invalid_fee_rates_and_duplicate_inputs_are_rejected() {
        let signer = create_signer();
        let coin = explicit_coin(&signer, 0, 100_000);

        let mut ft = FinalTransaction::new();
        ft.add_input(PartialInput::new(coin.clone()), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(
            signer.get_address().script_pubkey(),
            10_000,
            signer.network.policy_asset(),
        ));

        for fee_rate in [f32::NAN, -1.0, f32::INFINITY] {
            assert!(matches!(
                signer.finalize_strict(&ft, fee_rate),
                Err(SignerError::InvalidFeeRate(_))
            ));
            assert!(matches!(
                signer.estimate_strict(&ft, fee_rate),
                Err(SignerError::InvalidFeeRate(_))
            ));
        }

        ft.add_input(PartialInput::new(coin), Some(NativeSignature::Ecdsa));

        assert!(matches!(
            signer.finalize_strict(&ft, 100.0),
            Err(SignerError::FinalTransaction(
                FinalTransactionError::DuplicateInput { .. }
            ))
        ));
    }

    #[test]
    fn small_leftover_goes_to_the_fee_unless_a_blinded_output_needs_change() {
        let signer = create_signer();
        let policy = signer.network.policy_asset();
        let script = signer.get_address().script_pubkey();
        let coin = explicit_coin(&signer, 0, 100_000);

        let mut ft = FinalTransaction::new();
        ft.add_input(PartialInput::new(coin.clone()), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(script.clone(), 99_970, policy));

        let (tx, fee) = signer.finalize_strict(&ft, 100.0).unwrap();

        assert_eq!(tx.output.len(), 2, "the change is dropped");
        assert_eq!((fee, tx.fee_in(policy)), (30, 30));

        // Without change, the inputs minus the fee would reveal the only blinded output
        let mut ft = FinalTransaction::new();
        ft.add_input(PartialInput::new(coin), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(script, 99_970, policy).with_blinding_key(signer.get_blinding_public_key()));

        assert!(matches!(
            signer.finalize_strict(&ft, 100.0),
            Err(SignerError::NotEnoughFeeAmount(..))
        ));
    }

    #[test]
    fn derivation_path_must_own_the_input() {
        let signer = create_signer();
        let path = |path: &str| DerivationPath::from_str(path).unwrap();

        for valid in ["0/0", "0/7", "1/3", "2/7"] {
            assert!(Signer::check_derivation_path(&path(valid)).is_ok(), "{valid}");
        }
        for invalid in ["", "m", "7", "0/7h", "84h/1h/0h/0/7"] {
            assert!(Signer::check_derivation_path(&path(invalid)).is_err(), "{invalid}");
        }

        let sign_with = |relative: &str| {
            let mut ft = FinalTransaction::new();
            ft.add_input(
                PartialInput::new(explicit_coin(&signer, 0, 100_000)).with_derivation_path(path(relative)),
                Some(NativeSignature::Ecdsa),
            );
            ft.add_output(PartialOutput::new(
                Script::new(),
                100_000,
                signer.network.policy_asset(),
            ));

            signer.sign_tx(&ft)
        };

        assert!(sign_with("0/0").is_ok());
        assert!(matches!(sign_with("0/7"), Err(SignerError::KeyMismatch(0))));
    }
}
