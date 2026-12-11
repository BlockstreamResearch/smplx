use std::collections::HashMap;
#[cfg(feature = "provider")]
use std::collections::HashSet;
use std::str::FromStr;

use bip39::Mnemonic;

use simplicityhl::elements::secp256k1_zkp::{All, Keypair, Message, Secp256k1, ecdsa, schnorr};
use simplicityhl::simplicity::bitcoin::XOnlyPublicKey;
use simplicityhl::{WitnessNameToValueMap, WitnessValues};

use elements_miniscript::bitcoin::bip32::{ChildNumber, DerivationPath, Xpriv};
use elements_miniscript::bitcoin::{PrivateKey, PublicKey};

use crate::program::logger::ProgramLogger;
use crate::program::{ProgramError, ProgramTrait};
#[cfg(feature = "provider")]
use crate::provider::ProviderTrait;
use crate::target::Target;
#[cfg(feature = "provider")]
use crate::transaction::hooks::UtxoHooks;
use crate::transaction::hooks::{PartialInputHooks, PartialOutputHooks};
use crate::transaction::{FinalTransaction, ProgramInput, ProgramSignature, RequiredSignature, SigMessage};
#[cfg(feature = "provider")]
use crate::transaction::{NativeSignature, TxReceipt};

use super::error::SignerError;

/// The amount the signer gives the change and fee outputs while it measures a transaction's
/// weight.
pub const PLACEHOLDER_FEE: u64 = 1;

/// A BIP-340 signature.
const SCHNORR_SIGNATURE_BYTES: usize = 64;

/// The largest low-R ECDSA signature in DER with its sighash byte.
const MAX_ECDSA_SIGNATURE_BYTES: usize = 71;

/// A compressed public key.
const COMPRESSED_KEY_BYTES: usize = 33;

/// The sighash byte of `SIGHASH_ALL`.
const SIGHASH_ALL: u8 = 0x01;

/// The two signatures a [`Signer`] makes: Schnorr for a program input, ECDSA for a native one.
///
/// [`Signer::sign_witnesses`] and [`Signer::sign_tx`] make the same signatures for every input
/// that needs one. Call these methods directly to sign a PSET built some other way.
pub trait SignerTrait<T: Target> {
    /// Signs, with Schnorr, the message `message` derives from the Simplicity `sighash_all` of
    /// input `input_index`, using the key at `derivation_path`. Pass `&SigMessage::Sighash` to
    /// sign `sighash_all` itself.
    ///
    /// This is Simplicity's `sighash_all`, the value a contract reads with `jet::sig_all_hash()`,
    /// not a BIP-341 sighash.
    ///
    /// # Errors
    /// Returns `SignerError::Program` if the input doesn't spend `program`'s address or the
    /// transaction can't be extracted, and `SignerError::InvalidDerivationPath` for a malformed
    /// `derivation_path`.
    fn sign_program(
        &self,
        pst: &T::Pst,
        program: &dyn ProgramTrait<T>,
        input_index: usize,
        network: &T::Network,
        derivation_path: Option<&DerivationPath>,
        message: &SigMessage,
    ) -> Result<schnorr::Signature, SignerError>;

    /// Signs input `input_index` as a P2WPKH input with a low-R ECDSA signature over its
    /// `SIGHASH_ALL` message, using the key at `derivation_path`. Returns the public key and
    /// the signature for the input's witness.
    ///
    /// # Errors
    /// Returns `SignerError::KeyMismatch` if the spent output is P2WPKH but locked to another key,
    /// `SignerError::InvalidDerivationPath` for a malformed `derivation_path`, and
    /// `SignerError::SighashConstruction` or `SignerError::TxExtraction` if the PSET is incomplete.
    fn sign_input(
        &self,
        pst: &T::Pst,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<(PublicKey, ecdsa::Signature), SignerError>;
}

/// A wallet that completes, signs and broadcasts [`FinalTransaction`]s.
///
/// The keys derive from a BIP-39 mnemonic with an empty passphrase. The account path is
/// `m/84h/1776h/0h` on Liquid mainnet and `m/84h/1h/0h` on other networks. The wallet has one
/// address, the P2WPKH address at `0/0` under the account, with a SLIP-77 blinding key.
/// [`PartialInput::with_derivation_path`](crate::elements::PartialInput::with_derivation_path)
/// can sign an input with another key, but the signer only finds and spends its own funds at
/// that one address.
///
/// Without the `provider` feature the signer has no blockchain access: it can assemble,
/// blind, sign and finalize a transaction it is handed, but it cannot discover UTXOs,
/// look up a fee rate, or broadcast.
///
/// # Completing a transaction
///
/// The methods differ in what they add to the transaction:
///
/// | Method | Adds wallet inputs | Fetches a fee rate | Adds change and fee outputs | Broadcasts |
/// | --- | --- | --- | --- | --- |
/// | `send` | yes | yes | yes | yes |
/// | `broadcast` | yes | yes | yes | yes |
/// | `finalize` | yes | yes | yes | no |
/// | [`finalize_strict`](Signer::finalize_strict) | no | no | yes | no |
/// | [`finalize_strict_fee`](Signer::finalize_strict_fee) | no | no | only the fee output | no |
/// | [`sign_tx`](Signer::sign_tx) | no | no | no | no |
/// | [`sign_witnesses`](Signer::sign_witnesses) | no | no | no | no |
///
/// Each `finalize*` method has an `estimate*` counterpart that completes the transaction the same
/// way and returns its fee without signing: `estimate`, [`estimate_strict`](Signer::estimate_strict)
/// and [`estimate_strict_fee`](Signer::estimate_strict_fee), which needs no key.
///
/// Fee rates are in sats/kvb. Every method except `sign_witnesses` runs each program input
/// locally, so a contract that rejects the spend fails with
/// `ProgramError::ProgramExecution` before anything is broadcast.
///
/// # Fees and change
///
/// `finalize`, `finalize_strict` and their estimates append a change output and then a fee
/// output, which has an empty script. The change goes to the transaction's
/// [`change`](crate::transaction::FinalTransaction::change) target, or to the signer's own address, blinded, if it
/// has none. The signer measures the weight with placeholder signatures, sets the fee for that
/// weight, pays the rest of the policy-asset surplus as change, and signs. Measuring runs every
/// program input with its signature checks passing, so a placeholder prunes a program as the real
/// signature does. `finalize_strict_fee` appends only a fee output, which pays the whole surplus.
///
/// Change below [`Target::MIN_FEE`] (blinded) or [`Target::DUST_THRESHOLD`] (explicit) is dropped, and the whole
/// surplus becomes the fee. Blinded change is kept when it is the only blinded output of a
/// transaction that spends a confidential input, or when the transaction doesn't spend any
/// confidential input and exactly one other output is blinded.
/// `finalize_strict_fee` has no change to keep, so it refuses that second transaction instead.
///
/// Change is paid only in the policy asset. Every other asset must already balance.
pub struct Signer<T: Target> {
    #[cfg(feature = "provider")]
    pub(super) provider: Option<Box<dyn ProviderTrait<T>>>,
    pub(super) network: T::Network,
    pub(super) secp: Secp256k1<All>,
    /// The account key at `m/84h/{coin}h/0h`, derived once from the seed.
    pub(super) account_xprv: Xpriv,
    /// The signing key at the default path `0/0` under the account.
    pub(super) default_key: PrivateKey,
    pub(super) address: T::Address,
    pub(super) blinding: T::Blinding,
}

enum Completion<T: Target> {
    Success(FinalTransaction<T>, u64),
    Failure(u64),
}

impl<T: Target> SignerTrait<T> for Signer<T> {
    fn sign_program(
        &self,
        pst: &T::Pst,
        program: &dyn ProgramTrait<T>,
        input_index: usize,
        network: &T::Network,
        derivation_path: Option<&DerivationPath>,
        message: &SigMessage,
    ) -> Result<schnorr::Signature, SignerError> {
        let env = program.get_env(pst, input_index, network)?;
        let msg = Message::from_digest(message.digest(T::sighash_all(&env)));

        let private_key = self.get_private_key_at(derivation_path)?;
        let keypair = Keypair::from_secret_key(&self.secp, &private_key.inner);

        Ok(self.secp.sign_schnorr(&msg, &keypair))
    }

    fn sign_input(
        &self,
        pst: &T::Pst,
        input_index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<(PublicKey, ecdsa::Signature), SignerError> {
        Ok(T::sign_native_inputs(self, pst, &[(input_index, derivation_path)])?.remove(0))
    }
}

impl<T: Target> Signer<T> {
    /// Creates a signer from a mnemonic, with `provider` for network access. The network is the
    /// provider's.
    ///
    /// # Panics
    /// Panics if the mnemonic fails to parse, or if deriving the master private key fails.
    #[cfg(feature = "provider")]
    #[must_use]
    pub fn new(mnemonic: &str, provider: Box<dyn ProviderTrait<T>>) -> Self {
        let network = *provider.get_network();
        let mut signer = Self::from_mnemonic(mnemonic, network);

        signer.provider = Some(provider);

        signer
    }

    /// Creates a `Signer` from a mnemonic and an explicit network, with no blockchain access.
    ///
    /// This is the constructor a host with its own networking and its own key custody should use.
    ///
    /// # Panics
    /// Panics if the mnemonic fails to parse, or if deriving the master private key fails.
    #[must_use]
    pub fn from_mnemonic(mnemonic: &str, network: T::Network) -> Self {
        let secp = Secp256k1::new();
        let mnemonic: Mnemonic = mnemonic
            .parse()
            .unwrap_or_else(|error: bip39::Error| panic!("{}", SignerError::Mnemonic(error.to_string())));

        let seed = mnemonic.to_seed("");
        let master_xprv = Xpriv::new_master(network, &seed).expect("a BIP-39 seed derives a master key");

        let account_path = T::account_path(&network);
        let account_xprv = master_xprv
            .derive_priv(&secp, &account_path)
            .expect("the account path derives from the master key");
        let default_key = Self::derive_key(&secp, &account_xprv, &Self::default_path());

        let address = T::address(&default_key.public_key(&secp), &network);
        let blinding = T::blinding(&seed, &address, &network);

        Self {
            #[cfg(feature = "provider")]
            provider: None,
            network,
            secp,
            account_xprv,
            default_key,
            address,
            blinding,
        }
    }

    /// Sends `amount` of the network's policy asset to `to`, from the wallet's funds, and
    /// broadcasts the transaction.
    ///
    /// This is [`Signer::broadcast`] on a transaction with that one output.
    ///
    /// # Errors
    /// Returns the errors of [`Signer::broadcast`].
    // TODO: add an ability to send arbitrary assets
    #[cfg(feature = "provider")]
    pub fn send(&self, to: T::Script, amount: u64) -> Result<TxReceipt<'_, T>, SignerError> {
        let mut ft = FinalTransaction::new();

        ft.add_output(T::PartialOutput::new_payment(to, amount, &self.network));

        let (tx, _fee) = self.finalize(&ft)?;

        Ok(self.get_provider()?.broadcast_transaction(&tx)?)
    }

    /// Completes `tx` with [`Signer::finalize`] and broadcasts it through the provider.
    ///
    /// Returns only the receipt. To learn the fee, call [`Signer::finalize`] and broadcast with
    /// [`ProviderTrait::broadcast_transaction`].
    ///
    /// # Errors
    /// Returns the errors of [`Signer::finalize`], and `SignerError::Provider` if the broadcast
    /// fails. A node's rejection arrives as `SignerError::Provider(ProviderError::BroadcastRejected)`.
    #[cfg(feature = "provider")]
    pub fn broadcast(&self, tx: &FinalTransaction<T>) -> Result<TxReceipt<'_, T>, SignerError> {
        let (tx, _fee) = self.finalize(tx)?;

        Ok(self.get_provider()?.broadcast_transaction(&tx)?)
    }

    /// Completes `tx` with wallet inputs, a change output and a fee output, and signs it, without
    /// broadcasting. Returns the transaction and its fee.
    ///
    /// Fetches the fee rate for a one-block target. If the inputs already in `tx` don't cover the
    /// outputs and the fee, adds the wallet's policy-asset UTXOs as native inputs after `tx`'s own,
    /// largest first, until they do. Skips UTXOs that `tx` already spends. If `tx` has an explicit
    /// change target and no blinded output, adds only explicit UTXOs. See
    /// [Fees and change](Signer#fees-and-change).
    ///
    /// # Errors
    /// - `SignerError::NotEnoughFunds` if the wallet runs out before the fee is covered.
    /// - `SignerError::PartialInput` if an input is confidential and has no unblinding secrets, or
    ///   its secrets don't open the output it spends.
    /// - `SignerError::FinalTransaction` with `FinalTransactionError::DuplicateInput` if `tx` spends
    ///   an outpoint twice, or with the errors of [`FinalTransaction::extract_blinded_pset`] if its
    ///   outputs can't be blinded.
    /// - `SignerError::ConfidentialInputWithoutBlindedOutput` if `tx` spends a confidential input,
    ///   has an explicit change target, and doesn't have any blinded output.
    /// - `SignerError::Unbalanced` if an asset other than the policy asset doesn't balance.
    /// - `SignerError::InvalidFeeRate` if the provider's fee rate isn't a finite, non-negative number.
    /// - `SignerError::Provider` or `SignerError::ProviderUnavailable` for provider failures.
    /// - The errors of [`FinalTransaction::calculate_fee_delta`] and [`Signer::sign_tx`], including
    ///   `ProgramError::ProgramExecution` if a program rejects the spend.
    #[cfg(feature = "provider")]
    pub fn finalize(&self, tx: &FinalTransaction<T>) -> Result<(T::Transaction, u64), SignerError> {
        let _logs = ProgramLogger::flush_on_drop();
        let (tx, fee) = self.complete(tx)?;

        Ok((T::extract_tx(&self.sign_tx(&tx)?)?, fee))
    }

    /// The fee [`Signer::finalize`] would pay for `tx`. Completes `tx` the same way, without
    /// signing.
    ///
    /// # Errors
    /// Returns the errors of [`Signer::finalize`], except those of signing.
    #[cfg(feature = "provider")]
    pub fn estimate(&self, tx: &FinalTransaction<T>) -> Result<u64, SignerError> {
        let _logs = ProgramLogger::flush_on_drop();

        Ok(self.complete(tx)?.1)
    }

    /// Finalizes a transaction using only the inputs it already has, paying `fee_rate` sats/kvb.
    ///
    /// Unlike `Signer::finalize`, this doesn't add any wallet inputs or fetch a fee rate, so it
    /// doesn't need a provider. Like `Signer::finalize`, it appends a fee output and, unless the
    /// change would be too small to keep, a change output before it, then signs and runs every
    /// program input. Returns the transaction and its fee.
    ///
    /// # Errors
    /// - `SignerError::InvalidFeeRate` if `fee_rate` isn't a finite, non-negative number.
    /// - `SignerError::PartialInput` if an input is confidential and has no unblinding secrets, or
    ///   its secrets don't open the output it spends.
    /// - `SignerError::FinalTransaction` with `FinalTransactionError::DuplicateInput` if the
    ///   transaction spends an outpoint twice, or with the errors of
    ///   [`FinalTransaction::extract_blinded_pset`] if its outputs can't be blinded.
    /// - `SignerError::DustAmount` if the inputs don't exceed the outputs by at least [`Target::MIN_FEE`] of
    ///   the policy asset.
    /// - `SignerError::NotEnoughFeeAmount` if that surplus can't pay the fee, or the fee and the
    ///   smallest blinded change when the change can't be dropped.
    /// - `SignerError::ConfidentialInputWithoutBlindedOutput` if the transaction spends a
    ///   confidential input, has an explicit change target, and doesn't have any blinded output.
    /// - `SignerError::Unbalanced` if an asset other than the policy asset doesn't balance.
    /// - The errors of [`FinalTransaction::calculate_fee_delta`] and [`Signer::sign_tx`].
    pub fn finalize_strict(
        &self,
        tx: &FinalTransaction<T>,
        fee_rate: f32,
    ) -> Result<(T::Transaction, u64), SignerError> {
        let _logs = ProgramLogger::flush_on_drop();
        let completion = self.complete_strict(tx, fee_rate)?;
        let policy_amount_delta = tx.calculate_fee_delta(&self.network)?;

        if policy_amount_delta < T::MIN_FEE.cast_signed() {
            return Err(SignerError::DustAmount(policy_amount_delta));
        }

        match completion {
            Completion::Success(tx, fee) => Ok((T::extract_tx(&self.sign_tx(&tx)?)?, fee)),
            Completion::Failure(required_fee) => {
                Err(SignerError::NotEnoughFeeAmount(policy_amount_delta, required_fee))
            }
        }
    }

    /// The fee [`Signer::finalize_strict`] would pay for `tx` at `fee_rate` sats/kvb. Completes `tx`
    /// the same way, without signing.
    ///
    /// Returns the fee even if `tx`'s inputs can't cover the fee. If the change is blinded and
    /// can't be dropped, and the surplus is too small for the change, this returns the fee plus
    /// [`Target::MIN_FEE`] instead: the smallest surplus that pays both the fee and the change.
    ///
    /// # Errors
    /// Returns `SignerError::InvalidFeeRate`, `PartialInput`, `FinalTransaction`,
    /// `ConfidentialInputWithoutBlindedOutput` or `Unbalanced` as [`Signer::finalize_strict`] does,
    /// and `ProgramError::ProgramExecution` if a program rejects the spend.
    pub fn estimate_strict(&self, tx: &FinalTransaction<T>, fee_rate: f32) -> Result<u64, SignerError> {
        let _logs = ProgramLogger::flush_on_drop();

        Ok(match self.complete_strict(tx, fee_rate)? {
            Completion::Success(_, fee) | Completion::Failure(fee) => fee,
        })
    }

    /// Finalizes a transaction using only the inputs and outputs it already has, paying the whole
    /// policy-asset surplus as the fee. Returns the transaction and its fee.
    ///
    /// Appends only a fee output. The surplus, which is known before signing, must cover the fee
    /// at `fee_rate` sats/kvb that [`Signer::estimate_strict_fee`] returns.
    ///
    /// # Errors
    /// - `SignerError::NotEnoughFeeAmount` if the surplus is below the fee at `fee_rate`.
    /// - `SignerError::SingleBlindedOutput` if `tx` spends no confidential input and blinds
    ///   exactly one output, whose amount and asset anyone could then compute.
    /// - `SignerError::InvalidFeeRate`, `PartialInput`, `FinalTransaction`,
    ///   `ConfidentialInputWithoutBlindedOutput` or `Unbalanced` as [`Signer::finalize_strict`]
    ///   does, and the errors of [`Signer::sign_tx`].
    pub fn finalize_strict_fee(
        &self,
        tx: &FinalTransaction<T>,
        fee_rate: f32,
    ) -> Result<(T::Transaction, u64), SignerError> {
        let _logs = ProgramLogger::flush_on_drop();
        let (fee_tx, fee) = Self::complete_strict_fee(tx, &self.network, fee_rate)?;
        let policy_amount_delta = tx.calculate_fee_delta(&self.network)?;

        if i128::from(policy_amount_delta) < i128::from(fee) {
            return Err(SignerError::NotEnoughFeeAmount(policy_amount_delta, fee));
        }

        if !fee_tx.is_balanced()? {
            return Err(SignerError::Unbalanced);
        }

        Ok((
            T::extract_tx(&self.sign_tx(&fee_tx)?)?,
            policy_amount_delta.cast_unsigned(),
        ))
    }

    /// The fee [`Signer::finalize_strict_fee`] needs `tx` on `network` to pay at `fee_rate`
    /// sats/kvb. Completes `tx` the same way, without signing, and needs no key.
    ///
    /// Returns the fee even if `tx`'s surplus can't cover the fee. Signatures are measured as
    /// placeholders of the largest size the signer makes, so the fee is never below the one the
    /// signed transaction needs.
    ///
    /// # Errors
    /// Returns `SignerError::SingleBlindedOutput` as [`Signer::finalize_strict_fee`] does,
    /// `SignerError::InvalidFeeRate`, `PartialInput`, `FinalTransaction` or
    /// `ConfidentialInputWithoutBlindedOutput` as [`Signer::finalize_strict`] does, and
    /// `ProgramError::ProgramExecution` if a program rejects the spend.
    pub fn estimate_strict_fee(
        tx: &FinalTransaction<T>,
        network: &T::Network,
        fee_rate: f32,
    ) -> Result<u64, SignerError> {
        let _logs = ProgramLogger::flush_on_drop();

        Ok(Self::complete_strict_fee(tx, network, fee_rate)?.1)
    }

    /// Blinds and signs exactly the transaction it is given, and finalizes every program input.
    ///
    /// Doesn't add any input, change output or fee output, and doesn't check that `tx` balances.
    /// The node rejects a transaction that doesn't balance, including its fee output. Runs
    /// [`Signer::sign_witnesses`], then executes each program input with its signed witness and
    /// sets the input's final witness. Call `extract_tx()` on the result for the transaction.
    ///
    /// # Errors
    /// Returns `ProgramError::ProgramExecution` with the input's index if a program rejects the
    /// spend, and the errors of [`Signer::sign_witnesses`].
    pub fn sign_tx(&self, tx: &FinalTransaction<T>) -> Result<T::Pst, SignerError> {
        let (mut pst, signed_witnesses) = self.sign_witnesses(tx)?;

        for (index, input_i) in tx.inputs().iter().enumerate() {
            let Some(program_input) = &input_i.program_input else {
                continue;
            };

            let pruned_witness = program_input
                .program
                .finalize(&pst, &signed_witnesses[&index], index, &self.network)
                .map_err(|source| ProgramError::program_execution(index, source))?;

            T::set_final_witness(&mut pst, index, pruned_witness);
        }

        Ok(pst)
    }

    /// Blinds the transaction, signs the `NativeEcdsa` inputs and injects signatures into program witnesses,
    /// without executing or finalizing the programs. Inputs that require no signature stay unsigned.
    ///
    /// Returns the PSET, with the native inputs finalized, and each program input's witness with
    /// its signature inserted, by input index. Blinding draws a new ephemeral key for every blinded
    /// output, so when `tx` has blinded outputs, every call produces a different `sighash_all`.
    ///
    /// Running a program input with [`ProgramTrait::finalize`] on the result is a dry run: it
    /// checks the program with its real signature without finalizing anything.
    ///
    /// # Errors
    /// Returns `SignerError::PartialInput` as [`Signer::finalize_strict`] does, the errors of
    /// [`FinalTransaction::extract_blinded_pset`] as `SignerError::FinalTransaction`, and another
    /// `SignerError` if signing or injecting a signature into a program witness fails.
    pub fn sign_witnesses(
        &self,
        tx: &FinalTransaction<T>,
    ) -> Result<(T::Pst, HashMap<usize, WitnessValues>), SignerError> {
        tx.check_inputs()?;

        let mut pst = tx.extract_pst()?;
        let inputs = tx.inputs();
        let mut signed_witnesses = HashMap::new();
        let mut native_inputs = Vec::new();

        for (index, input_i) in inputs.iter().enumerate() {
            let derivation_path = input_i.partial_input.derivation_path();

            if let Some(program_input) = &input_i.program_input {
                let signed_witness = match &input_i.required_sig {
                    // Sign the program and inject the signature into the witness
                    RequiredSignature::Program(signature) => {
                        self.get_signed_program_witness(&pst, program_input, signature, index, derivation_path)?
                    }
                    // Just build the witness
                    _ => program_input.witness.shallow_clone(),
                };

                signed_witnesses.insert(index, signed_witness);
            } else if matches!(input_i.required_sig, RequiredSignature::NativeEcdsa) {
                // An input that requires no signature is left for its owner to satisfy
                native_inputs.push((index, derivation_path));
            }
        }

        // Native inputs share one sighash computation
        let signatures = T::sign_native_inputs(self, &pst, &native_inputs)?;

        for ((index, _), (public_key, signature)) in native_inputs.into_iter().zip(signatures) {
            let mut raw_sig = signature.serialize_der().to_vec();
            raw_sig.push(SIGHASH_ALL);

            T::set_final_witness(&mut pst, index, vec![raw_sig, public_key.to_bytes()]);
        }

        Ok((pst, signed_witnesses))
    }

    /// Returns the network used to derive keys and finalize transactions.
    #[must_use]
    pub const fn get_network(&self) -> &T::Network {
        &self.network
    }

    /// Returns a reference to the active configured network provider.
    ///
    /// # Errors
    /// Returns `ProviderUnavailable` when the signer was built without one.
    #[cfg(feature = "provider")]
    pub fn get_provider(&self) -> Result<&dyn ProviderTrait<T>, SignerError> {
        self.provider.as_deref().ok_or(SignerError::ProviderUnavailable)
    }

    /// The wallet's P2WPKH address, at `0/0` under the account, without a blinding key.
    #[must_use]
    pub fn get_address(&self) -> T::Address {
        self.address.clone()
    }

    /// The x-only public key at the default path, for a contract that checks the signer's
    /// Schnorr signatures.
    #[must_use]
    pub fn get_schnorr_public_key(&self) -> XOnlyPublicKey {
        let private_key = self.get_private_key();
        let keypair = Keypair::from_secret_key(&self.secp, &private_key.inner);

        keypair.x_only_public_key().0
    }

    /// The public key at the default path, for ECDSA.
    #[must_use]
    pub fn get_ecdsa_public_key(&self) -> PublicKey {
        self.get_private_key().public_key(&self.secp)
    }

    /// Exposes the wallet's signing private key at the default path.
    #[must_use]
    pub fn get_private_key(&self) -> PrivateKey {
        self.default_key
    }

    /// The private key at a path relative to the account path. `None` is the default path,
    /// `0/0`.
    ///
    /// # Errors
    /// Returns `SignerError::InvalidDerivationPath` if the path doesn't have exactly two unhardened
    /// steps, such as `0/5`.
    pub fn get_private_key_at(&self, relative: Option<&DerivationPath>) -> Result<PrivateKey, SignerError> {
        match relative {
            Some(path) => {
                Self::check_derivation_path(path)?;

                Ok(Self::derive_key(&self.secp, &self.account_xprv, path))
            }
            None => Ok(self.default_key),
        }
    }

    /// Checks that `path` has exactly two unhardened steps, such as `0/5`, as the paths of
    /// [`Signer::get_private_key_at`] and `PartialInput::derivation_path` must.
    ///
    /// # Errors
    /// Returns `SignerError::InvalidDerivationPath` otherwise.
    pub fn check_derivation_path(path: &DerivationPath) -> Result<(), SignerError> {
        match path.as_ref() {
            [ChildNumber::Normal { .. }, ChildNumber::Normal { .. }] => Ok(()),
            _ => Err(SignerError::InvalidDerivationPath(path.clone())),
        }
    }

    /// The wallet's UTXOs, with confidential ones unblinded. Skips outputs that can't be
    /// unblinded with the wallet's key.
    ///
    /// Only finds outputs at the wallet's one address. To find outputs locked by a program, use
    /// [`ProviderTrait::fetch_scripthash_utxos`] with the program's script.
    ///
    /// # Errors
    /// Returns a `SignerError` if querying the provider fails.
    #[cfg(feature = "provider")]
    pub fn get_utxos(&self) -> Result<Vec<T::Utxo>, SignerError> {
        T::fetch_utxos(self)
    }

    /// The wallet's UTXOs that transaction `txid` created.
    ///
    /// # Errors
    /// Returns a `SignerError` if querying the network fails.
    #[cfg(feature = "provider")]
    pub fn get_utxos_txid(&self, txid: T::Txid) -> Result<Vec<T::Utxo>, SignerError> {
        let mut utxos = self.get_utxos()?;

        utxos.retain(|utxo| utxo.txid() == txid);

        Ok(utxos)
    }

    /// `tx` with wallet inputs, a change output and a fee output added, and its fee.
    #[cfg(feature = "provider")]
    fn complete(&self, tx: &FinalTransaction<T>) -> Result<(FinalTransaction<T>, u64), SignerError> {
        tx.check_inputs()?;
        tx.check_unique_inputs()?;

        let fee_rate = self.get_provider()?.fetch_fee_rate(1)?;
        Self::check_fee_rate(fee_rate)?;

        let mut signer_utxos = T::funding_utxos(self, tx)?;
        let mut spent: HashSet<T::OutPoint> = tx.inputs().iter().map(|input| input.partial_input.outpoint()).collect();

        // Skips the outpoints the transaction spends already and the ones the provider lists twice
        signer_utxos.retain(|utxo| spent.insert(utxo.outpoint()));

        // Resolve amounts before sorting so an unreadable UTXO returns an error.
        let mut signer_utxos = signer_utxos
            .into_iter()
            .map(|utxo| utxo.amount().map(|amount| (amount, utxo)))
            .collect::<Result<Vec<_>, _>>()?;
        signer_utxos.sort_by_key(|(amount, _)| std::cmp::Reverse(*amount));

        let mut fee_tx = tx.clone();
        let mut curr_fee = T::MIN_FEE;

        // Each input added after an estimate makes the transaction heavier, so
        // the next estimate also accounts for the fee of those inputs.
        let input_fee = FinalTransaction::<T>::calculate_fee(T::native_input_weight(), fee_rate);
        let mut inputs_since_estimate: u64 = 0;

        let try_estimate = |fee_tx: &FinalTransaction<T>, policy_amount_delta: i64, curr_fee: &mut u64| match self
            .complete_tx(fee_tx.clone(), fee_rate, policy_amount_delta.cast_unsigned())
        {
            Ok(Completion::Success(tx, fee)) => Ok(Some((tx, fee))),
            Ok(Completion::Failure(required_fee)) => {
                *curr_fee = required_fee;
                Ok(None)
            }
            Err(err) => Err(err),
        };

        for (_, utxo) in signer_utxos {
            let policy_amount_delta = fee_tx.calculate_fee_delta(&self.network)?;
            let required_fee = curr_fee.saturating_add(inputs_since_estimate.saturating_mul(input_fee));

            if i128::from(policy_amount_delta) >= i128::from(required_fee) {
                inputs_since_estimate = 0;

                if let Some(result) = try_estimate(&fee_tx, policy_amount_delta, &mut curr_fee)? {
                    return Ok(result);
                }
            }

            // IMPORTANT: must be added to the end of the transaction.
            // Otherwise, the logging of execution traces will be broken
            fee_tx.add_input(utxo.into_input(), Some(NativeSignature::Ecdsa));
            inputs_since_estimate += 1;
        }

        // One last estimate for the UTXOs added since the previous one. No UTXO is left to add,
        // so skip the margin for their fees and let the estimate decide
        let policy_amount_delta = fee_tx.calculate_fee_delta(&self.network)?;

        if i128::from(policy_amount_delta) >= i128::from(curr_fee) {
            inputs_since_estimate = 0;

            if let Some(result) = try_estimate(&fee_tx, policy_amount_delta, &mut curr_fee)? {
                return Ok(result);
            }
        }

        Err(SignerError::NotEnoughFunds(
            curr_fee.saturating_add(inputs_since_estimate.saturating_mul(input_fee)),
        ))
    }

    /// `tx` with a change output and a fee output added at `fee_rate`, or the fee it needs when the
    /// surplus is too small.
    fn complete_strict(&self, tx: &FinalTransaction<T>, fee_rate: f32) -> Result<Completion<T>, SignerError> {
        tx.check_inputs()?;
        tx.check_unique_inputs()?;
        Self::check_fee_rate(fee_rate)?;

        let available_delta = tx.calculate_fee_delta(&self.network)?.max(0).cast_unsigned();

        self.complete_tx(tx.clone(), fee_rate, available_delta)
    }

    /// `tx` with a fee output paying its whole surplus, and the fee that surplus must cover at
    /// `fee_rate`.
    fn complete_strict_fee(
        tx: &FinalTransaction<T>,
        network: &T::Network,
        fee_rate: f32,
    ) -> Result<(FinalTransaction<T>, u64), SignerError> {
        tx.check_inputs()?;
        tx.check_unique_inputs()?;
        Self::check_fee_rate(fee_rate)?;
        T::check_strict_fee(tx)?;

        let surplus = tx.calculate_fee_delta(network)?.max(0).cast_unsigned();
        let mut fee_tx = tx.clone();

        fee_tx.add_fee_output(surplus, network);

        let fee = Self::measure_fee(&fee_tx, network, fee_rate)?;

        Ok((fee_tx, fee))
    }

    /// Appends the change and fee outputs to `fee_tx`, priced at `fee_rate`, without signing.
    fn complete_tx(
        &self,
        mut fee_tx: FinalTransaction<T>,
        fee_rate: f32,
        available_delta: u64,
    ) -> Result<Completion<T>, SignerError> {
        let change_output = T::change_output(self, &fee_tx)?;
        let change_index = fee_tx.n_outputs();

        fee_tx.add_output(change_output);
        fee_tx.add_fee_output(PLACEHOLDER_FEE, &self.network);

        let fee = Self::measure_fee(&fee_tx, &self.network, fee_rate)?;
        let change_minimum = T::change_minimum(&fee_tx.outputs()[change_index]);

        if available_delta
            .checked_sub(fee)
            .is_some_and(|change| change >= change_minimum)
        {
            // We have enough funds to cover the change UTXO
            *fee_tx.outputs_mut()[change_index].amount_mut() = available_delta - fee;
            fee_tx.set_fee(fee);

            if !fee_tx.is_balanced()? {
                return Err(SignerError::Unbalanced);
            }

            return Ok(Completion::Success(fee_tx, fee));
        }

        if T::change_needed(&fee_tx, change_index) {
            return Ok(Completion::Failure(fee.saturating_add(change_minimum)));
        }

        // Not enough funds for the change, so estimate without a change output.
        fee_tx.remove_output(change_index);

        let fee = Self::measure_fee(&fee_tx, &self.network, fee_rate)?;

        if available_delta < fee {
            return Ok(Completion::Failure(fee));
        }

        fee_tx.set_fee(available_delta);

        if !fee_tx.is_balanced()? {
            return Err(SignerError::Unbalanced);
        }

        // The whole delta is the fee, without the change
        Ok(Completion::Success(fee_tx, available_delta))
    }

    /// The fee for the weight of `tx` at `fee_rate` sats/kvb, measured with placeholder signatures
    /// of the largest size the signer makes: 64 bytes for Schnorr, and 71 for low-R ECDSA with its
    /// sighash byte.
    ///
    /// Every program input runs with its signature checks passing, so a placeholder prunes the
    /// program as the real signature does.
    fn measure_fee(tx: &FinalTransaction<T>, network: &T::Network, fee_rate: f32) -> Result<u64, SignerError> {
        let mut pst = tx.extract_pst()?;

        for (index, input_i) in tx.inputs().iter().enumerate() {
            let stack = if let Some(program_input) = &input_i.program_input {
                let witness = match &input_i.required_sig {
                    RequiredSignature::Program(signature) => {
                        program_input.signed_witness(signature, [0; SCHNORR_SIGNATURE_BYTES])?
                    }
                    _ => program_input.witness.shallow_clone(),
                };

                program_input
                    .program
                    .finalize_unverified(&pst, &witness, index, network)
                    .map_err(|source| ProgramError::program_execution(index, source))?
            } else if matches!(input_i.required_sig, RequiredSignature::NativeEcdsa) {
                vec![vec![0; MAX_ECDSA_SIGNATURE_BYTES], vec![0; COMPRESSED_KEY_BYTES]]
            } else {
                continue;
            };

            T::set_final_witness(&mut pst, index, stack);
        }

        Ok(FinalTransaction::<T>::calculate_fee(
            T::fee_weight(&T::extract_tx(&pst)?),
            fee_rate,
        ))
    }

    /// Signs and inserts a signature into appropriate witness value.
    ///
    /// # Errors
    /// Returns a `SignerError` if signing the program fails, if the witness types cannot be
    /// retrieved from the program, if the signature's witness field is not present among the program's
    /// witness fields, or if injecting the signature into the witness value at its path fails.
    fn get_signed_program_witness(
        &self,
        pst: &T::Pst,
        program_input: &ProgramInput<T>,
        program_signature: &ProgramSignature,
        index: usize,
        derivation_path: Option<&DerivationPath>,
    ) -> Result<WitnessValues, SignerError> {
        let signature = self.sign_program(
            pst,
            program_input.program.as_ref(),
            index,
            &self.network,
            derivation_path,
            program_signature.message(),
        )?;

        Ok(program_input.signed_witness(program_signature, signature.serialize())?)
    }

    /// A fee rate is a finite, non-negative number of sats/kvb.
    fn check_fee_rate(fee_rate: f32) -> Result<(), SignerError> {
        if fee_rate.is_finite() && fee_rate >= 0.0 {
            Ok(())
        } else {
            Err(SignerError::InvalidFeeRate(fee_rate))
        }
    }

    /// The default signing path under the account.
    fn default_path() -> DerivationPath {
        DerivationPath::from_str("0/0").expect("the default path is valid")
    }

    /// # Panics
    /// Panics if `path` cannot be derived from `account_xprv`.
    fn derive_key(secp: &Secp256k1<All>, account_xprv: &Xpriv, path: &DerivationPath) -> PrivateKey {
        let derived = account_xprv
            .derive_priv(secp, path)
            .unwrap_or_else(|error| panic!("Cannot derive a key at `{path}`: {error}"));

        PrivateKey::new(derived.private_key, derived.network)
    }
}
