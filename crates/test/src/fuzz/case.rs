use smplx_sdk::program::Program;
use smplx_sdk::transaction::{FinalTransaction, LockTimeTrait, PartialInputTrait, PartialOutputTrait};
use smplx_sdk::wallet::Wallet;

use crate::fuzz::mutations::{Mutation, UtxoMap};
use crate::fuzz::program::{FuzzProgram, FuzzProgramTrait};
use crate::fuzz::scenario::Scenario;
use crate::fuzz::target::FuzzTarget;

/// What a spec expects to happen to a case's spend.
///
/// The spend is accepted when every program input of the transaction accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Expect {
    /// Every program input must accept. A rejection is a liveness finding.
    Accept,
    /// Some program input must reject. Acceptance is an unsoundness finding.
    Reject,
    /// Either outcome is fine. A run where the spec returns this for every case fails.
    Any,
}

/// Locktimes below this are block heights, the rest are UNIX times.
const LOCK_TIME_THRESHOLD: u32 = 500_000_000;

/// Read-only view of one fuzz case, given to bindings while it is built and to the spec before it executes.
///
/// The transaction getters return what the program's jets read, so a spec can compute the
/// contract's expected decision the way the contract does. The exception is an Elements output
/// with a blinding key: `output_asset` and `output_amount` return its explicit values, while the
/// jets see commitments.
pub struct FuzzCase<'a, T: FuzzTarget> {
    scenario: &'a Scenario<T>,
    programs: &'a [Program<T>],
    transaction: &'a FinalTransaction<T>,
    mutations: &'a [Mutation<T>],
    map: UtxoMap,
    wallet: &'a Wallet<T>,
}

impl<'a, T: FuzzTarget> FuzzCase<'a, T> {
    pub(crate) fn new(
        scenario: &'a Scenario<T>,
        programs: &'a [Program<T>],
        transaction: &'a FinalTransaction<T>,
        mutations: &'a [Mutation<T>],
        wallet: &'a Wallet<T>,
    ) -> Self {
        Self {
            scenario,
            programs,
            transaction,
            mutations,
            map: scenario.utxo_map(mutations),
            wallet,
        }
    }

    /// # Panics
    /// Panics when no program is named `name`, it is not a `P`, or a binding reads it before it is built.
    pub fn program<P: FuzzProgramTrait<T>>(&self, name: &str) -> FuzzProgram<'_, T, P> {
        let (index, program_scenario) = self.scenario.program_scenario::<P>(name);
        let program = self
            .programs
            .get(index)
            .unwrap_or_else(|| panic!("`{name}` is not built yet, only programs added before a binding can be read"));

        FuzzProgram::new(
            program_scenario,
            program,
            program_scenario.witness_in(self.transaction, &self.map),
            &self.map,
            self.wallet.get_network(),
        )
    }

    /// The transaction with the mutations applied and every program placed, before signing.
    pub fn transaction(&self) -> &FinalTransaction<T> {
        self.transaction
    }

    /// What the case changed in the assembled transaction.
    pub fn mutations(&self) -> &[Mutation<T>] {
        self.mutations
    }

    /// Where input `old_index` of the assembled transaction sits after the mutations.
    ///
    /// # Panics
    /// Panics when the assembled transaction has no input `old_index`.
    pub fn input_index(&self, old_index: usize) -> usize {
        self.map.new_input_position(old_index)
    }

    /// Where output `old_index` of the assembled transaction sits after the mutations.
    ///
    /// # Panics
    /// Panics when the assembled transaction has no output `old_index`.
    pub fn output_index(&self, old_index: usize) -> usize {
        self.map.new_output_position(old_index)
    }

    /// The SHA-256 hash of the script that input `index` spends.
    ///
    /// # Panics
    /// Panics when the transaction has no input `index`.
    pub fn input_script_hash(&self, index: usize) -> [u8; 32] {
        self.transaction.inputs()[index].partial_input.script_hash()
    }

    /// The amount of input `index`, explicit or unblinded.
    ///
    /// # Panics
    /// Panics when the transaction has no input `index` or it is confidential without secrets.
    pub fn input_amount(&self, index: usize) -> u64 {
        self.transaction.inputs()[index]
            .partial_input
            .amount()
            .expect("the input is confidential without unblinding secrets")
    }

    /// The sequence input `index` is signed with: its own, or the transaction's.
    ///
    /// # Panics
    /// Panics when the transaction has no input `index`.
    pub fn input_sequence(&self, index: usize) -> T::Sequence {
        self.transaction.inputs()[index]
            .partial_input
            .sequence()
            .unwrap_or(self.transaction.sequence())
    }

    /// The SHA-256 hash of the script of output `index`.
    ///
    /// # Panics
    /// Panics when the transaction has no output `index`.
    pub fn output_script_hash(&self, index: usize) -> [u8; 32] {
        self.transaction.outputs()[index].script_hash()
    }

    /// The amount of output `index`.
    ///
    /// # Panics
    /// Panics when the transaction has no output `index`.
    pub fn output_amount(&self, index: usize) -> u64 {
        self.transaction.outputs()[index].amount()
    }

    /// The lock height the jets read: zero when every input sequence is final or the locktime is a time.
    pub fn lock_height(&self) -> u32 {
        self.read_lock(|locktime| locktime < LOCK_TIME_THRESHOLD)
    }

    /// The lock time the jets read: zero when every input sequence is final or the locktime is a height.
    pub fn lock_time(&self) -> u32 {
        self.read_lock(|locktime| locktime >= LOCK_TIME_THRESHOLD)
    }

    /// The network the case is built for.
    pub fn network(&self) -> &T::Network {
        self.wallet.get_network()
    }

    /// The wallet that signs the transaction.
    pub fn wallet(&self) -> &Wallet<T> {
        self.wallet
    }

    /// The name of the program spending input `index`, `None` for a fixed or added input.
    pub(crate) fn spending_program(&self, index: usize) -> Option<&'a str> {
        self.scenario
            .program_scenario_by_input(index, &self.map)
            .map(|program_scenario| program_scenario.name())
    }

    /// Every output the lock check protects, with the name of the program it is locked to.
    pub(crate) fn locked_outputs(&self) -> Vec<(usize, &'a str)> {
        self.scenario.locked_outputs(&self.map)
    }

    /// Each program with its bound values, then the mutations.
    pub(crate) fn describe(&self) -> String {
        let mut description = self.scenario.describe(self.programs, self.transaction, &self.map);

        if !self.mutations.is_empty() {
            let mutations = self.mutations.iter().map(ToString::to_string).collect::<Vec<_>>();
            description += &format!("; mutations: {}", mutations.join(", "));
        }

        description
    }

    fn read_lock(&self, of_kind: impl Fn(u32) -> bool) -> u32 {
        let locktime = self.transaction.locktime().to_consensus_u32();
        let is_final = (0..self.transaction.n_inputs()).all(|index| self.input_sequence(index) == T::FINAL_SEQUENCE);

        if !is_final && of_kind(locktime) { locktime } else { 0 }
    }
}
