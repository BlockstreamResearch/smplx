#[cfg(feature = "provider")]
use std::collections::HashSet;
use std::collections::{BTreeMap, HashMap};

use simplicityhl::elements::encode;
use simplicityhl::simplicity::bitcoin::XOnlyPublicKey;
use simplicityhl::{WitnessNameToValueMap, WitnessValues};

use elements_miniscript::bitcoin::PublicKey;

use crate::program::ProgramError;
use crate::program::logger::ProgramLogger;
#[cfg(feature = "provider")]
use crate::provider::ProviderTrait;
use crate::signer::Signer;
use crate::target::Target;
#[cfg(feature = "provider")]
use crate::transaction::traits::UtxoTrait;
use crate::transaction::traits::{PartialInputTrait, PartialOutputTrait};
use crate::transaction::{
    DraftInput, DraftTransaction, ExternalWitness, PreparedTransaction, ProgramInput, RequiredSignature,
};
#[cfg(feature = "provider")]
use crate::transaction::{NativeSignature, TxReceipt};

use super::error::WalletError;

/// The amount the wallet gives the change and fee outputs while it measures a transaction's weight.
pub const PLACEHOLDER_FEE: u64 = 1;

/// The most fee measurements of a transaction with change. A program can take another branch at each fee.
const MAX_FEE_MEASUREMENTS: usize = 5;

/// A BIP-340 signature.
const SCHNORR_SIGNATURE_BYTES: usize = 64;

/// The largest low-R ECDSA signature in DER with its sighash byte.
const MAX_ECDSA_SIGNATURE_BYTES: usize = 71;

/// A compressed public key.
const COMPRESSED_KEY_BYTES: usize = 33;

/// The sighash byte of `SIGHASH_ALL`.
const SIGHASH_ALL: u8 = 0x01;

/// A wallet that completes, signs and broadcasts [`DraftTransaction`]s.
///
/// The wallet holds a [`Signer`], which keeps the keys and makes the signatures, and an optional
/// provider for blockchain access. The [`Signer`] describes how the keys derive. The wallet has one
/// address, the P2WPKH address at `0/0` under the account, with a SLIP-77 blinding key on
/// Elements. A partial input's `with_derivation_path` can sign the input with another key, but the
/// wallet only finds and spends its own funds at that one address.
///
/// Without the `provider` feature the wallet has no blockchain access: it can assemble, sign and
/// finalize a transaction it is handed, blinding it on Elements, but it cannot discover UTXOs,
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
/// | [`finalize_strict`](Wallet::finalize_strict) | no | no | yes | no |
/// | [`finalize_strict_fee`](Wallet::finalize_strict_fee) | no | no | only the fee output | no |
/// | [`sign_tx`](Wallet::sign_tx) | no | no | no | no |
/// | [`sign_witnesses`](Wallet::sign_witnesses) | no | no | no | no |
///
/// Each `finalize*` method has an `estimate*` counterpart that completes the transaction the same
/// way and returns its fee without signing: `estimate`, [`estimate_strict`](Wallet::estimate_strict)
/// and [`estimate_strict_fee`](Wallet::estimate_strict_fee), which needs no key.
///
/// Each `finalize*` method is its `prepare*` counterpart followed by
/// [`finalize_prepared`](Wallet::finalize_prepared): `prepare`,
/// [`prepare_strict`](Wallet::prepare_strict) and
/// [`prepare_strict_fee`](Wallet::prepare_strict_fee) complete the transaction the same way and
/// stop before the external witnesses. See [External witnesses](Wallet#external-witnesses).
///
/// Fee rates are in sats/kvb. Every method except `sign_witnesses` runs each program input
/// locally, so a contract that rejects the spend fails with
/// `ProgramError::ProgramExecution` before anything is broadcast.
///
/// # Fees and change
///
/// `finalize`, `finalize_strict` and their estimates append a change output and then a fee
/// output, which has an empty script. The change goes to the transaction's
/// [`change`](crate::transaction::DraftTransaction::change) target, or to the wallet's own address, blinded, if it
/// has none. The wallet measures the weight with placeholder signatures, sets the fee for that
/// weight, pays the rest of the policy-asset surplus as change, and signs. Measuring runs every
/// program input with its signature checks passing, so a placeholder prunes a program as the real
/// signature does. A program can branch on the change and the fee, so the wallet measures again once
/// they are set, until the fee pays for the branch the program takes. A program with an
/// [`ExternalWitness`] doesn't run. Its witness stack counts as `max_stack_bytes`.
/// `finalize_strict_fee` appends only a fee output, which pays the whole surplus.
///
/// Change below [`Target::MIN_FEE`] (blinded) or the dust limit (explicit) is dropped, and the whole
/// surplus becomes the fee. The dust limit is 22 sats on Elements and the limit of the change script
/// on Bitcoin. Blinded change is kept when it is the only blinded output of a
/// transaction that spends a confidential input, or when the transaction doesn't spend any
/// confidential input and exactly one other output is blinded.
/// `finalize_strict_fee` has no change to keep, so it refuses that second transaction instead.
///
/// On Elements change is paid only in the policy asset, and every other asset must already balance.
///
/// Bitcoin has no fee output, so change that would be the only output is kept. A completed Bitcoin
/// transaction with no outputs, or under 65 bytes without witnesses, fails with
/// `WalletError::NoOutputs` or `WalletError::TransactionTooSmall`.
///
/// # External witnesses
///
/// A program input with an [`ExternalWitness`] has a witness the caller sets once every
/// `sighash_all` is final, such as a hash-based signature. The `finalize*` methods and `sign_tx`
/// fail on such an input with `WalletError::MissingExternalWitness`. Instead:
///
/// 1. A `prepare*` method completes the transaction, blinds it on Elements, signs the native
///    inputs and finalizes every other program input. It returns a [`PreparedTransaction`].
/// 2. [`PreparedTransaction::external_inputs`] gives the `sighash_all` of each external input,
///    and [`PreparedTransaction::pst`] the PST it commits to, for a signer that recomputes the
///    hash. The caller signs and sets the witness with [`PreparedTransaction::set_witness`].
/// 3. [`finalize_prepared`](Wallet::finalize_prepared) puts the wallet's signature into each
///    external input that has a [`ProgramSignature`](crate::transaction::ProgramSignature), runs
///    the external programs and returns the transaction.
///
/// The estimates count an external witness stack at its bound, so an estimate returns the fee the
/// `prepare*` counterpart sets.
///
/// Before handing out any `sighash_all`, the `prepare*` methods refuse a bound above
/// [`ExternalWitness::MAX_STACK_BYTES`] or below the parts of the stack that don't depend on the
/// witness. `finalize_prepared` checks the full stack, after the caller signs. Preparing again
/// gives a new `sighash_all`.
pub struct Wallet<T: Target> {
    pub(super) signer: Signer<T>,
    #[cfg(feature = "provider")]
    pub(super) provider: Option<Box<dyn ProviderTrait<T>>>,
}

/// A transaction with its change and fee outputs, ready to sign.
struct CompletedTx<T: Target> {
    dt: DraftTransaction<T>,
    /// The PST the fee was measured on, blinded on Elements. `None` if the final amounts weren't measured.
    pst: Option<T::Pst>,
    fee: u64,
}

enum Completion<T: Target> {
    Success(CompletedTx<T>),
    Failure(u64),
}

impl<T: Target> Wallet<T> {
    /// Creates a wallet from a mnemonic, with `provider` for network access. The network is the
    /// provider's.
    ///
    /// # Panics
    /// Panics if the mnemonic fails to parse, or if deriving the master private key fails.
    #[cfg(feature = "provider")]
    #[must_use]
    pub fn new(mnemonic: &str, provider: Box<dyn ProviderTrait<T>>) -> Self {
        let network = *provider.get_network();
        let mut wallet = Self::from_mnemonic(mnemonic, network);

        wallet.provider = Some(provider);

        wallet
    }

    /// Creates a wallet from a mnemonic and an explicit network, with no blockchain access.
    ///
    /// This is the constructor a host with its own networking should use.
    ///
    /// # Panics
    /// Panics if the mnemonic fails to parse, or if deriving the master private key fails.
    #[must_use]
    pub fn from_mnemonic(mnemonic: &str, network: T::Network) -> Self {
        Self::from_signer(Signer::from_mnemonic(mnemonic, network))
    }

    /// Creates a wallet around `signer`, with no blockchain access.
    #[must_use]
    pub fn from_signer(signer: Signer<T>) -> Self {
        Self {
            signer,
            #[cfg(feature = "provider")]
            provider: None,
        }
    }

    /// Sends `amount` satoshis to `to`, in the policy asset on Elements, from the wallet's funds,
    /// and broadcasts the transaction.
    ///
    /// This is [`Wallet::broadcast`] on a transaction with that one output.
    ///
    /// # Errors
    /// Returns the errors of [`Wallet::broadcast`].
    // TODO: add an ability to send arbitrary assets
    #[cfg(feature = "provider")]
    pub fn send(&self, to: T::Script, amount: u64) -> Result<TxReceipt<'_, T>, WalletError> {
        let mut dt = DraftTransaction::new();

        dt.add_output(T::PartialOutput::explicit(to, amount, self.get_network()));

        let (tx, _fee) = self.finalize(&dt)?;

        Ok(self.get_provider()?.broadcast_transaction(&tx)?)
    }

    /// Completes `dt` with [`Wallet::finalize`] and broadcasts it through the provider.
    ///
    /// Returns only the receipt. To learn the fee, call [`Wallet::finalize`] and broadcast with
    /// [`ProviderTrait::broadcast_transaction`].
    ///
    /// # Errors
    /// Returns the errors of [`Wallet::finalize`], and `WalletError::Provider` if the broadcast
    /// fails. A node's rejection arrives as `WalletError::Provider(ProviderError::BroadcastRejected)`.
    #[cfg(feature = "provider")]
    pub fn broadcast(&self, dt: &DraftTransaction<T>) -> Result<TxReceipt<'_, T>, WalletError> {
        let (tx, _fee) = self.finalize(dt)?;

        Ok(self.get_provider()?.broadcast_transaction(&tx)?)
    }

    /// Completes `dt` with wallet inputs, a change output and a fee output, and signs it, without
    /// broadcasting. Returns the transaction and its fee.
    ///
    /// Fetches the fee rate for a one-block target. If the inputs already in `dt` don't cover the
    /// outputs and the fee, adds the wallet's policy-asset UTXOs as native inputs after `dt`'s own,
    /// largest first, until they do. Skips UTXOs that `dt` already spends. If `dt` has an explicit
    /// change target and no blinded output, adds only explicit UTXOs. See
    /// [Fees and change](Wallet#fees-and-change).
    ///
    /// # Errors
    /// - `WalletError::NotEnoughFunds` if the wallet runs out before the fee is covered.
    /// - `WalletError::PartialInput` if an input is confidential and has no unblinding secrets, or
    ///   its secrets don't open the output it spends.
    /// - `WalletError::DraftTransaction` with `DraftTransactionError::DuplicateInput` if `dt` spends
    ///   an outpoint twice, or with the errors of [`DraftTransaction::extract_blinded_pset`] if its
    ///   outputs can't be blinded.
    /// - `WalletError::ConfidentialInputWithoutBlindedOutput` if `dt` spends a confidential input,
    ///   has an explicit change target, and doesn't have any blinded output.
    /// - `WalletError::Unbalanced` if, on Elements, an asset other than the policy asset doesn't balance.
    /// - `WalletError::NoOutputs` if, on Bitcoin, the completed transaction has no outputs, or
    ///   `WalletError::TransactionTooSmall` if it is under 65 bytes without witnesses after
    ///   adding every UTXO.
    /// - `WalletError::InvalidFeeRate` if the provider's fee rate isn't a finite, non-negative number.
    /// - `WalletError::Provider` or `WalletError::ProviderUnavailable` for provider failures.
    /// - The errors of [`DraftTransaction::calculate_fee_delta`] and [`Wallet::sign_tx`], including
    ///   `ProgramError::ProgramExecution` if a program rejects the spend, and
    ///   `WalletError::MissingExternalWitness` if `dt` has an external input.
    #[cfg(feature = "provider")]
    pub fn finalize(&self, dt: &DraftTransaction<T>) -> Result<(T::Transaction, u64), WalletError> {
        self.finalize_prepared(&self.prepare(dt)?)
    }

    /// Completes `dt` as [`Wallet::finalize`] does and prepares it for the caller to set each
    /// external witness. See [`PreparedTransaction`].
    ///
    /// # Errors
    /// - The errors of [`Wallet::finalize`], except those of the external programs.
    /// - `WalletError::ExternalStackBoundTooLarge` if the bound of an external input is above
    ///   [`ExternalWitness::MAX_STACK_BYTES`], or `WalletError::ExternalStackTooLarge` if it is
    ///   below the parts of the stack that don't depend on the witness.
    #[cfg(feature = "provider")]
    pub fn prepare(&self, dt: &DraftTransaction<T>) -> Result<PreparedTransaction<T>, WalletError> {
        let _logs = ProgramLogger::flush_on_drop();

        self.prepare_tx(self.complete(dt)?)
    }

    /// The fee [`Wallet::finalize`] would pay for `dt`. Completes `dt` the same way, without
    /// signing.
    ///
    /// # Errors
    /// Returns the errors of [`Wallet::finalize`], except those of signing.
    #[cfg(feature = "provider")]
    pub fn estimate(&self, dt: &DraftTransaction<T>) -> Result<u64, WalletError> {
        let _logs = ProgramLogger::flush_on_drop();

        Ok(self.complete(dt)?.fee)
    }

    /// Finalizes a transaction using only the inputs it already has, paying `fee_rate` sats/kvb.
    ///
    /// Unlike `Wallet::finalize`, this doesn't add any wallet inputs or fetch a fee rate, so it
    /// doesn't need a provider. Like `Wallet::finalize`, it appends a fee output and, unless the
    /// change would be too small to keep, a change output before it, then signs and runs every
    /// program input. Returns the transaction and its fee.
    ///
    /// # Errors
    /// - `WalletError::InvalidFeeRate` if `fee_rate` isn't a finite, non-negative number.
    /// - `WalletError::PartialInput` if an input is confidential and has no unblinding secrets, or
    ///   its secrets don't open the output it spends.
    /// - `WalletError::DraftTransaction` with `DraftTransactionError::DuplicateInput` if the
    ///   transaction spends an outpoint twice, or with the errors of
    ///   [`DraftTransaction::extract_blinded_pset`] if its outputs can't be blinded.
    /// - `WalletError::DustAmount` if the inputs don't exceed the outputs by at least [`Target::MIN_FEE`], in
    ///   the policy asset on Elements.
    /// - `WalletError::NotEnoughFeeAmount` if that surplus can't pay the fee, or the fee and the
    ///   smallest blinded change when the change can't be dropped.
    /// - `WalletError::ConfidentialInputWithoutBlindedOutput` if the transaction spends a
    ///   confidential input, has an explicit change target, and doesn't have any blinded output.
    /// - `WalletError::Unbalanced` if, on Elements, an asset other than the policy asset doesn't balance.
    /// - `WalletError::NoOutputs` or `WalletError::TransactionTooSmall` if, on Bitcoin, the completed
    ///   transaction has no outputs or is under 65 bytes without witnesses.
    /// - The errors of [`DraftTransaction::calculate_fee_delta`] and [`Wallet::sign_tx`].
    pub fn finalize_strict(
        &self,
        dt: &DraftTransaction<T>,
        fee_rate: f32,
    ) -> Result<(T::Transaction, u64), WalletError> {
        self.finalize_prepared(&self.prepare_strict(dt, fee_rate)?)
    }

    /// Completes `dt` as [`Wallet::finalize_strict`] does and prepares it for the caller to set
    /// each external witness. See [`PreparedTransaction`].
    ///
    /// # Errors
    /// - The errors of [`Wallet::finalize_strict`], except those of the external programs.
    /// - `WalletError::ExternalStackBoundTooLarge` if the bound of an external input is above
    ///   [`ExternalWitness::MAX_STACK_BYTES`], or `WalletError::ExternalStackTooLarge` if it is
    ///   below the parts of the stack that don't depend on the witness.
    pub fn prepare_strict(
        &self,
        dt: &DraftTransaction<T>,
        fee_rate: f32,
    ) -> Result<PreparedTransaction<T>, WalletError> {
        let _logs = ProgramLogger::flush_on_drop();
        let completion = self.complete_strict(dt, fee_rate)?;
        let policy_amount_delta = dt.calculate_fee_delta(self.get_network())?;

        if policy_amount_delta < T::MIN_FEE.cast_signed() {
            return Err(WalletError::DustAmount(policy_amount_delta));
        }

        match completion {
            Completion::Success(completed) => self.prepare_tx(completed),
            Completion::Failure(required_fee) => {
                Err(WalletError::NotEnoughFeeAmount(policy_amount_delta, required_fee))
            }
        }
    }

    /// The fee [`Wallet::finalize_strict`] would pay for `dt` at `fee_rate` sats/kvb. Completes `dt`
    /// the same way, without signing.
    ///
    /// Returns the fee even if `dt`'s inputs can't cover the fee. If the change is blinded and
    /// can't be dropped, and the surplus is too small for the change, this returns the fee plus
    /// [`Target::MIN_FEE`] instead: the smallest surplus that pays both the fee and the change.
    ///
    /// # Errors
    /// Returns `WalletError::InvalidFeeRate`, `PartialInput`, `DraftTransaction`,
    /// `ConfidentialInputWithoutBlindedOutput`, `Unbalanced`, `NoOutputs` or `TransactionTooSmall`
    /// as [`Wallet::finalize_strict`] does, `ProgramError::ProgramExecution` if a program rejects
    /// the spend, and `WalletError::ExternalStackBoundTooLarge` if the bound of an external input
    /// is above [`ExternalWitness::MAX_STACK_BYTES`].
    pub fn estimate_strict(&self, dt: &DraftTransaction<T>, fee_rate: f32) -> Result<u64, WalletError> {
        let _logs = ProgramLogger::flush_on_drop();

        Ok(match self.complete_strict(dt, fee_rate)? {
            Completion::Success(CompletedTx { fee, .. }) | Completion::Failure(fee) => fee,
        })
    }

    /// Finalizes a transaction using only the inputs and outputs it already has, paying the whole
    /// policy-asset surplus as the fee. Returns the transaction and its fee.
    ///
    /// Appends only a fee output. The surplus, which is known before signing, must cover the fee
    /// at `fee_rate` sats/kvb that [`Wallet::estimate_strict_fee`] returns.
    ///
    /// # Errors
    /// - `WalletError::NotEnoughFeeAmount` if the surplus is below the fee at `fee_rate`.
    /// - `WalletError::SingleBlindedOutput` if `dt` spends no confidential input and blinds
    ///   exactly one output, whose amount and asset anyone could then compute.
    /// - `WalletError::InvalidFeeRate`, `PartialInput`, `DraftTransaction`,
    ///   `ConfidentialInputWithoutBlindedOutput`, `Unbalanced`, `NoOutputs` or `TransactionTooSmall`
    ///   as [`Wallet::finalize_strict`] does, and the errors of [`Wallet::sign_tx`].
    pub fn finalize_strict_fee(
        &self,
        dt: &DraftTransaction<T>,
        fee_rate: f32,
    ) -> Result<(T::Transaction, u64), WalletError> {
        self.finalize_prepared(&self.prepare_strict_fee(dt, fee_rate)?)
    }

    /// Completes `dt` as [`Wallet::finalize_strict_fee`] does and prepares it for the caller to
    /// set each external witness. See [`PreparedTransaction`].
    ///
    /// # Errors
    /// - The errors of [`Wallet::finalize_strict_fee`], except those of the external programs.
    /// - `WalletError::ExternalStackBoundTooLarge` if the bound of an external input is above
    ///   [`ExternalWitness::MAX_STACK_BYTES`], or `WalletError::ExternalStackTooLarge` if it is
    ///   below the parts of the stack that don't depend on the witness.
    pub fn prepare_strict_fee(
        &self,
        dt: &DraftTransaction<T>,
        fee_rate: f32,
    ) -> Result<PreparedTransaction<T>, WalletError> {
        let _logs = ProgramLogger::flush_on_drop();
        let completed = Self::complete_strict_fee(dt, self.get_network(), fee_rate)?;
        let policy_amount_delta = dt.calculate_fee_delta(self.get_network())?;

        if i128::from(policy_amount_delta) < i128::from(completed.fee) {
            return Err(WalletError::NotEnoughFeeAmount(policy_amount_delta, completed.fee));
        }

        if !completed.dt.is_balanced()? {
            return Err(WalletError::Unbalanced);
        }

        self.prepare_tx(CompletedTx {
            fee: policy_amount_delta.cast_unsigned(),
            ..completed
        })
    }

    /// The fee [`Wallet::finalize_strict_fee`] needs `dt` on `network` to pay at `fee_rate`
    /// sats/kvb. Completes `dt` the same way, without signing, and needs no key.
    ///
    /// Returns the fee even if `dt`'s surplus can't cover the fee. Signatures are measured as
    /// placeholders of the largest size the signer makes, and external witnesses at their bounds,
    /// so the fee is never below the one the signed transaction needs. The exception is a program
    /// that branches on the blinding, since every call blinds anew.
    ///
    /// # Errors
    /// Returns `WalletError::SingleBlindedOutput` as [`Wallet::finalize_strict_fee`] does,
    /// `WalletError::InvalidFeeRate`, `PartialInput`, `DraftTransaction`,
    /// `ConfidentialInputWithoutBlindedOutput`, `NoOutputs` or `TransactionTooSmall` as
    /// [`Wallet::finalize_strict`] does, `ProgramError::ProgramExecution` if a program rejects the
    /// spend, and `WalletError::ExternalStackBoundTooLarge` if the bound of an external input is
    /// above [`ExternalWitness::MAX_STACK_BYTES`].
    pub fn estimate_strict_fee(
        dt: &DraftTransaction<T>,
        network: &T::Network,
        fee_rate: f32,
    ) -> Result<u64, WalletError> {
        let _logs = ProgramLogger::flush_on_drop();

        Ok(Self::complete_strict_fee(dt, network, fee_rate)?.fee)
    }

    /// Finalizes `prepared` once the caller has set every external witness. Returns the
    /// transaction and its fee.
    ///
    /// Puts the wallet's Schnorr signature into each external witness that has a
    /// [`ProgramSignature`](crate::transaction::ProgramSignature), then runs each external program
    /// and sets its final witness stack. Doesn't change `prepared`, so a failed call can be retried
    /// after another [`PreparedTransaction::set_witness`], under the same `sighash_all`.
    ///
    /// # Errors
    /// - `WalletError::MissingExternalWitness` if an external witness was never set.
    /// - `ProgramError::ProgramExecution` if a program rejects its witness, or, on Elements, if the
    ///   witness stack doesn't pay for the program's execution cost.
    /// - `WalletError::ExternalStackTooLarge` if a final stack, padding included, is above its bound.
    /// - Another `WalletError` if signing or injecting a signature into a witness fails.
    pub fn finalize_prepared(&self, prepared: &PreparedTransaction<T>) -> Result<(T::Transaction, u64), WalletError> {
        let _logs = ProgramLogger::flush_on_drop();

        Ok((T::extract_tx(&self.finalize_pst(prepared)?)?, prepared.fee()))
    }

    /// Signs exactly the transaction it is given, blinding the transaction on Elements, and
    /// finalizes every program input.
    ///
    /// Doesn't add any input, change output or fee output, and doesn't check that `dt` balances.
    /// The node rejects a transaction that doesn't balance, including its fee output. Runs
    /// [`Wallet::sign_witnesses`], then executes each program input with its signed witness and
    /// sets the input's final witness. Call `extract_tx()` on the result for the transaction.
    ///
    /// # Errors
    /// Returns `ProgramError::ProgramExecution` with the input's index if a program rejects the
    /// spend, `WalletError::MissingExternalWitness` if `dt` has an external input, and the errors
    /// of [`Wallet::sign_witnesses`].
    pub fn sign_tx(&self, dt: &DraftTransaction<T>) -> Result<T::Pst, WalletError> {
        self.finalize_pst(&self.prepare_tx(CompletedTx {
            dt: dt.clone(),
            pst: None,
            fee: 0,
        })?)
    }

    /// Signs the `RequiredSignature::NativeEcdsa` inputs and injects signatures into program witnesses,
    /// without executing or finalizing the programs, blinding the transaction on Elements first.
    /// Inputs that require no signature stay unsigned.
    ///
    /// Returns the PST, with the native inputs finalized, and each program input's witness with
    /// its signature inserted, by input index. Blinding draws a new ephemeral key for every blinded
    /// output, so when `dt` has blinded outputs, every call produces a different `sighash_all`.
    ///
    /// Running a program input with [`ProgramTrait::finalize`](crate::program::ProgramTrait::finalize) on the result is a dry run: it
    /// checks the program with its real signature without finalizing anything.
    ///
    /// # Errors
    /// Returns `WalletError::PartialInput` as [`Wallet::finalize_strict`] does, the errors of
    /// [`DraftTransaction::extract_blinded_pset`] as `WalletError::DraftTransaction`, and another
    /// `WalletError` if signing or injecting a signature into a program witness fails.
    pub fn sign_witnesses(
        &self,
        dt: &DraftTransaction<T>,
    ) -> Result<(T::Pst, HashMap<usize, WitnessValues>), WalletError> {
        dt.check_inputs()?;

        self.sign_pst(dt, dt.extract_pst()?)
    }

    /// The signer that holds the wallet's keys.
    #[must_use]
    pub const fn get_signer(&self) -> &Signer<T> {
        &self.signer
    }

    /// Returns a reference to the active configured network provider.
    ///
    /// # Errors
    /// Returns `ProviderUnavailable` when the wallet was built without one.
    #[cfg(feature = "provider")]
    pub fn get_provider(&self) -> Result<&dyn ProviderTrait<T>, WalletError> {
        self.provider.as_deref().ok_or(WalletError::ProviderUnavailable)
    }

    /// Returns the network used to derive keys and finalize transactions.
    #[must_use]
    pub const fn get_network(&self) -> &T::Network {
        self.signer.get_network()
    }

    /// The wallet's P2WPKH address, at `0/0` under the account, without a blinding key.
    #[must_use]
    pub fn get_address(&self) -> T::Address {
        self.signer.get_address()
    }

    /// The x-only public key at the default path, for a contract that checks the wallet's
    /// Schnorr signatures.
    #[must_use]
    pub fn get_schnorr_public_key(&self) -> XOnlyPublicKey {
        self.signer.get_schnorr_public_key()
    }

    /// The public key at the default path, for ECDSA.
    #[must_use]
    pub const fn get_ecdsa_public_key(&self) -> PublicKey {
        self.signer.get_ecdsa_public_key()
    }

    /// The wallet's UTXOs, with confidential ones unblinded. Skips outputs that can't be
    /// unblinded with the wallet's key.
    ///
    /// Only finds outputs at the wallet's one address. To find outputs locked by a program, use
    /// [`ProviderTrait::fetch_scripthash_utxos`] with the program's script.
    ///
    /// # Errors
    /// Returns a `WalletError` if querying the provider fails.
    #[cfg(feature = "provider")]
    pub fn get_utxos(&self) -> Result<Vec<T::Utxo>, WalletError> {
        T::fetch_utxos(self)
    }

    /// The wallet's UTXOs that transaction `txid` created.
    ///
    /// # Errors
    /// Returns a `WalletError` if querying the network fails.
    #[cfg(feature = "provider")]
    pub fn get_utxos_txid(&self, txid: T::Txid) -> Result<Vec<T::Utxo>, WalletError> {
        let mut utxos = self.get_utxos()?;

        utxos.retain(|utxo| utxo.txid() == txid);

        Ok(utxos)
    }

    /// `dt` with wallet inputs, a change output and a fee output added, and its fee.
    #[cfg(feature = "provider")]
    fn complete(&self, dt: &DraftTransaction<T>) -> Result<CompletedTx<T>, WalletError> {
        dt.check_inputs()?;
        dt.check_unique_inputs()?;

        let fee_rate = self.get_provider()?.fetch_fee_rate(1)?;
        Self::check_fee_rate(fee_rate)?;

        let mut wallet_utxos = T::funding_utxos(self, dt)?;
        let mut spent: HashSet<T::OutPoint> = dt.inputs().iter().map(|input| input.partial_input.outpoint()).collect();

        // Skips the outpoints the transaction spends already and the ones the provider lists twice
        wallet_utxos.retain(|utxo| spent.insert(utxo.outpoint()));

        // Resolve amounts before sorting so an unreadable UTXO returns an error.
        let mut wallet_utxos = wallet_utxos
            .into_iter()
            .map(|utxo| utxo.amount().map(|amount| (amount, utxo)))
            .collect::<Result<Vec<_>, _>>()?;
        wallet_utxos.sort_by_key(|(amount, _)| std::cmp::Reverse(*amount));

        let mut fee_dt = dt.clone();
        // Any fee at a positive rate is at least 1 sat.
        let mut curr_fee: u64 = 1;

        // Each input added after an estimate makes the transaction heavier, so
        // the next estimate also accounts for the fee of those inputs.
        let input_fee = DraftTransaction::<T>::calculate_fee(T::native_input_weight(), fee_rate);
        let mut inputs_since_estimate: u64 = 0;

        let try_estimate = |fee_dt: &DraftTransaction<T>, policy_amount_delta: i64, curr_fee: &mut u64| match self
            .complete_tx(fee_dt.clone(), fee_rate, policy_amount_delta.cast_unsigned())
        {
            Ok(Completion::Success(completed)) => Ok(Some(completed)),
            Ok(Completion::Failure(required_fee)) => {
                *curr_fee = required_fee;
                Ok(None)
            }
            Err(err) => Err(err),
        };

        for (_, utxo) in wallet_utxos {
            let policy_amount_delta = fee_dt.calculate_fee_delta(self.get_network())?;
            let required_fee = curr_fee.saturating_add(inputs_since_estimate.saturating_mul(input_fee));

            if i128::from(policy_amount_delta) >= i128::from(required_fee) {
                inputs_since_estimate = 0;

                match try_estimate(&fee_dt, policy_amount_delta, &mut curr_fee) {
                    Ok(Some(result)) => return Ok(result),
                    Ok(None) | Err(WalletError::TransactionTooSmall(_)) => {}
                    Err(err) => return Err(err),
                }
            }

            // IMPORTANT: must be added to the end of the transaction.
            // Otherwise, the logging of execution traces will be broken
            fee_dt.add_input(utxo.into_input(), Some(NativeSignature::Ecdsa));
            inputs_since_estimate += 1;
        }

        // One last estimate for the UTXOs added since the previous one. No UTXO is left to add,
        // so skip the margin for their fees and let the estimate decide
        let policy_amount_delta = fee_dt.calculate_fee_delta(self.get_network())?;

        if i128::from(policy_amount_delta) >= i128::from(curr_fee) {
            inputs_since_estimate = 0;

            if let Some(result) = try_estimate(&fee_dt, policy_amount_delta, &mut curr_fee)? {
                return Ok(result);
            }
        }

        Err(WalletError::NotEnoughFunds(
            curr_fee.saturating_add(inputs_since_estimate.saturating_mul(input_fee)),
        ))
    }

    /// `dt` with a change output and a fee output added at `fee_rate`, or the fee it needs when the
    /// surplus is too small.
    fn complete_strict(&self, dt: &DraftTransaction<T>, fee_rate: f32) -> Result<Completion<T>, WalletError> {
        dt.check_inputs()?;
        dt.check_unique_inputs()?;
        Self::check_fee_rate(fee_rate)?;

        let available_delta = dt.calculate_fee_delta(self.get_network())?.max(0).cast_unsigned();

        self.complete_tx(dt.clone(), fee_rate, available_delta)
    }

    /// `dt` with a fee output paying its whole surplus, and the fee that surplus must cover at
    /// `fee_rate`.
    fn complete_strict_fee(
        dt: &DraftTransaction<T>,
        network: &T::Network,
        fee_rate: f32,
    ) -> Result<CompletedTx<T>, WalletError> {
        dt.check_inputs()?;
        dt.check_unique_inputs()?;
        Self::check_fee_rate(fee_rate)?;
        T::check_strict_fee(dt)?;

        let surplus = dt.calculate_fee_delta(network)?.max(0).cast_unsigned();
        let mut fee_dt = dt.clone();

        fee_dt.add_fee_output(surplus, network);
        T::check_completed(&fee_dt)?;

        let (pst, fee) = Self::measure_fee(&fee_dt, network, fee_rate)?;

        Ok(CompletedTx {
            dt: fee_dt,
            pst: Some(pst),
            fee,
        })
    }

    /// Appends the change and fee outputs to `fee_dt`, priced at `fee_rate`, without signing.
    ///
    /// A program can branch on the change and the fee, so the fee is measured again with the final
    /// amounts until it pays for the branch the program takes.
    fn complete_tx(
        &self,
        mut fee_dt: DraftTransaction<T>,
        fee_rate: f32,
        available_delta: u64,
    ) -> Result<Completion<T>, WalletError> {
        let change_output = T::change_output(self, &fee_dt)?;
        let change_index = fee_dt.n_outputs();

        fee_dt.add_output(change_output);
        fee_dt.add_fee_output(PLACEHOLDER_FEE, self.get_network());

        let change_minimum = T::change_minimum(&fee_dt.outputs()[change_index]);
        let covers_change = |fee: u64| {
            available_delta
                .checked_sub(fee)
                .is_some_and(|change| change >= change_minimum)
        };
        let set_amounts = |fee_dt: &mut DraftTransaction<T>, fee: u64| {
            *fee_dt.outputs_mut()[change_index].amount_mut() = available_delta - fee;
            fee_dt.set_fee(fee);
        };

        let (_, mut fee) = Self::measure_fee(&fee_dt, self.get_network(), fee_rate)?;
        // The lowest measured fee that is enough for the transaction
        let mut paying: Option<(u64, Option<T::Pst>)> = None;

        for _ in 1..MAX_FEE_MEASUREMENTS {
            if !covers_change(fee) {
                break;
            }

            set_amounts(&mut fee_dt, fee);

            // Only a program that runs can make the weight depend on the amounts
            if !fee_dt.runs_programs() {
                paying = Some((fee, None));
                break;
            }

            let (pst, required_fee) = Self::measure_fee(&fee_dt, self.get_network(), fee_rate)?;

            if required_fee <= fee && paying.as_ref().is_none_or(|(lowest, _)| fee < *lowest) {
                paying = Some((fee, Some(pst)));
            }
            if required_fee == fee {
                break;
            }

            fee = required_fee;
        }

        if let Some((fee, pst)) = paying {
            // We have enough funds to cover the change UTXO
            set_amounts(&mut fee_dt, fee);

            if !fee_dt.is_balanced()? {
                return Err(WalletError::Unbalanced);
            }

            T::check_completed(&fee_dt)?;

            return Ok(Completion::Success(CompletedTx { dt: fee_dt, pst, fee }));
        }

        // If the surplus still covers the change, every measured fee was too small.
        if covers_change(fee) || T::change_needed(&fee_dt, change_index) {
            return Ok(Completion::Failure(fee.saturating_add(change_minimum)));
        }

        // Not enough funds for the change, so estimate without a change output.
        fee_dt.remove_output(change_index);
        // The whole surplus becomes the fee, so measure with that amount.
        fee_dt.set_fee(available_delta);

        let (pst, fee) = Self::measure_fee(&fee_dt, self.get_network(), fee_rate)?;

        if available_delta < fee {
            return Ok(Completion::Failure(fee));
        }

        if !fee_dt.is_balanced()? {
            return Err(WalletError::Unbalanced);
        }

        T::check_completed(&fee_dt)?;

        Ok(Completion::Success(CompletedTx {
            dt: fee_dt,
            pst: Some(pst),
            fee: available_delta,
        }))
    }

    /// Signs `completed` and finalizes every program input without an external witness, keeping
    /// the `sighash_all` of each external one.
    ///
    /// Signs the completed PST the fee was measured on: blinding again could make a program take another
    /// branch, which the fee may not pay for.
    fn prepare_tx(&self, completed: CompletedTx<T>) -> Result<PreparedTransaction<T>, WalletError> {
        let CompletedTx { dt, pst, fee } = completed;
        let (mut pst, signed_witnesses) = match pst {
            Some(pst) => self.sign_pst(&dt, pst)?,
            None => self.sign_witnesses(&dt)?,
        };
        let mut sighashes = BTreeMap::new();

        for (index, input) in dt.inputs().iter().enumerate() {
            let Some(program_input) = &input.program_input else {
                continue;
            };

            if let Some(external_witness) = program_input.external_witness {
                Self::check_stack_bound(external_witness, index)?;

                let min_stack_bytes = program_input.program.min_stack_bytes()?;

                if min_stack_bytes > external_witness.max_stack_bytes() {
                    return Err(WalletError::ExternalStackTooLarge {
                        input_index: index,
                        stack_bytes: min_stack_bytes,
                        max_stack_bytes: external_witness.max_stack_bytes(),
                    });
                }

                let env = program_input
                    .program
                    .get_env(&pst, index, self.get_network())
                    .map_err(|source| ProgramError::program_execution(&dt, index, source))?;

                sighashes.insert(index, T::sighash_all(&env));
                continue;
            }

            let stack = program_input
                .program
                .finalize(&pst, &signed_witnesses[&index], index, self.get_network())
                .map_err(|source| ProgramError::program_execution(&dt, index, source))?;

            T::set_final_witness(&mut pst, index, stack);
        }

        Ok(PreparedTransaction::new(dt, pst, sighashes, fee))
    }

    /// Signs `pst`, the PST of `dt`, as [`Wallet::sign_witnesses`] does.
    fn sign_pst(
        &self,
        dt: &DraftTransaction<T>,
        mut pst: T::Pst,
    ) -> Result<(T::Pst, HashMap<usize, WitnessValues>), WalletError> {
        let mut signed_witnesses = HashMap::new();
        let mut native_inputs = Vec::new();

        for (index, input) in dt.inputs().iter().enumerate() {
            if let Some(program_input) = &input.program_input {
                signed_witnesses.insert(index, self.program_witness(&pst, input, program_input, index)?);
            } else if matches!(input.required_sig, RequiredSignature::NativeEcdsa) {
                // An input that requires no signature is left for its owner to satisfy
                native_inputs.push((index, input.partial_input.derivation_path()));
            }
        }

        // Native inputs share one sighash computation
        let signatures = T::sign_native_inputs(&self.signer, &pst, &native_inputs)?;

        for ((index, _), (public_key, signature)) in native_inputs.into_iter().zip(signatures) {
            let mut raw_sig = signature.serialize_der().to_vec();
            raw_sig.push(SIGHASH_ALL);

            T::set_final_witness(&mut pst, index, vec![raw_sig, public_key.to_bytes()]);
        }

        Ok((pst, signed_witnesses))
    }

    /// The PST of `prepared` with every external input finalized.
    fn finalize_pst(&self, prepared: &PreparedTransaction<T>) -> Result<T::Pst, WalletError> {
        let mut pst = prepared.pst.clone();

        for (index, input) in prepared.dt.inputs().iter().enumerate() {
            let Some(program_input) = &input.program_input else {
                continue;
            };
            let Some(external_witness) = program_input.external_witness else {
                continue;
            };

            if !prepared.is_witness_set(index) {
                return Err(WalletError::MissingExternalWitness(index));
            }

            let witness = self.program_witness(&pst, input, program_input, index)?;
            let stack = program_input
                .program
                .finalize(&pst, &witness, index, self.get_network())
                .map_err(|source| ProgramError::program_execution(&prepared.dt, index, source))?;
            let stack_bytes = encode::serialize(&stack).len();

            if stack_bytes > external_witness.max_stack_bytes() {
                return Err(WalletError::ExternalStackTooLarge {
                    input_index: index,
                    stack_bytes,
                    max_stack_bytes: external_witness.max_stack_bytes(),
                });
            }

            T::set_final_witness(&mut pst, index, stack);
        }

        Ok(pst)
    }

    /// The witness of `program_input`, input `index` of `pst`, with the wallet's signature put
    /// where the input's [`ProgramSignature`](crate::transaction::ProgramSignature) says.
    fn program_witness(
        &self,
        pst: &T::Pst,
        input: &DraftInput<T>,
        program_input: &ProgramInput<T>,
        index: usize,
    ) -> Result<WitnessValues, WalletError> {
        let RequiredSignature::Program(program_signature) = &input.required_sig else {
            return Ok(program_input.witness.shallow_clone());
        };
        let signature = self.signer.sign_program(
            pst,
            program_input.program.as_ref(),
            index,
            input.partial_input.derivation_path(),
            program_signature.message(),
        )?;

        Ok(program_input.signed_witness(program_signature, signature.serialize())?)
    }

    /// The unsigned PST of `dt`, and the fee for its weight at `fee_rate` sats/kvb, measured with
    /// placeholder signatures of the largest size the signer makes: 64 bytes for Schnorr, and 71 for
    /// low-R ECDSA with its sighash byte.
    ///
    /// Every program input runs with its signature checks passing, so a placeholder prunes the
    /// program as the real signature does. A program with an external witness doesn't run. Its
    /// witness stack counts as `max_stack_bytes`.
    fn measure_fee(
        dt: &DraftTransaction<T>,
        network: &T::Network,
        fee_rate: f32,
    ) -> Result<(T::Pst, u64), WalletError> {
        let unsigned_pst = dt.extract_pst()?;
        let mut pst = unsigned_pst.clone();

        for (index, input) in dt.inputs().iter().enumerate() {
            let stack = if let Some(program_input) = &input.program_input {
                if let Some(external_witness) = program_input.external_witness {
                    Self::check_stack_bound(external_witness, index)?;

                    // The caller's witness doesn't exist yet, so only check that the program spends the input
                    program_input
                        .program
                        .get_env(&pst, index, network)
                        .map_err(|source| ProgramError::program_execution(dt, index, source))?;

                    external_witness.placeholder_stack()
                } else {
                    let witness = match &input.required_sig {
                        RequiredSignature::Program(signature) => {
                            program_input.signed_witness(signature, [0; SCHNORR_SIGNATURE_BYTES])?
                        }
                        _ => program_input.witness.shallow_clone(),
                    };

                    program_input
                        .program
                        .finalize_unverified(&pst, &witness, index, network)
                        .map_err(|source| ProgramError::program_execution(dt, index, source))?
                }
            } else if matches!(input.required_sig, RequiredSignature::NativeEcdsa) {
                vec![vec![0; MAX_ECDSA_SIGNATURE_BYTES], vec![0; COMPRESSED_KEY_BYTES]]
            } else {
                continue;
            };

            T::set_final_witness(&mut pst, index, stack);
        }

        let fee = DraftTransaction::<T>::calculate_fee(T::fee_weight(&T::extract_tx(&pst)?), fee_rate);

        Ok((unsigned_pst, fee))
    }

    /// Refuses a bound above [`ExternalWitness::MAX_STACK_BYTES`], so no larger placeholder is allocated.
    fn check_stack_bound(external_witness: ExternalWitness, input_index: usize) -> Result<(), WalletError> {
        if external_witness.max_stack_bytes() > ExternalWitness::MAX_STACK_BYTES {
            return Err(WalletError::ExternalStackBoundTooLarge {
                input_index,
                max_stack_bytes: external_witness.max_stack_bytes(),
            });
        }

        Ok(())
    }

    /// A fee rate is a finite, non-negative number of sats/kvb.
    fn check_fee_rate(fee_rate: f32) -> Result<(), WalletError> {
        if fee_rate.is_finite() && fee_rate >= 0.0 {
            Ok(())
        } else {
            Err(WalletError::InvalidFeeRate(fee_rate))
        }
    }
}
