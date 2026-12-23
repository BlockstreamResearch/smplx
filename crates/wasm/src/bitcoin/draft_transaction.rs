use std::str::FromStr;

use simplicityhl::simplicity::bitcoin::consensus::encode;
use simplicityhl::simplicity::bitcoin::{Amount, OutPoint, TxOut, Txid};

use smplx_sdk::bitcoin::{ChangeOutput, PartialInput, PartialOutput, Utxo};
use smplx_sdk::target::Bitcoin;

use wasm_bindgen::prelude::*;

use crate::draft_transaction::GenericDraftTransaction;

/// A transaction on Bitcoin under construction.
///
/// Inputs are expected as an outpoint plus the raw `TxOut` they spend.
/// Coin selection is the caller's responsibility.
#[wasm_bindgen(js_namespace = bitcoin)]
pub struct DraftTransaction {
    pub(crate) inner: GenericDraftTransaction<Bitcoin>,
}

#[wasm_bindgen(js_namespace = bitcoin)]
impl DraftTransaction {
    /// Starts an empty transaction.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: GenericDraftTransaction::new(),
        }
    }

    /// Sets the block height this transaction may not be mined before.
    /// Unless a sequence is set, the inputs get one that enforces the locktime.
    ///
    /// # Errors
    /// Returns an error if `height` is `500_000_000` or greater, which Bitcoin reads as a time.
    #[wasm_bindgen(js_name = setLocktimeHeight)]
    pub fn set_locktime_height(&mut self, height: u32) -> Result<(), JsError> {
        self.inner.set_locktime_height(height)
    }

    /// Sets the block time this transaction may not be mined before.
    /// Unless a sequence is set, the inputs get one that enforces the locktime.
    ///
    /// # Errors
    /// Returns an error if `time` is below `500_000_000`, which Bitcoin reads as a height.
    #[wasm_bindgen(js_name = setLocktimeTime)]
    pub fn set_locktime_time(&mut self, time: u32) -> Result<(), JsError> {
        self.inner.set_locktime_time(time)
    }

    /// Sets the sequence of the inputs that don't declare their own.
    #[wasm_bindgen(js_name = setSequence)]
    pub fn set_sequence(&mut self, sequence: u32) {
        self.inner.set_sequence(sequence);
    }

    /// Sets the sequence of input `input_index` alone, such as the relative timelock a program
    /// checks, overriding `setSequence`.
    ///
    /// # Errors
    /// Returns an error if there is no input at `input_index`.
    #[wasm_bindgen(js_name = setInputSequence)]
    pub fn set_input_sequence(&mut self, input_index: usize, sequence: u32) -> Result<(), JsError> {
        self.inner.set_input_sequence(input_index, sequence)
    }

    /// Gives each witness in `names` of program input `input_index` the zero value of its type.
    ///
    /// For witnesses on branches the spend doesn't take: satisfying the program needs a value for
    /// every witness it declares, and pruning drops the unused ones.
    ///
    /// # Errors
    /// Returns an error if input `input_index` isn't a program input, or if its program doesn't
    /// compile or declares no witness with one of the names.
    #[wasm_bindgen(js_name = setUnusedWitnesses)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn set_unused_witnesses(&mut self, input_index: usize, names: Vec<String>) -> Result<(), JsError> {
        self.inner.set_unused_witnesses(input_index, &names)
    }

    /// Makes the witness of program input `input_index` one the caller sets after
    /// `Wallet.prepareStrict` or `Wallet.prepareStrictFee`, such as a hash-based signature over the
    /// input's `sighashAll`.
    ///
    /// `max_stack_bytes` bounds the input's final witness stack, serialized with its item count and
    /// length prefixes. The stack holds the Simplicity witness, the program, the CMR, the
    /// control block and any padding. Fee estimates don't run the program. They count its witness
    /// stack as `max_stack_bytes`.
    ///
    /// The wallet methods fail if `max_stack_bytes` is above 400,000, the weight of the largest
    /// standard transaction.
    ///
    /// # Errors
    /// Returns an error if input `input_index` isn't a program input.
    #[wasm_bindgen(js_name = setExternalWitness)]
    pub fn set_external_witness(&mut self, input_index: usize, max_stack_bytes: usize) -> Result<(), JsError> {
        self.inner.set_external_witness(input_index, max_stack_bytes)
    }

    /// Sets where this transaction's change should go.
    ///
    /// Left unset, change returns to the wallet's own derived address.
    ///
    /// # Errors
    /// Returns an error if the script cannot be parsed.
    #[wasm_bindgen(js_name = addChange)]
    pub fn add_change(&mut self, script_pubkey_hex: &str) -> Result<(), JsError> {
        let script = GenericDraftTransaction::<Bitcoin>::script(script_pubkey_hex, "change script")?;

        self.inner.dt.add_change(ChangeOutput::new(script));

        Ok(())
    }

    /// Drops the change target, returning to the wallet's own address.
    #[wasm_bindgen(js_name = removeChange)]
    pub fn remove_change(&mut self) {
        self.inner.remove_change();
    }

    /// Adds a native input, spending the output at `txid:vout`.
    ///
    /// `tx_out_hex` is the consensus encoding of the output being spent, which is what the
    /// wallet already has from its own snapshot or a chain read.
    ///
    /// `derivation_path` is the path of the key the input is signed with, relative to the
    /// account path. Omitting it keeps the wallet's default.
    ///
    /// # Errors
    /// Returns an error if the txid, the encoded output or the derivation path cannot be parsed.
    #[wasm_bindgen(js_name = addInput)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn add_input(
        &mut self,
        txid: &str,
        vout: u32,
        tx_out_hex: &str,
        derivation_path: Option<String>,
    ) -> Result<(), JsError> {
        self.inner
            .add_input(Self::partial_input(txid, vout, tx_out_hex)?, derivation_path.as_deref())
    }

    /// Adds an input that spends an output locked by a Simplicity program.
    ///
    /// `witness_json` carries the witness values in `SimplicityHL` `.wit` shape.
    /// Passing `None` leaves them unset.
    ///
    /// `program_signature` names the witness the wallet fills with a Schnorr signature over this
    /// transaction, such as `SIGNATURE`, or a place inside it, such as `SIGNATURE.Left.1`.
    /// Leaving it `None` means the program needs no signature.
    ///
    /// `derivation_path` is the path of the key that signature is made with, relative to the
    /// account path. Omitting it keeps the wallet's default.
    ///
    /// # Errors
    /// Returns an error if the txid, the encoded output, the arguments, the witness or the
    /// derivation path cannot be parsed.
    #[wasm_bindgen(js_name = addProgramInput)]
    #[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
    pub fn add_program_input(
        &mut self,
        txid: &str,
        vout: u32,
        tx_out_hex: &str,
        source: &str,
        arguments_json: Option<String>,
        witness_json: Option<String>,
        program_signature: Option<String>,
        extra_leaves_json: Option<String>,
        include_debug_symbols: Option<bool>,
        derivation_path: Option<String>,
    ) -> Result<(), JsError> {
        self.inner.add_program_input(
            Self::partial_input(txid, vout, tx_out_hex)?,
            source,
            arguments_json.as_deref(),
            witness_json.as_deref(),
            program_signature.as_deref(),
            extra_leaves_json.as_deref(),
            include_debug_symbols,
            derivation_path.as_deref(),
        )
    }

    /// Removes input `input_index`, with everything set on that input. The inputs after the
    /// removed one move down by one index.
    ///
    /// # Errors
    /// Returns an error if there is no input at `input_index`.
    #[wasm_bindgen(js_name = removeInput)]
    pub fn remove_input(&mut self, input_index: usize) -> Result<(), JsError> {
        self.inner.remove_input(input_index)
    }

    /// Adds an output paying `amount_sats` to `script_pubkey_hex`.
    ///
    /// # Errors
    /// Returns an error if the script cannot be parsed, or if the amount exceeds 21 million bitcoins.
    #[wasm_bindgen(js_name = addOutput)]
    pub fn add_output(&mut self, script_pubkey_hex: &str, amount_sats: u64) -> Result<(), JsError> {
        if amount_sats > Amount::MAX_MONEY.to_sat() {
            return Err(JsError::new("output amount must not exceed 21 million bitcoins"));
        }

        let script = GenericDraftTransaction::<Bitcoin>::script(script_pubkey_hex, "script")?;

        self.inner.dt.add_output(PartialOutput::new(script, amount_sats));

        Ok(())
    }

    /// Removes output `output_index`. The outputs after the removed one move down by one index.
    ///
    /// # Errors
    /// Returns an error if there is no output at `output_index`.
    #[wasm_bindgen(js_name = removeOutput)]
    pub fn remove_output(&mut self, output_index: usize) -> Result<(), JsError> {
        self.inner.remove_output(output_index)
    }

    /// How many inputs this transaction currently carries.
    #[wasm_bindgen(js_name = inputCount)]
    #[must_use]
    pub fn input_count(&self) -> usize {
        self.inner.input_count()
    }

    /// How many outputs this transaction currently carries.
    #[wasm_bindgen(js_name = outputCount)]
    #[must_use]
    pub fn output_count(&self) -> usize {
        self.inner.output_count()
    }

    fn partial_input(txid: &str, vout: u32, tx_out_hex: &str) -> Result<PartialInput, JsError> {
        let outpoint = OutPoint {
            txid: Txid::from_str(txid).map_err(|e| JsError::new(&format!("Invalid txid: {e}")))?,
            vout,
        };

        let bytes = hex::decode(tx_out_hex).map_err(|e| JsError::new(&format!("Invalid output encoding: {e}")))?;
        let txout: TxOut = encode::deserialize(&bytes).map_err(|e| JsError::new(&format!("Invalid output: {e}")))?;

        Ok(PartialInput::new(Utxo { outpoint, txout }))
    }
}

impl Default for DraftTransaction {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::simplicity::bitcoin::consensus::encode;
    use simplicityhl::simplicity::bitcoin::{Amount, Psbt, ScriptBuf, Transaction, TxOut};

    use simplicityhl::simplicity::hashes::sha256;

    use crate::bitcoin::{Program, Wallet};

    use super::DraftTransaction;

    const MNEMONIC: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    const TXID: &str = "9596d259270ef5bac0020435e6d859aea633409483ba64e232b8ba04ce288668";

    /// The cold branch reads witness `A`, the hot branch witness `B`.
    const COLD_OR_HOT: &str = r"
        fn main() {
            match witness::PATH {
                Left(cold: ()) => assert!(jet::eq_32(witness::A, 0)),
                Right(hot: ()) => assert!(jet::eq_32(witness::B, 0)),
            }
        }
    ";

    const COLD: &str =
        r#"{"PATH": {"value": "Left(())", "type": "Either<(), ()>"}, "A": {"value": "0", "type": "u32"}}"#;

    /// A draft spending 50,000 sats locked by `COLD_OR_HOT` on the cold branch, paying 49,000
    /// back to the program.
    fn cold_spend() -> DraftTransaction {
        let script_hex = Program::new(COLD_OR_HOT, None, None, None)
            .and_then(|program| program.script_pubkey("regtest"))
            .unwrap();
        let spent = TxOut {
            value: Amount::from_sat(50_000),
            script_pubkey: ScriptBuf::from_bytes(hex::decode(&script_hex).unwrap()),
        };

        let mut dt = DraftTransaction::new();

        dt.add_program_input(
            TXID,
            0,
            &hex::encode(encode::serialize(&spent)),
            COLD_OR_HOT,
            None,
            Some(COLD.to_string()),
            None,
            None,
            None,
            None,
        )
        .unwrap();
        dt.add_output(&script_hex, 49_000).unwrap();
        dt.set_unused_witnesses(0, vec!["B".to_string()]).unwrap();

        dt
    }

    #[test]
    fn network_names_parse() {
        let program = Program::new(COLD_OR_HOT, None, None, None).unwrap();

        assert!(program.tr_address("regtest").unwrap().starts_with("bcrt1p"));
        assert!(program.tr_address("signet").unwrap().starts_with("tb1p"));
    }

    #[test]
    fn program_input_finalizes_into_a_signed_transaction() {
        let dt = cold_spend();
        let wallet = Wallet::new(MNEMONIC, "regtest").unwrap();

        let signed = wallet.finalize_strict_fee(&dt, 1000.0).unwrap();
        let transaction: Transaction = encode::deserialize(&hex::decode(signed.hex()).unwrap()).unwrap();

        assert_eq!(signed.fee_sats(), 1_000);
        assert_eq!(transaction.compute_txid().to_string(), signed.txid());
        assert_eq!(transaction.input[0].witness.len(), 4);
    }

    /// The witness `DIGEST` must be `sha256(sig_all_hash())`, which only the caller can set.
    const SIGHASH_DIGEST: &str = r"
        fn main() {
            let ctx: Ctx8 = jet::sha_256_ctx_8_init();
            let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::sig_all_hash());

            assert!(jet::eq_256(witness::DIGEST, jet::sha_256_ctx_8_finalize(ctx)));
        }
    ";

    /// The witness that sets `DIGEST` to the sha256 of `sighash_all_hex`.
    fn digest_witness(sighash_all_hex: &str) -> String {
        let digest = sha256::Hash::hash(&hex::decode(sighash_all_hex).unwrap()).to_byte_array();

        format!(
            r#"{{"DIGEST": {{"value": "0x{}", "type": "u256"}}}}"#,
            hex::encode(digest)
        )
    }

    /// A draft spending 50,000 sats locked by `SIGHASH_DIGEST`, with an external witness, paying
    /// 49,000 back to the program.
    fn digest_spend() -> DraftTransaction {
        let script_hex = Program::new(SIGHASH_DIGEST, None, None, None)
            .and_then(|program| program.script_pubkey("regtest"))
            .unwrap();
        let spent = TxOut {
            value: Amount::from_sat(50_000),
            script_pubkey: ScriptBuf::from_bytes(hex::decode(&script_hex).unwrap()),
        };
        let mut dt = DraftTransaction::new();

        dt.add_program_input(
            TXID,
            0,
            &hex::encode(encode::serialize(&spent)),
            SIGHASH_DIGEST,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        dt.add_output(&script_hex, 49_000).unwrap();
        dt.set_external_witness(0, 1_000).unwrap();

        dt
    }

    #[test]
    fn external_witness_is_set_after_prepare() {
        let dt = digest_spend();
        let wallet = Wallet::new(MNEMONIC, "regtest").unwrap();
        let mut prepared = wallet.prepare_strict_fee(&dt, 1000.0).unwrap();
        let external_inputs = prepared.external_inputs();

        assert_eq!(external_inputs.len(), 1);
        assert_eq!(external_inputs[0].index(), 0);

        let pst: Psbt = prepared.pst().parse().unwrap();

        assert!(pst.inputs[0].witness_utxo.is_some());

        prepared
            .set_witness(0, &digest_witness(&external_inputs[0].sighash_all()))
            .unwrap();

        let signed = wallet.finalize_prepared(&prepared).unwrap();

        assert_eq!(signed.fee_sats(), 1_000);
        assert_eq!(prepared.fee(), 1_000);
    }
}
