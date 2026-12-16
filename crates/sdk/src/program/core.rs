use std::sync::{Arc, OnceLock};

use dyn_clone::DynClone;

use simplicityhl::elements::encode;
use simplicityhl::simplicity::bitcoin::XOnlyPublicKey;
use simplicityhl::simplicity::hashes::hash160;
use simplicityhl::simplicity::jet::JetEnvironment;
use simplicityhl::simplicity::{Cmr, RedeemNode};
use simplicityhl::{Arguments, Parameters, WitnessTypes, WitnessValues};
use simplicityhl::{CompiledProgram, UnstableFeatures};

use crate::global::GlobalConfig;
use crate::program::logger::ProgramLogger;
use crate::target::Target;
use crate::transaction::{AddressTrait, ScriptTrait};
use crate::utils::{fit_budget, hash_script, tap_data_hash, tr_unspendable_key};

use super::error::ProgramError;
use super::unverified_env::UnverifiedEnv;

/// What the [`Wallet`](crate::wallet::Wallet) needs from a program to sign and finalize a
/// program input.
///
/// [`Program`] implements it, as does `&P` for any `P: ProgramTrait<T>`.
/// [`ProgramInput`](crate::transaction::ProgramInput) holds a `Box<dyn ProgramTrait<T>>`, which
/// is `Clone`.
pub trait ProgramTrait<T: Target>: DynClone + Send + Sync {
    /// Retrieves the types of arguments required by a `simplicity` program.
    ///
    /// # Errors
    /// Returns a `ProgramError` if parsing or generating ABI metadata fails.
    fn get_argument_types(&self) -> Result<Parameters, ProgramError>;

    /// Retrieves the witness types required by a `simplicity` program.
    ///
    /// # Errors
    /// Returns a `ProgramError` if parsing or generating ABI metadata fails.
    fn get_witness_types(&self) -> Result<WitnessTypes, ProgramError>;

    /// The Simplicity transaction environment for input `input_index` of `pst`: what the
    /// program's transaction jets, such as `jet::sig_all_hash()`, read.
    ///
    /// # Errors
    /// Returns `ProgramError::MissingWitnessUtxo` if an input of `pst` doesn't carry the output it
    /// spends, `ProgramError::UtxoIndexOutOfBounds` if `input_index` is past the inputs, and
    /// `ProgramError::ScriptPubkeyMismatch` if the input doesn't spend this program's address.
    fn get_env(&self, pst: &T::Pst, input_index: usize, network: &T::Network) -> Result<T::Env, ProgramError>;

    /// Runs the program locally on input `input_index` of `pst` with `witness` and returns the
    /// input's witness stack: `[witness, program, cmr, control_block]`, with an all-zero padding
    /// item first when Bitcoin needs one to cover the execution cost.
    ///
    /// Satisfies the program and prunes the branches the spend doesn't take, which runs the
    /// program on the Bit Machine. With [`Verbosity`](crate::global::Verbosity) `Debug` or
    /// `Trace`, the execution output is buffered, not printed: call [`ProgramLogger::flush_logs`]
    /// to print the output.
    ///
    /// Implementations must fit the pruned program's static cost into the budget of the witness
    /// stack they return. Use [`fit_budget`] for this, the same way the built-in `Program` does.
    ///
    /// # Errors
    /// - `ProgramError::WitnessSatisfaction` if the witness doesn't fit the program's witness types.
    /// - `ProgramError::Pruning` if the program fails. A failed `assert!` or jet is
    ///   `ExecutionError::JetFailed`. Reaching a pruned branch, for example with `unwrap(None)`, is
    ///   `ExecutionError::ReachedPrunedBranch`. Exceeding the Bit Machine's limits is
    ///   `ExecutionError::LimitExceeded`.
    /// - `ProgramError::InsufficientBudget` if the witness stack doesn't pay for the program's
    ///   execution cost, or `ProgramError::CostAboveConsensusMax` if no padding can.
    /// - The errors of [`ProgramTrait::get_env`] and of compiling the program.
    fn finalize(
        &self,
        pst: &T::Pst,
        witness: &WitnessValues,
        input_index: usize,
        network: &T::Network,
    ) -> Result<Vec<Vec<u8>>, ProgramError>;

    /// Returns the witness stack [`ProgramTrait::finalize`] would, with every signature check
    /// passing.
    ///
    /// A placeholder signature prunes the program as a real one does, so the stack has the size
    /// of the signed one. The stack is never valid on chain: it prices a spend before signing.
    ///
    /// # Errors
    /// Returns the errors of [`ProgramTrait::finalize`], except that no signature check fails.
    fn finalize_unverified(
        &self,
        pst: &T::Pst,
        witness: &WitnessValues,
        input_index: usize,
        network: &T::Network,
    ) -> Result<Vec<Vec<u8>>, ProgramError>;

    /// The fewest bytes a witness stack of [`ProgramTrait::finalize`] serializes to: the CMR and
    /// the control block, with an empty Simplicity witness and program.
    ///
    /// # Errors
    /// Returns the errors of compiling the program.
    fn min_stack_bytes(&self) -> Result<usize, ProgramError>;
}

/// A `SimplicityHL` program with its arguments, its Taproot internal key, and its storage slots.
///
/// The program compiles on first use, and the result is cached and shared between clones. The
/// getters that need the compiled program panic if it doesn't compile. Call [`Program::load`]
/// to get the compile error instead.
///
/// The program's address is a Taproot output. Its script tree holds the program as one leaf and
/// one hidden leaf per storage slot, `tagged_hash("TapData", slot)`. The tree is left-folded:
/// `tapbranch(tapbranch(tapbranch(program, slot0), slot1), slot2)`. So the source, the arguments
/// and the debug-symbol setting determine the CMR, and the address also depends on the internal
/// key and the storage.
///
/// Code generated by `simplex build` wraps a `Program` in one type per contract. Call `as_ref()`
/// on that type to get the `Program`.
#[derive(Clone)]
pub struct Program<T: Target> {
    source: Arc<str>,
    arguments: Arguments,
    pub_key: XOnlyPublicKey,
    storage: Vec<Vec<u8>>,
    include_debug_symbols: Option<bool>,
    compiled: Arc<OnceLock<(CompiledProgram, Cmr)>>,
    spend_info: OnceLock<T::TaprootSpendInfo>,
}

dyn_clone::clone_trait_object!(<T> ProgramTrait<T> where T: Target);

impl<T: Target> ProgramTrait<T> for Program<T> {
    fn get_argument_types(&self) -> Result<Parameters, ProgramError> {
        self.get_argument_types()
    }

    fn get_witness_types(&self) -> Result<WitnessTypes, ProgramError> {
        self.get_witness_types()
    }

    fn get_env(&self, pst: &T::Pst, input_index: usize, network: &T::Network) -> Result<T::Env, ProgramError> {
        let cmr = self.cmr()?;
        let spent_outputs = T::spent_outputs(pst)?;

        let Some(spent_output) = spent_outputs.get(input_index) else {
            return Err(ProgramError::UtxoIndexOutOfBounds {
                input_index,
                utxo_count: spent_outputs.len(),
            });
        };

        let expected = self.get_script_pubkey(network);
        let actual = T::output_script(spent_output);

        if *actual != expected {
            return Err(ProgramError::ScriptPubkeyMismatch {
                expected_hash: hash160::Hash::hash(expected.as_bytes()).to_string(),
                actual_hash: hash160::Hash::hash(actual.as_bytes()).to_string(),
            });
        }

        T::env(
            pst,
            spent_outputs,
            u32::try_from(input_index)?,
            cmr,
            self.taproot_spend_info()?,
            network,
        )
    }

    fn finalize(
        &self,
        pst: &T::Pst,
        witness: &WitnessValues,
        input_index: usize,
        network: &T::Network,
    ) -> Result<Vec<Vec<u8>>, ProgramError> {
        let env = self.get_env(pst, input_index, network)?;
        let pruned = self.prune(witness, input_index, &env)?;

        self.witness_stack(&pruned)
    }

    fn finalize_unverified(
        &self,
        pst: &T::Pst,
        witness: &WitnessValues,
        input_index: usize,
        network: &T::Network,
    ) -> Result<Vec<Vec<u8>>, ProgramError> {
        let env = self.get_env(pst, input_index, network)?;
        let pruned = self.prune(witness, input_index, &UnverifiedEnv::<T>::new(&env))?;

        self.witness_stack(&pruned)
    }

    fn min_stack_bytes(&self) -> Result<usize, ProgramError> {
        Ok(encode::serialize(&self.stack(Vec::new(), Vec::new())?).len())
    }
}

impl<T: Target, P: ProgramTrait<T>> ProgramTrait<T> for &P {
    fn get_argument_types(&self) -> Result<Parameters, ProgramError> {
        (*self).get_argument_types()
    }

    fn get_witness_types(&self) -> Result<WitnessTypes, ProgramError> {
        (*self).get_witness_types()
    }

    fn get_env(&self, pst: &T::Pst, input_index: usize, network: &T::Network) -> Result<T::Env, ProgramError> {
        (*self).get_env(pst, input_index, network)
    }

    fn finalize(
        &self,
        pst: &T::Pst,
        witness: &WitnessValues,
        input_index: usize,
        network: &T::Network,
    ) -> Result<Vec<Vec<u8>>, ProgramError> {
        (*self).finalize(pst, witness, input_index, network)
    }

    fn finalize_unverified(
        &self,
        pst: &T::Pst,
        witness: &WitnessValues,
        input_index: usize,
        network: &T::Network,
    ) -> Result<Vec<Vec<u8>>, ProgramError> {
        (*self).finalize_unverified(pst, witness, input_index, network)
    }

    fn min_stack_bytes(&self) -> Result<usize, ProgramError> {
        (*self).min_stack_bytes()
    }
}

impl<T: Target> AsRef<Program<T>> for Program<T> {
    fn as_ref(&self) -> &Program<T> {
        self
    }
}

impl<T: Target> Program<T> {
    /// The width of a storage slot.
    pub const STORAGE_SLOT_BYTES: usize = 32;

    /// The most storage slots a program can have. Each slot deepens the Taproot tree by one, and
    /// the tree is at most 128 layers deep.
    pub const MAX_STORAGE_SLOTS: usize = 128;

    /// Creates a program from `SimplicityHL` source and its `param::` arguments. The source
    /// compiles later, on first use.
    ///
    /// The Taproot internal key is [`tr_unspendable_key`], and there aren't any storage slots.
    #[must_use]
    pub fn new(source: impl Into<Arc<str>>, arguments: impl Into<Arguments>) -> Self {
        Self {
            source: source.into(),
            pub_key: tr_unspendable_key(),
            arguments: arguments.into(),
            storage: Vec::new(),
            include_debug_symbols: None,
            compiled: Arc::new(OnceLock::new()),
            spend_info: OnceLock::new(),
        }
    }

    /// Sets the Taproot internal key, which changes the address.
    #[must_use]
    pub fn with_taproot_pubkey(mut self, pub_key: XOnlyPublicKey) -> Self {
        self.pub_key = pub_key;
        self.spend_info = OnceLock::new();

        self
    }

    /// Compiles the program with or without debug symbols, overriding [`GlobalConfig`].
    ///
    /// Debug symbols change the CMR and so the address. A program whose address must match one
    /// computed elsewhere, such as a deployed contract, should set this explicitly, because
    /// verbosity `Debug` or `Trace` turns debug symbols on by default.
    #[must_use]
    pub fn with_debug_symbols(mut self, include: bool) -> Self {
        self.include_debug_symbols = Some(include);
        // This changes the output CMR, so we need to update the cache
        self.compiled = Arc::new(OnceLock::new());
        self.spend_info = OnceLock::new();

        self
    }

    /// Replaces the storage with `capacity` zeroed slots.
    ///
    /// # Panics
    /// Panics if `capacity` exceeds `MAX_STORAGE_SLOTS`.
    #[must_use]
    pub fn with_storage_capacity(mut self, capacity: usize) -> Self {
        Self::check_storage_capacity(capacity);

        self.storage = vec![vec![0u8; Self::STORAGE_SLOT_BYTES]; capacity];
        self.spend_info = OnceLock::new();

        self
    }

    /// Replaces the storage with `storage`, one value per slot.
    ///
    /// # Panics
    /// Panics if a value is not `STORAGE_SLOT_BYTES` wide, or if there are more than `MAX_STORAGE_SLOTS`.
    pub fn set_storage(&mut self, storage: impl IntoIterator<Item = impl Into<Vec<u8>>>) {
        let storage: Vec<Vec<u8>> = storage.into_iter().map(Into::into).collect();

        Self::check_storage_capacity(storage.len());

        self.storage = vec![vec![0u8; Self::STORAGE_SLOT_BYTES]; storage.len()];
        self.spend_info = OnceLock::new();

        for (index, value) in storage.into_iter().enumerate() {
            self.set_storage_at(index, value);
        }
    }

    /// Sets a 32-byte value at the specified index in the storage.
    ///
    /// # Panics
    /// Panics if the `index` is out of bounds for the initialized storage, or if the value is not
    /// `STORAGE_SLOT_BYTES` wide.
    pub fn set_storage_at(&mut self, index: usize, new_value: impl Into<Vec<u8>>) {
        let value = new_value.into();

        assert!(
            value.len() == Self::STORAGE_SLOT_BYTES,
            "A storage slot is {} bytes, and this one is {}",
            Self::STORAGE_SLOT_BYTES,
            value.len()
        );

        let slot = self.storage.get_mut(index).expect("Index out of bounds");

        *slot = value;
        self.spend_info = OnceLock::new();
    }

    /// Returns the arguments the program was created with.
    #[must_use]
    pub fn get_arguments(&self) -> &Arguments {
        &self.arguments
    }

    /// The number of storage slots.
    #[must_use]
    pub fn get_storage_len(&self) -> usize {
        self.storage.len()
    }

    /// The storage slots, each [`Program::STORAGE_SLOT_BYTES`] long.
    #[must_use]
    pub fn get_storage(&self) -> &[Vec<u8>] {
        &self.storage
    }

    /// The storage slot at `index`.
    ///
    /// # Panics
    /// Panics if the `index` is out of bounds for the initialized storage.
    #[must_use]
    pub fn get_storage_at(&self, index: usize) -> Vec<u8> {
        self.storage[index].clone()
    }

    /// The program's Commitment Merkle Root.
    ///
    /// # Panics
    /// Panics if the `SimplicityHL` compilation fails.
    #[must_use]
    pub fn get_cmr(&self) -> [u8; 32] {
        self.cmr().unwrap_or_else(|error| panic!("{error}")).to_byte_array()
    }

    /// The names and types of the program's `param::` arguments.
    ///
    /// # Errors
    /// Returns a `ProgramError` if compilation fails or generating ABI metadata fails.
    pub fn get_argument_types(&self) -> Result<Parameters, ProgramError> {
        let abi_meta = self
            .load()?
            .generate_abi_meta()
            .map_err(ProgramError::ProgramGenAbiMeta)?;

        Ok(abi_meta.param_types)
    }

    /// The names and types of the program's `witness::` fields.
    ///
    /// # Errors
    /// Returns a `ProgramError` if compilation fails.
    pub fn get_witness_types(&self) -> Result<WitnessTypes, ProgramError> {
        Ok(self.load()?.witness_types().shallow_clone())
    }

    /// Compiles the program, or returns the cached result of an earlier compilation.
    ///
    /// # Errors
    /// Returns `ProgramError::Compilation` if the source doesn't compile with these arguments.
    pub fn load(&self) -> Result<&CompiledProgram, ProgramError> {
        Ok(&self.load_with_cmr()?.0)
    }

    /// The program's Taproot address on `network`, unconfidential on Elements.
    ///
    /// # Panics
    /// Panics if the program doesn't compile.
    #[must_use]
    pub fn get_tr_address(&self, network: &T::Network) -> T::Address {
        let spend_info = self.taproot_spend_info().unwrap_or_else(|error| panic!("{error}"));

        T::tr_address(spend_info, network)
    }

    /// The script of the program's address on `network`, which locks the outputs the program
    /// controls.
    ///
    /// # Panics
    /// Panics if the program doesn't compile.
    #[must_use]
    pub fn get_script_pubkey(&self, network: &T::Network) -> T::Script {
        self.get_tr_address(network).script_pubkey()
    }

    /// The SHA-256 hash of [`Program::get_script_pubkey`], as Esplora's `scripthash` endpoints
    /// and the `jet::output_script_hash` family use.
    ///
    /// # Panics
    /// Panics if the program doesn't compile.
    #[must_use]
    pub fn get_script_hash(&self, network: &T::Network) -> [u8; 32] {
        hash_script(self.get_script_pubkey(network).as_bytes())
    }

    /// The tapleaf hash of the program's leaf. Storage doesn't affect this hash.
    ///
    /// # Panics
    /// Panics if the `SimplicityHL` compilation fails.
    #[must_use]
    pub fn get_tapleaf_hash(&self) -> [u8; 32] {
        T::tapleaf_hash(self.cmr().unwrap_or_else(|error| panic!("{error}")))
    }

    fn cmr(&self) -> Result<Cmr, ProgramError> {
        Ok(self.load_with_cmr()?.1)
    }

    fn taproot_leaf_depths(total_leaves: usize) -> Vec<usize> {
        assert!(total_leaves > 0, "Taproot tree must contain at least one leaf");

        let extra = total_leaves - 1;
        let mut depths = Vec::with_capacity(total_leaves);

        depths.push(extra);
        depths.extend((1..=extra).rev());

        depths
    }

    /// Satisfies the program with `witness` and prunes it by running it in `env`.
    fn prune(
        &self,
        witness: &WitnessValues,
        input_index: usize,
        env: &impl JetEnvironment,
    ) -> Result<Arc<RedeemNode>, ProgramError> {
        let satisfied = self
            .load()?
            .satisfy(witness.clone())
            .map_err(ProgramError::WitnessSatisfaction)?;

        // The signer runs a program several times; output is buffered
        // so only the last run's logs are emitted to stderr.
        let mut tracker = ProgramLogger::make_tracker(
            input_index,
            satisfied.debug_symbols(),
            T::jet_hinter(),
            GlobalConfig::get_log_level(),
        );

        let pruned = satisfied.redeem().prune_with_tracker(env, &mut tracker)?;

        if GlobalConfig::is_max_verbose() {
            ProgramLogger::buffer_cost_log(input_index, &pruned);
        }

        Ok(pruned)
    }

    /// The spend data of the program's Taproot tree, built once and cached.
    fn taproot_spend_info(&self) -> Result<&T::TaprootSpendInfo, ProgramError> {
        if let Some(spend_info) = self.spend_info.get() {
            return Ok(spend_info);
        }

        let depths = Self::taproot_leaf_depths(1 + self.storage.len());
        let hidden: Vec<([u8; 32], usize)> = self
            .storage
            .iter()
            .zip(depths.iter().skip(1))
            .map(|(slot, depth)| (tap_data_hash(slot).to_byte_array(), *depth))
            .collect();

        let spend_info = T::taproot_spend_info(self.pub_key, self.cmr()?, depths[0], &hidden);

        Ok(self.spend_info.get_or_init(|| spend_info))
    }

    /// The witness stack of a spend with `pruned`, fitted to its budget.
    fn witness_stack(&self, pruned: &RedeemNode) -> Result<Vec<Vec<u8>>, ProgramError> {
        let (simplicity_program_bytes, simplicity_witness_bytes) = pruned.to_vec_with_witness();
        let mut stack = self.stack(simplicity_witness_bytes, simplicity_program_bytes)?;

        fit_budget::<T>(pruned.bounds().cost, &mut stack)?;

        Ok(stack)
    }

    /// `[witness, program, cmr, control_block]`, without padding. Pruning keeps the CMR, so the
    /// stack takes the unpruned program's.
    fn stack(
        &self,
        simplicity_witness_bytes: Vec<u8>,
        simplicity_program_bytes: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, ProgramError> {
        let cmr = self.cmr()?;

        Ok(vec![
            simplicity_witness_bytes,
            simplicity_program_bytes,
            cmr.as_ref().to_vec(),
            T::control_block(self.taproot_spend_info()?, cmr),
        ])
    }

    fn load_with_cmr(&self) -> Result<&(CompiledProgram, Cmr), ProgramError> {
        // Check cache first
        if let Some(loaded) = self.compiled.get() {
            return Ok(loaded);
        }

        let compiled = CompiledProgram::new_with_unstable(
            Arc::clone(&self.source),
            &UnstableFeatures::all(),
            self.arguments.clone(),
            self.include_debug_symbols
                .unwrap_or_else(GlobalConfig::get_include_debug_symbols),
            T::jet_hinter(),
        )
        .map_err(ProgramError::Compilation)?;
        let cmr = compiled.commit().cmr();

        // Update the cache
        Ok(self.compiled.get_or_init(|| (compiled, cmr)))
    }

    fn check_storage_capacity(capacity: usize) {
        assert!(
            capacity <= Self::MAX_STORAGE_SLOTS,
            "A program holds at most {} storage slots, and this one asks for {capacity}",
            Self::MAX_STORAGE_SLOTS
        );
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::Arguments;

    use crate::elements::Program;

    // simplicityhl/examples/cat.simf
    const DUMMY_PROGRAM: &str = r"
        fn main() {
            let ab: u16 = <(u8, u8)>::into((0x10, 0x01));
            let c: u16 = 0x1001;
            assert!(jet::eq_16(ab, c));
            let ab: u8 = <(u4, u4)>::into((0b1011, 0b1101));
            let c: u8 = 0b10111101;
            assert!(jet::eq_8(ab, c));
        }
    ";

    fn stateful(slots: usize) -> Program {
        Program::new(DUMMY_PROGRAM, Arguments::default()).with_storage_capacity(slots)
    }

    fn dummy_program() -> Program {
        Program::new(DUMMY_PROGRAM, Arguments::default())
    }

    #[test]
    fn storage_slot_accepts_32_bytes() {
        let mut program = stateful(1);

        program.set_storage_at(0, vec![0x11; Program::STORAGE_SLOT_BYTES]);

        assert_eq!(program.get_storage_at(0), vec![0x11; Program::STORAGE_SLOT_BYTES]);
    }

    #[test]
    #[should_panic(expected = "A storage slot is 32 bytes, and this one is 1")]
    fn storage_slot_rejects_a_short_value() {
        stateful(1).set_storage_at(0, vec![0x11]);
    }

    #[test]
    #[should_panic(expected = "A storage slot is 32 bytes, and this one is 33")]
    fn storage_slot_rejects_a_long_value() {
        stateful(1).set_storage_at(0, vec![0x11; 33]);
    }

    #[test]
    fn program_is_compiled_once() {
        let program = dummy_program();

        let first = program.load().expect("the dummy program compiles");
        let second = program.load().expect("the dummy program compiles");

        assert!(std::ptr::eq(first, second), "the program was compiled twice");
    }

    #[test]
    fn debug_symbols_change_the_cmr() {
        let plain = dummy_program();
        let plain_cmr = plain.get_cmr();

        let debug = dummy_program().with_debug_symbols(true);
        let debug_cmr = debug.get_cmr();

        assert_ne!(plain_cmr, debug_cmr, "the build mode did not reach the compiler");
    }

    #[test]
    #[should_panic(expected = "A program holds at most 128 storage slots, and this one asks for 129")]
    fn too_many_storage_slots_panic() {
        let _ = stateful(Program::MAX_STORAGE_SLOTS + 1);
    }

    #[test]
    fn taproot_leaf_depths_are_left_folded() {
        assert_eq!(Program::taproot_leaf_depths(1), vec![0]);
        assert_eq!(Program::taproot_leaf_depths(2), vec![1, 1]);
        assert_eq!(Program::taproot_leaf_depths(3), vec![2, 2, 1]);
        assert_eq!(Program::taproot_leaf_depths(4), vec![3, 3, 2, 1]);
        assert_eq!(Program::taproot_leaf_depths(5), vec![4, 4, 3, 2, 1]);
    }
}
