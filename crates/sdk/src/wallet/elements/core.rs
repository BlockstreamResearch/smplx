#[cfg(feature = "provider")]
use simplicityhl::elements::AssetId;
#[cfg(feature = "provider")]
use simplicityhl::simplicity::bitcoin::secp256k1::SECP256K1;

#[cfg(feature = "provider")]
use crate::elements::UTXO;
use crate::target::Elements;
use crate::wallet::core::Wallet;
#[cfg(feature = "provider")]
use crate::wallet::error::WalletError;

impl Wallet<Elements> {
    /// Finds usable UTXOs belonging to the specific `AssetId`, skipping unreadable outputs.
    ///
    /// # Errors
    /// Returns a `WalletError` if querying the provider fails.
    #[cfg(feature = "provider")]
    pub fn get_utxos_asset(&self, asset: AssetId) -> Result<Vec<UTXO>, WalletError> {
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
    /// Returns a `WalletError` if retrieving remote outputs fails.
    #[cfg(feature = "provider")]
    pub fn get_utxos_filter(
        &self,
        explicit_filter: &dyn Fn(&UTXO) -> bool,
        confidential_filter: &dyn Fn(&UTXO) -> bool,
    ) -> Result<Vec<UTXO>, WalletError> {
        // Fetch explicit and confidential utxos
        let fetched_utxos = self
            .get_provider()?
            .fetch_address_utxos(&self.get_descriptor().get_confidential_address())?;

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
                let blinding_key = self.get_descriptor().get_blinding_private_key();
                let Ok(secrets) = utxo.txout.unblind(SECP256K1, blinding_key.inner) else {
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
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::str::FromStr;

    use bip39::rand::thread_rng;

    use simplicityhl::WitnessValues;
    use simplicityhl::elements::confidential::{Asset, AssetBlindingFactor, Value, ValueBlindingFactor};
    use simplicityhl::elements::{OutPoint, Script, Transaction, TxOut, TxOutSecrets, Txid};

    use elements_miniscript::bitcoin::bip32::DerivationPath;

    use crate::elements::{
        ChangeOutput, Descriptor, ElementsNetwork, EsploraProvider, FinalTransaction, PartialInput, PartialOutput,
        TxReceipt, Wallet,
    };
    use crate::program::ProgramTrait;
    use crate::provider::{ProviderError, ProviderTrait};
    use crate::signer::SignerError;
    use crate::transaction::{FinalTransactionError, NativeSignature, PartialInputError};
    use crate::utils::random_mnemonic;

    use simplicityhl::elements::Address;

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

    fn wallet_with(utxos: impl FnOnce(&Wallet) -> Vec<UTXO>) -> Wallet {
        let network = ElementsNetwork::default_regtest();
        let utxos = utxos(&Wallet::from_mnemonic(MNEMONIC, network));

        Wallet::new(MNEMONIC, Box::new(StubProvider { network, utxos }))
    }

    fn explicit_coin(wallet: &Wallet, vout: u32, amount: u64) -> UTXO {
        UTXO::explicit(
            OutPoint::new(Txid::from_byte_array([0x02; 32]), vout),
            wallet.get_address().script_pubkey(),
            amount,
            wallet.get_network().policy_asset(),
        )
    }

    fn confidential_coin(wallet: &Wallet, vout: u32, amount: u64) -> UTXO {
        let asset = wallet.get_network().policy_asset();
        let spent = [TxOutSecrets::new(
            asset,
            AssetBlindingFactor::zero(),
            amount,
            ValueBlindingFactor::zero(),
        )];
        let (txout, ..) = TxOut::new_not_last_confidential(
            &mut thread_rng(),
            SECP256K1,
            amount,
            &wallet.get_descriptor().get_confidential_address(),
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

    fn create_wallet() -> Wallet {
        let url = "https://blockstream.info/liquidtestnet/api".to_string();
        let network = ElementsNetwork::Liquid;

        Wallet::new(random_mnemonic().as_str(), Box::new(EsploraProvider::new(url, network)))
    }

    fn confidential_input(wallet: &Wallet, value: u64) -> PartialInput {
        use simplicityhl::elements::confidential::{AssetBlindingFactor, ValueBlindingFactor};
        use simplicityhl::elements::{TxOut, TxOutSecrets};

        let asset = wallet.get_network().policy_asset();
        let asset_bf = AssetBlindingFactor::new(&mut thread_rng());
        let value_bf = ValueBlindingFactor::new(&mut thread_rng());

        PartialInput::new(UTXO {
            outpoint: OutPoint::new(Txid::from_byte_array([0x01; 32]), 0),
            txout: TxOut {
                asset: Asset::new_confidential(SECP256K1, asset, asset_bf),
                value: Value::new_confidential_from_assetid(SECP256K1, value, asset, value_bf, asset_bf),
                ..TxOut::default()
            },
            secrets: Some(TxOutSecrets::new(asset, asset_bf, value, value_bf)),
        })
    }

    #[test]
    fn inputs_whose_secrets_do_not_open_them_are_refused() {
        let wallet = create_wallet();
        let mut input = confidential_input(&wallet, 100_000);

        input.secrets.as_mut().unwrap().value = 100_001;

        let mut ft = FinalTransaction::new();

        ft.add_input(input, Some(NativeSignature::Ecdsa));
        ft.add_output(
            PartialOutput::new(
                wallet.get_address().script_pubkey(),
                50_000,
                wallet.get_network().policy_asset(),
            )
            .with_blinding_key(wallet.get_descriptor().get_blinding_public_key()),
        );

        for result in [
            wallet.estimate_strict(&ft, 1.0).map(|_| ()),
            wallet.sign_witnesses(&ft).map(|_| ()),
        ] {
            assert!(matches!(
                result,
                Err(WalletError::PartialInput(PartialInputError::AmountMismatch(_)))
            ));
        }
    }

    #[test]
    fn explicit_change_target_cannot_balance_a_confidential_input() {
        let wallet = create_wallet();
        let mut ft = FinalTransaction::new();

        ft.add_input(confidential_input(&wallet, 100_000), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(
            wallet.get_address().script_pubkey(),
            50_000,
            wallet.get_network().policy_asset(),
        ));
        ft.add_change(ChangeOutput::new(wallet.get_address().script_pubkey()));

        assert!(matches!(
            wallet.estimate_strict(&ft, 1.0),
            Err(WalletError::ConfidentialInputWithoutBlindedOutput)
        ));
    }

    #[test]
    fn explicit_change_target_is_allowed_with_a_blinded_output() {
        let wallet = create_wallet();
        let mut ft = FinalTransaction::new();

        ft.add_input(confidential_input(&wallet, 100_000), Some(NativeSignature::Ecdsa));
        ft.add_output(
            PartialOutput::new(
                wallet.get_address().script_pubkey(),
                50_000,
                wallet.get_network().policy_asset(),
            )
            .with_blinding_key(wallet.get_descriptor().get_blinding_public_key()),
        );
        ft.add_change(ChangeOutput::new(wallet.get_address().script_pubkey()));

        assert!(!matches!(
            wallet.estimate_strict(&ft, 1.0),
            Err(WalletError::ConfidentialInputWithoutBlindedOutput)
        ));
    }

    #[test]
    fn default_change_target_balances_a_confidential_input() {
        let wallet = create_wallet();
        let mut ft = FinalTransaction::new();

        ft.add_input(confidential_input(&wallet, 100_000), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(
            wallet.get_address().script_pubkey(),
            50_000,
            wallet.get_network().policy_asset(),
        ));

        assert!(!matches!(
            wallet.estimate_strict(&ft, 1.0),
            Err(WalletError::ConfidentialInputWithoutBlindedOutput)
        ));
    }

    #[test]
    fn strict_fee_refuses_a_single_blinded_output_of_explicit_inputs() {
        let wallet = create_wallet();
        let blinded = PartialOutput::new(
            wallet.get_address().script_pubkey(),
            50_000,
            wallet.get_network().policy_asset(),
        )
        .with_blinding_key(wallet.get_descriptor().get_blinding_public_key());
        let mut ft = FinalTransaction::new();

        ft.add_input(
            PartialInput::new(explicit_coin(&wallet, 0, 100_000)),
            Some(NativeSignature::Ecdsa),
        );
        ft.add_output(blinded.clone());

        assert!(matches!(
            Wallet::estimate_strict_fee(&ft, wallet.get_network(), 1.0),
            Err(WalletError::SingleBlindedOutput)
        ));

        ft.add_output(blinded);

        assert!(Wallet::estimate_strict_fee(&ft, wallet.get_network(), 1.0).is_ok());
    }

    #[test]
    fn keys_correspond_to_address() {
        let wallet = create_wallet();

        let descriptor = wallet.get_descriptor();
        let public_key = wallet.get_signer().get_private_key().public_key(SECP256K1);

        let derived_addr = Address::p2wpkh(
            &public_key,
            None,
            wallet.get_provider().unwrap().get_network().address_params(),
        );

        assert_eq!(descriptor.get_ecdsa_public_key(), public_key);
        assert_eq!(derived_addr.to_string(), descriptor.get_address().to_string());
    }

    #[test]
    fn prints_addresses() {
        let wallet = create_wallet();

        println!("{}", wallet.get_address());
        println!("{}", wallet.get_descriptor().get_confidential_address());
    }

    #[test]
    fn input_without_known_amount_is_an_error() {
        use simplicityhl::elements::TxOut;

        let wallet = create_wallet();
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
            wallet.sign_witnesses(&ft),
            Err(WalletError::PartialInput(PartialInputError::UnknownAmount(unknown))) if unknown == outpoint
        ));
    }

    #[test]
    fn sign_witnesses_leaves_failing_programs_for_the_caller_to_execute() {
        use simplicityhl::Arguments;

        use simplicityhl::simplicity::bit_machine::ExecutionError;

        use crate::elements::Program;
        use crate::program::ProgramError;
        use crate::transaction::ProgramInput;

        let wallet = create_wallet();
        let program = Program::new("fn main() { assert!(false); }", Arguments::default());

        let mut ft = FinalTransaction::new();
        // A native input first, so the program sits at index 1
        ft.add_input(
            PartialInput::new(UTXO::explicit(
                OutPoint::new(Txid::from_byte_array([0x01; 32]), 0),
                Script::new(),
                1000,
                wallet.get_network().policy_asset(),
            )),
            Some(NativeSignature::Ecdsa),
        );
        ft.add_program_input(
            PartialInput::new(UTXO::explicit(
                OutPoint::new(Txid::from_byte_array([0x02; 32]), 0),
                program.get_script_pubkey(wallet.get_network()),
                1000,
                wallet.get_network().policy_asset(),
            )),
            ProgramInput::new(Box::new(program.clone()), WitnessValues::default()),
            None,
        );

        let (pst, signed_witnesses) = wallet.sign_witnesses(&ft).unwrap();

        assert_eq!(signed_witnesses.len(), 1);
        assert!(signed_witnesses.contains_key(&1));
        assert!(pst.inputs()[0].final_script_witness.is_some());
        assert!(pst.inputs()[1].final_script_witness.is_none());

        // The caller executes against the signed transaction and observes the program's own failure
        assert!(matches!(
            program.finalize(&pst, &signed_witnesses[&1], 1, wallet.get_network()),
            Err(ProgramError::Pruning(ExecutionError::JetFailed(_)))
        ));

        assert!(matches!(
            wallet.sign_tx(&ft),
            Err(WalletError::Program(ProgramError::ProgramExecution {
                input_index: 1,
                ..
            }))
        ));
    }

    #[test]
    fn unresolved_inputs_are_rejected_before_signing() {
        let wallet = create_wallet();
        let network = *wallet.get_network();
        let (amount_in, amount_out, fee_rate) = (100_000, 10_000, 100.);

        let script = wallet.get_address().script_pubkey();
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

        // The wallet can finalize valid caller-selected inputs successfully.
        let (funded, _) = wallet.finalize_strict(&ft, fee_rate).unwrap();
        assert_eq!(funded.input.len(), 1);
        funded.verify_tx_amt_proofs(SECP256K1, &[funding.txout]).unwrap();

        // Adding a malformed input.
        let mixed = UTXO {
            outpoint: OutPoint::new(Txid::from_byte_array(Default::default()), 0),
            txout: TxOut {
                asset: Asset::new_confidential(
                    SECP256K1,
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

        // Wallet entry points preserve the error identifying the unresolved outpoint.
        for result in [
            wallet.estimate_strict(&ft, 100.0).map(|_| ()),
            wallet.finalize_strict(&ft, 100.0).map(|_| ()),
            wallet.sign_witnesses(&ft).map(|_| ()),
            wallet.sign_tx(&ft).map(|_| ()),
        ] {
            assert!(matches!(
                result,
                Err(WalletError::PartialInput(PartialInputError::UnknownAmount(_)))
            ));
        }
    }

    #[test]
    fn coin_selection_skips_a_coin_listed_twice() {
        let wallet = wallet_with(|owner| vec![explicit_coin(owner, 0, 100_000), explicit_coin(owner, 0, 100_000)]);

        let mut ft = FinalTransaction::new();
        ft.add_output(PartialOutput::new(
            wallet.get_address().script_pubkey(),
            150_000,
            wallet.get_network().policy_asset(),
        ));

        assert!(matches!(wallet.finalize(&ft), Err(WalletError::NotEnoughFunds(_))));
    }

    #[test]
    fn explicit_change_skips_confidential_coins() {
        let wallet = wallet_with(|owner| vec![explicit_coin(owner, 0, 50_000), confidential_coin(owner, 1, 100_000)]);
        let script = wallet.get_address().script_pubkey();

        let mut ft = FinalTransaction::new();
        ft.add_output(PartialOutput::new(
            script.clone(),
            10_000,
            wallet.get_network().policy_asset(),
        ));
        ft.add_change(ChangeOutput::new(script));

        let (tx, _) = wallet.finalize(&ft).unwrap();

        assert_eq!(tx.input.len(), 1);
        assert_eq!(tx.input[0].previous_output.vout, 0);
    }

    #[test]
    fn invalid_fee_rates_and_duplicate_inputs_are_rejected() {
        let wallet = create_wallet();
        let coin = explicit_coin(&wallet, 0, 100_000);

        let mut ft = FinalTransaction::new();
        ft.add_input(PartialInput::new(coin.clone()), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(
            wallet.get_address().script_pubkey(),
            10_000,
            wallet.get_network().policy_asset(),
        ));

        for fee_rate in [f32::NAN, -1.0, f32::INFINITY] {
            assert!(matches!(
                wallet.finalize_strict(&ft, fee_rate),
                Err(WalletError::InvalidFeeRate(_))
            ));
            assert!(matches!(
                wallet.estimate_strict(&ft, fee_rate),
                Err(WalletError::InvalidFeeRate(_))
            ));
        }

        ft.add_input(PartialInput::new(coin), Some(NativeSignature::Ecdsa));

        assert!(matches!(
            wallet.finalize_strict(&ft, 100.0),
            Err(WalletError::FinalTransaction(
                FinalTransactionError::DuplicateInput { .. }
            ))
        ));
    }

    #[test]
    fn small_leftover_goes_to_the_fee_unless_a_blinded_output_needs_change() {
        let wallet = create_wallet();
        let policy = wallet.get_network().policy_asset();
        let script = wallet.get_address().script_pubkey();
        let coin = explicit_coin(&wallet, 0, 100_000);

        let mut ft = FinalTransaction::new();
        ft.add_input(PartialInput::new(coin.clone()), Some(NativeSignature::Ecdsa));
        ft.add_output(PartialOutput::new(script.clone(), 99_970, policy));

        let (tx, fee) = wallet.finalize_strict(&ft, 100.0).unwrap();

        assert_eq!(tx.output.len(), 2, "the change is dropped");
        assert_eq!((fee, tx.fee_in(policy)), (30, 30));

        // Without change, the inputs minus the fee would reveal the only blinded output
        let mut ft = FinalTransaction::new();
        ft.add_input(PartialInput::new(coin), Some(NativeSignature::Ecdsa));
        ft.add_output(
            PartialOutput::new(script, 99_970, policy)
                .with_blinding_key(wallet.get_descriptor().get_blinding_public_key()),
        );

        assert!(matches!(
            wallet.finalize_strict(&ft, 100.0),
            Err(WalletError::NotEnoughFeeAmount(..))
        ));
    }

    #[test]
    fn derivation_path_must_own_the_input() {
        let wallet = create_wallet();
        let path = |path: &str| DerivationPath::from_str(path).unwrap();

        for valid in ["0/0", "0/7", "1/3", "2/7"] {
            assert!(Descriptor::check_derivation_path(&path(valid)).is_ok(), "{valid}");
        }
        for invalid in ["", "m", "7", "0/7h", "84h/1h/0h/0/7"] {
            assert!(Descriptor::check_derivation_path(&path(invalid)).is_err(), "{invalid}");
        }

        let sign_with = |relative: &str| {
            let mut ft = FinalTransaction::new();
            ft.add_input(
                PartialInput::new(explicit_coin(&wallet, 0, 100_000)).with_derivation_path(path(relative)),
                Some(NativeSignature::Ecdsa),
            );
            ft.add_output(PartialOutput::new(
                Script::new(),
                100_000,
                wallet.get_network().policy_asset(),
            ));

            wallet.sign_tx(&ft)
        };

        let relative = path("0/7");
        assert_eq!(
            wallet.get_descriptor().get_public_key_at(Some(&relative)).unwrap(),
            wallet
                .get_signer()
                .get_private_key_at(Some(&relative))
                .unwrap()
                .public_key(SECP256K1)
        );

        assert!(sign_with("0/0").is_ok());
        assert!(matches!(
            sign_with("0/7"),
            Err(WalletError::Signer(SignerError::KeyMismatch(0)))
        ));
    }
}
