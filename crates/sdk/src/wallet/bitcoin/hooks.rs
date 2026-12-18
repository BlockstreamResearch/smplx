#[cfg(feature = "provider")]
use crate::bitcoin::Utxo;
use crate::bitcoin::{DraftTransaction, PartialOutput};
use crate::target::Bitcoin;
use crate::wallet::core::{PLACEHOLDER_FEE, Wallet};
use crate::wallet::error::WalletError;
use crate::wallet::hooks::WalletHooks;

/// Weight of a native input with its signature: 41 bytes outside the witness, and a witness of a
/// 71-byte signature and a 33-byte public key.
const NATIVE_INPUT_WEIGHT: usize = 271;

/// The smallest transaction, without witnesses, that Bitcoin Core relays.
const MIN_NON_WITNESS_BYTES: usize = 65;

impl WalletHooks for Bitcoin {
    #[cfg(feature = "provider")]
    fn fetch_utxos(wallet: &Wallet<Bitcoin>) -> Result<Vec<Utxo>, WalletError> {
        Ok(wallet.get_provider()?.fetch_address_utxos(&wallet.get_address())?)
    }

    /// Every UTXO can pay the fee: Bitcoin has no other assets and no confidential outputs.
    #[cfg(feature = "provider")]
    fn funding_utxos(wallet: &Wallet<Bitcoin>, _dt: &DraftTransaction) -> Result<Vec<Utxo>, WalletError> {
        Self::fetch_utxos(wallet)
    }

    fn native_input_weight() -> usize {
        NATIVE_INPUT_WEIGHT
    }

    fn change_output(wallet: &Wallet<Bitcoin>, dt: &DraftTransaction) -> Result<PartialOutput, WalletError> {
        let script_pubkey = match dt.change() {
            Some(change) => change.script_pubkey.clone(),
            None => wallet.get_address().script_pubkey(),
        };

        Ok(PartialOutput::new(script_pubkey, PLACEHOLDER_FEE))
    }

    /// The dust limit of the change script, which is higher for legacy scripts than for native ones.
    fn change_minimum(change: &PartialOutput) -> u64 {
        change.script_pubkey.minimal_non_dust().to_sat()
    }

    /// Keeps change that would be the only output.
    fn change_needed(_dt: &DraftTransaction, change_index: usize) -> bool {
        change_index == 0
    }

    fn check_strict_fee(_dt: &DraftTransaction) -> Result<(), WalletError> {
        Ok(())
    }

    fn check_completed(dt: &DraftTransaction) -> Result<(), WalletError> {
        let unsigned_tx = dt.extract_psbt().unsigned_tx;

        if unsigned_tx.output.is_empty() {
            return Err(WalletError::NoOutputs);
        }

        // Signing adds only witnesses, so the unsigned size is the final one
        let size = unsigned_tx.base_size();

        if size < MIN_NON_WITNESS_BYTES {
            return Err(WalletError::TransactionTooSmall(size));
        }

        Ok(())
    }
}

#[cfg(all(test, feature = "provider"))]
mod tests {
    use std::collections::HashMap;

    use simplicityhl::simplicity::bitcoin::hashes::Hash;
    use simplicityhl::simplicity::bitcoin::{Address, Block, OutPoint, PubkeyHash, ScriptBuf, Transaction, Txid};

    use crate::bitcoin::{BitcoinNetwork, PartialInput, TxReceipt};
    use crate::provider::{ProviderError, ProviderTrait};
    use crate::transaction::NativeSignature;

    use crate::utils::TEST_MNEMONIC;

    use super::*;

    /// 2 sat/vB.
    const FEE_RATE: f64 = 2.0;

    struct StubProvider {
        utxos: Vec<Utxo>,
        fee_estimates: HashMap<String, f64>,
    }

    impl ProviderTrait<Bitcoin> for StubProvider {
        fn get_network(&self) -> &BitcoinNetwork {
            &BitcoinNetwork::Regtest
        }

        fn fetch_address_utxos(&self, _: &Address) -> Result<Vec<Utxo>, ProviderError> {
            Ok(self.utxos.clone())
        }

        fn fetch_fee_estimates(&self) -> Result<HashMap<String, f64>, ProviderError> {
            Ok(self.fee_estimates.clone())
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

        fn fetch_block(&self, _: &str) -> Result<Block, ProviderError> {
            unimplemented!()
        }

        fn fetch_transaction(&self, _: &Txid) -> Result<Transaction, ProviderError> {
            unimplemented!()
        }

        fn fetch_scripthash_utxos(&self, _: &ScriptBuf) -> Result<Vec<Utxo>, ProviderError> {
            unimplemented!()
        }
    }

    /// A regtest wallet whose provider lists the UTXOs `utxos` builds for the wallet, and
    /// estimates `fee_rate` sat/vB for the next block, if given.
    fn wallet_with(fee_rate: Option<f64>, utxos: impl FnOnce(&Wallet<Bitcoin>) -> Vec<Utxo>) -> Wallet<Bitcoin> {
        let utxos = utxos(&Wallet::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest));
        let fee_estimates = fee_rate.into_iter().map(|rate| ("1".to_string(), rate)).collect();

        Wallet::new(TEST_MNEMONIC, Box::new(StubProvider { utxos, fee_estimates }))
    }

    fn coin(wallet: &Wallet<Bitcoin>, vout: u32, amount: u64) -> Utxo {
        Utxo::new(
            OutPoint::new(Txid::from_byte_array([0x02; 32]), vout),
            wallet.get_address().script_pubkey(),
            amount,
        )
    }

    /// A transaction spending one wallet coin of `amount` to the outputs `outputs`.
    fn spend(wallet: &Wallet<Bitcoin>, amount: u64, outputs: &[PartialOutput]) -> DraftTransaction {
        let mut dt = DraftTransaction::new();

        dt.add_input(PartialInput::new(coin(wallet, 0, amount)), Some(NativeSignature::Ecdsa));

        for output in outputs {
            dt.add_output(output.clone());
        }

        dt
    }

    fn output_total(tx: &Transaction) -> u64 {
        tx.output.iter().map(|output| output.value.to_sat()).sum()
    }

    #[test]
    fn finalize_adds_the_largest_utxo_and_change() {
        let wallet = wallet_with(Some(FEE_RATE), |wallet| {
            vec![
                coin(wallet, 0, 30_000),
                coin(wallet, 1, 200_000),
                coin(wallet, 2, 80_000),
            ]
        });

        let mut dt = DraftTransaction::new();
        dt.add_output(PartialOutput::new(ScriptBuf::new_op_return([]), 100_000));

        let (tx, fee) = wallet.finalize(&dt).unwrap();

        assert_eq!(tx.input.len(), 1);
        assert_eq!(tx.input[0].previous_output.vout, 1);
        assert_eq!(tx.output.len(), 2);
        assert_eq!(tx.output[1].script_pubkey, wallet.get_address().script_pubkey());
        assert_eq!(output_total(&tx) + fee, 200_000);

        #[allow(clippy::cast_precision_loss)]
        let paid_rate = fee as f64 / tx.vsize() as f64;
        assert!(paid_rate >= FEE_RATE, "{paid_rate} sat/vB");
    }

    #[test]
    fn finalize_spends_one_utxo_when_its_surplus_pays_the_fee() {
        let wallet = wallet_with(Some(1.0), |wallet| {
            vec![coin(wallet, 0, 10_120), coin(wallet, 1, 1_000)]
        });

        let mut dt = DraftTransaction::new();
        dt.add_output(PartialOutput::new(wallet.get_address().script_pubkey(), 10_000));

        let (tx, fee) = wallet.finalize(&dt).unwrap();

        assert_eq!(tx.input.len(), 1);
        assert_eq!(fee, 120);
    }

    #[test]
    fn surplus_under_110_pays_a_low_fee_rate() {
        let wallet = wallet_with(Some(0.5), |wallet| vec![coin(wallet, 0, 10_080)]);
        let output = PartialOutput::new(wallet.get_address().script_pubkey(), 10_000);

        let mut dt = DraftTransaction::new();
        dt.add_output(output.clone());

        let (_, strict_fee) = wallet
            .finalize_strict(&spend(&wallet, 10_080, &[output]), 500.0)
            .unwrap();

        assert_eq!(wallet.finalize(&dt).unwrap().1, 80);
        assert_eq!(strict_fee, 80);
    }

    #[test]
    fn finalize_adds_a_utxo_when_the_transaction_is_too_small() {
        let wallet = wallet_with(Some(1.0), |wallet| {
            vec![coin(wallet, 0, 100_000), coin(wallet, 1, 50_000)]
        });

        let mut dt = DraftTransaction::new();
        dt.add_output(PartialOutput::new(ScriptBuf::new_op_return([]), 99_700));

        let (tx, _) = wallet.finalize(&dt).unwrap();

        assert_eq!(tx.input.len(), 2);
        assert_eq!(tx.output.len(), 2);
    }

    #[test]
    fn finalize_without_estimates_pays_the_minimum_relay_rate() {
        let wallet = wallet_with(None, |wallet| vec![coin(wallet, 0, 200_000)]);

        let mut dt = DraftTransaction::new();
        dt.add_output(PartialOutput::new(ScriptBuf::new_op_return([]), 100_000));

        let (tx, fee) = wallet.finalize(&dt).unwrap();

        assert!(fee >= tx.vsize() as u64, "{fee} sats for {} vB", tx.vsize());
    }

    #[test]
    fn change_minimum_is_the_dust_limit_of_the_change_script() {
        let wallet = Wallet::<Bitcoin>::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);
        let p2pkh = ScriptBuf::new_p2pkh(&PubkeyHash::from_byte_array([0; 20]));

        assert_eq!(Bitcoin::change_minimum(&PartialOutput::new(p2pkh, 0)), 546);
        assert_eq!(
            Bitcoin::change_minimum(&PartialOutput::new(wallet.get_address().script_pubkey(), 0)),
            294
        );
    }

    #[test]
    fn small_change_goes_to_the_fee() {
        let wallet = Wallet::<Bitcoin>::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);
        let dt = spend(
            &wallet,
            100_000,
            &[PartialOutput::new(ScriptBuf::new_op_return([0; 3]), 99_700)],
        );

        let (tx, fee) = wallet.finalize_strict(&dt, 1000.0).unwrap();

        assert_eq!(tx.output.len(), 1);
        assert_eq!(fee, 300);
    }

    #[test]
    fn change_that_would_be_the_only_output_is_kept() {
        let wallet = Wallet::<Bitcoin>::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);

        let (tx, _) = wallet.finalize_strict(&spend(&wallet, 100_000, &[]), 1000.0).unwrap();

        assert_eq!(tx.output.len(), 1);
        assert_eq!(tx.output[0].script_pubkey, wallet.get_address().script_pubkey());

        assert!(matches!(
            wallet.finalize_strict(&spend(&wallet, 400, &[]), 1000.0),
            Err(WalletError::NotEnoughFeeAmount(400, _))
        ));
    }

    #[test]
    fn transaction_without_outputs_is_rejected() {
        let wallet = Wallet::<Bitcoin>::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);

        assert!(matches!(
            wallet.finalize_strict_fee(&spend(&wallet, 100_000, &[]), 1000.0),
            Err(WalletError::NoOutputs)
        ));
    }

    #[test]
    fn transaction_under_65_bytes_is_rejected() {
        let wallet = Wallet::<Bitcoin>::from_mnemonic(TEST_MNEMONIC, BitcoinNetwork::Regtest);
        let dt = spend(
            &wallet,
            100_000,
            &[PartialOutput::new(ScriptBuf::new_op_return([]), 99_700)],
        );

        assert!(matches!(
            wallet.finalize_strict(&dt, 1000.0),
            Err(WalletError::TransactionTooSmall(62))
        ));
    }
}
