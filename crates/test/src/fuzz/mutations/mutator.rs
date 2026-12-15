use proptest::test_runner::{RngAlgorithm, TestRng};

use rand::RngExt;

use smplx_sdk::transaction::{DraftTransaction, LockTimeTrait, PartialOutputTrait, SequenceTrait};

use crate::execution::SetupError;
use crate::fuzz::mutations::{DrawContext, Mutation, MutationTrait, Mutations, TargetDraw, UtxoMap};
use crate::fuzz::program_scenario::FuzzProgramScenario;
use crate::fuzz::program_strategy::Word;
use crate::fuzz::target::FuzzTarget;

const MUTATIONS_MAX: usize = 3;
const BOUNDARY_PERCENT: u32 = 50;
const LITERAL_PERCENT: u32 = 20;
/// Sequences that are final or enable the locktime: `MAX`, `ENABLE_LOCKTIME_NO_RBF`, `ENABLE_RBF_NO_LOCKTIME` and zero.
const SPECIAL_SEQUENCES: [u32; 4] = [0xffff_ffff, 0xffff_fffe, 0xffff_fffd, 0];

type GenericDraw<T> = fn(&Mutator<T>, &DraftTransaction<T>, &UtxoMap, &mut TestRng) -> Option<Mutation<T>>;

/// A draw of one mutation kind, which finds nothing only when the kind doesn't apply, whatever the randomness.
enum Draw<T: FuzzTarget> {
    Generic(GenericDraw<T>),
    Target(TargetDraw<T, T::SpecificMutation>),
}

/// Draws the mutations of a case.
#[derive(Clone, Debug)]
pub(crate) struct Mutator<T: FuzzTarget> {
    mutations: Mutations,
    transaction: DraftTransaction<T>,
    /// Outputs mutated by default: those programs "lock" and the fee outputs.
    target_outputs: Vec<usize>,
    /// Inputs mutated by default: those programs "spend".
    target_inputs: Vec<usize>,
    /// Program literals that fit a `u64`.
    literals: Vec<u64>,
    /// The template's locktime.
    locktime: u32,
}

impl<T: FuzzTarget> Mutator<T> {
    /// # Errors
    /// Returns a [`SetupError`] when `transaction` is not a balanced transaction of explicit or unblinded UTXOs,
    /// can't be extracted, or no enabled mutation is applied.
    pub(crate) fn new(
        mutations: Mutations,
        transaction: &DraftTransaction<T>,
        program_scenarios: &[FuzzProgramScenario<T>],
    ) -> Result<Self, SetupError> {
        // An input of unknown amount fails the balance check too
        if transaction.is_balanced() != Ok(true) {
            return Err(SetupError::Transaction(
                "mutations need a balanced transaction of explicit or unblinded UTXOs".to_string(),
            ));
        }

        let mutator = Self {
            mutations,
            transaction: transaction.clone(),
            target_outputs: Self::find_target_outputs(transaction, program_scenarios),
            target_inputs: Self::find_target_inputs(transaction, program_scenarios),
            literals: Self::literals(program_scenarios),
            locktime: Self::locktime(transaction)?,
        };

        if !mutator.applies(transaction) {
            return Err(SetupError::Transaction(
                "no mutation applies to the transaction, e.g. transferring value needs two outputs of the same asset"
                    .to_string(),
            ));
        }

        Ok(mutator)
    }

    /// Draws one to `MUTATIONS_MAX` mutations and the transaction they make.
    pub(crate) fn generate(&self, rng: &mut TestRng) -> (Vec<Mutation<T>>, DraftTransaction<T>) {
        let mut transaction = self.transaction.clone();
        let mut map = UtxoMap::new(&transaction, &[]);
        let mut mutations = Vec::new();

        for _ in 0..rng.random_range(1..=MUTATIONS_MAX) {
            let Some(mutation) = self.draw(&transaction, &map, rng) else {
                break;
            };

            mutation
                .apply(&mut transaction)
                .expect("a drawn mutation fits the transaction it was drawn from");
            map.follow(&mutation);
            mutations.push(mutation);
        }

        (mutations, transaction)
    }

    /// Outputs the mutations target.
    pub(super) fn targeted_outputs(&self, transaction: &DraftTransaction<T>, map: &UtxoMap) -> Vec<usize> {
        (0..transaction.n_outputs())
            .filter(|position| self.targets_output(*position, map))
            .collect()
    }

    /// Targeted outputs with something to pay.
    pub(super) fn funded_outputs(&self, transaction: &DraftTransaction<T>, map: &UtxoMap) -> Vec<usize> {
        self.targeted_outputs(transaction, map)
            .into_iter()
            .filter(|position| transaction.outputs()[*position].amount() > 0)
            .collect()
    }

    /// Boundaries (1, all, all but 1), program literals, or a random part of `available`.
    pub(super) fn draw_amount(&self, available: u64, rng: &mut TestRng) -> u64 {
        let roll = rng.random_range(0..100);
        let literals: Vec<u64> = self
            .literals
            .iter()
            .copied()
            .filter(|amount| (1..=available).contains(amount))
            .collect();

        if roll < BOUNDARY_PERCENT {
            let boundaries: Vec<u64> = [1, available, available - 1]
                .into_iter()
                .filter(|amount| *amount > 0)
                .collect();

            boundaries[rng.random_range(0..boundaries.len())]
        } else if roll < BOUNDARY_PERCENT + LITERAL_PERCENT && !literals.is_empty() {
            literals[rng.random_range(0..literals.len())]
        } else {
            rng.random_range(1..=available)
        }
    }

    /// Whether an enabled kind applies to `transaction`, i.e. one of its draws finds a mutation.
    fn applies(&self, transaction: &DraftTransaction<T>) -> bool {
        let map = UtxoMap::new(transaction, &[]);
        let mut rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);

        self.draws()
            .into_iter()
            .any(|draw| self.run(&draw, transaction, &map, &mut rng).is_some())
    }

    /// A mutation of a random enabled kind that applies to `transaction`.
    fn draw(&self, transaction: &DraftTransaction<T>, map: &UtxoMap, rng: &mut TestRng) -> Option<Mutation<T>> {
        let mut draws = self.draws();

        while !draws.is_empty() {
            let specific_draw = draws.swap_remove(rng.random_range(0..draws.len()));

            if let Some(mutation) = self.run(&specific_draw, transaction, map, rng) {
                return Some(mutation);
            }
        }

        None
    }

    /// The draws of the enabled kinds, the target's included.
    fn draws(&self) -> Vec<Draw<T>> {
        let mut draws: Vec<GenericDraw<T>> = Vec::new();

        if self.mutations.amounts {
            draws.push(Self::draw_transfer);
        }

        if self.mutations.timelocks {
            draws.push(Self::draw_locktime);
            draws.push(Self::draw_sequence);
        }

        if self.mutations.layout {
            draws.push(Self::draw_add_output);
            draws.push(Self::draw_swap_inputs);
            draws.push(Self::draw_swap_outputs);
        }

        draws
            .into_iter()
            .map(Draw::Generic)
            .chain(
                T::SpecificMutation::draws(&self.mutations)
                    .into_iter()
                    .map(Draw::Target),
            )
            .collect()
    }

    /// Runs `draw` on `transaction`.
    fn run(
        &self,
        draw: &Draw<T>,
        transaction: &DraftTransaction<T>,
        map: &UtxoMap,
        rng: &mut TestRng,
    ) -> Option<Mutation<T>> {
        match draw {
            Draw::Generic(draw) => draw(self, transaction, map, rng),
            Draw::Target(draw) => draw(&DrawContext::new(self, transaction, map), rng).map(Mutation::Target),
        }
    }

    fn draw_transfer(
        &self,
        transaction: &DraftTransaction<T>,
        map: &UtxoMap,
        rng: &mut TestRng,
    ) -> Option<Mutation<T>> {
        let transfers = self.transfers(transaction, map);

        if transfers.is_empty() {
            return None;
        }

        let (from, to) = transfers[rng.random_range(0..transfers.len())];
        let amount = self.draw_amount(Self::spendable(&transaction.outputs()[from]), rng);

        Some(Mutation::TransferValue { from, to, amount })
    }

    /// The template's locktime or a program literal, or +- 1.
    fn draw_locktime(&self, _: &DraftTransaction<T>, _: &UtxoMap, rng: &mut TestRng) -> Option<Mutation<T>> {
        let bases: Vec<u32> = std::iter::once(self.locktime)
            .chain(self.literals.iter().filter_map(|literal| u32::try_from(*literal).ok()))
            .collect();
        let base = bases[rng.random_range(0..bases.len())];

        let locktime = match rng.random_range(0..4) {
            0 => 0,
            1 => base.saturating_sub(1),
            2 => base.saturating_add(1),
            _ => base,
        };

        Some(Mutation::SetLocktime(T::LockTime::from_consensus(locktime)))
    }

    /// A final or locktime-enabling sequence, or a relative height from a program literal, or +- 1.
    fn draw_sequence(
        &self,
        transaction: &DraftTransaction<T>,
        map: &UtxoMap,
        rng: &mut TestRng,
    ) -> Option<Mutation<T>> {
        let inputs: Vec<usize> = (0..transaction.n_inputs())
            .filter(|position| self.targets_input(*position, map))
            .collect();

        if inputs.is_empty() {
            return None;
        }

        let input = inputs[rng.random_range(0..inputs.len())];
        let mut sequences = SPECIAL_SEQUENCES.to_vec();

        for literal in self.literals.iter().filter_map(|literal| u16::try_from(*literal).ok()) {
            sequences.extend([literal.saturating_sub(1), literal, literal.saturating_add(1)].map(u32::from));
        }

        let sequence = T::Sequence::from_consensus(sequences[rng.random_range(0..sequences.len())]);

        Some(Mutation::SetSequence { input, sequence })
    }

    /// Takes part of a targeted output for an attacker output.
    fn draw_add_output(
        &self,
        transaction: &DraftTransaction<T>,
        map: &UtxoMap,
        rng: &mut TestRng,
    ) -> Option<Mutation<T>> {
        let sources: Vec<usize> = self
            .funded_outputs(transaction, map)
            .into_iter()
            .filter(|position| Self::spendable(&transaction.outputs()[*position]) > 0)
            .collect();

        if sources.is_empty() {
            return None;
        }

        let from = sources[rng.random_range(0..sources.len())];
        let amount = self.draw_amount(Self::spendable(&transaction.outputs()[from]), rng);

        Some(Mutation::AddOutput { from, amount })
    }

    fn draw_swap_inputs(
        &self,
        transaction: &DraftTransaction<T>,
        map: &UtxoMap,
        rng: &mut TestRng,
    ) -> Option<Mutation<T>> {
        let (first, second) = Self::draw_pair(
            transaction.n_inputs(),
            |position| self.targets_input(position, map),
            rng,
        )?;

        Some(Mutation::SwapInputs(first, second))
    }

    fn draw_swap_outputs(
        &self,
        transaction: &DraftTransaction<T>,
        map: &UtxoMap,
        rng: &mut TestRng,
    ) -> Option<Mutation<T>> {
        let (first, second) = Self::draw_pair(
            transaction.n_outputs(),
            |position| self.targets_output(position, map),
            rng,
        )?;

        Some(Mutation::SwapOutputs(first, second))
    }

    /// Two of `count` positions, at least one of them targeted.
    fn draw_pair(count: usize, targeted: impl Fn(usize) -> bool, rng: &mut TestRng) -> Option<(usize, usize)> {
        let pairs: Vec<(usize, usize)> = (0..count)
            .flat_map(|first| (first + 1..count).map(move |second| (first, second)))
            .filter(|&(first, second)| targeted(first) || targeted(second))
            .collect();

        (!pairs.is_empty()).then(|| pairs[rng.random_range(0..pairs.len())])
    }

    /// Target output pairs value can be transferred between, e.g. of the same asset, with a spendable amount.
    fn transfers(&self, transaction: &DraftTransaction<T>, map: &UtxoMap) -> Vec<(usize, usize)> {
        let outputs = transaction.outputs();

        (0..outputs.len())
            .flat_map(|from| (0..outputs.len()).map(move |to| (from, to)))
            .filter(|&(from, to)| {
                from != to
                    && outputs[from].asset() == outputs[to].asset()
                    && Self::spendable(&outputs[from]) > 0
                    && (self.targets_output(from, map) || self.targets_output(to, map))
            })
            .collect()
    }

    fn targets_output(&self, position: usize, map: &UtxoMap) -> bool {
        self.mutations.everywhere
            || map
                .old_output_index(position)
                .is_some_and(|template| self.target_outputs.contains(&template))
    }

    fn targets_input(&self, position: usize, map: &UtxoMap) -> bool {
        self.mutations.everywhere
            || map
                .old_input_index(position)
                .is_some_and(|template| self.target_inputs.contains(&template))
    }

    /// Outputs a program locks and the fee outputs.
    fn find_target_outputs(
        transaction: &DraftTransaction<T>,
        program_scenarios: &[FuzzProgramScenario<T>],
    ) -> Vec<usize> {
        (0..transaction.n_outputs())
            .filter(|index| {
                transaction.outputs()[*index].is_fee()
                    || program_scenarios
                        .iter()
                        .any(|program_scenario| program_scenario.locks(*index))
            })
            .collect()
    }

    /// Inputs a program spends.
    fn find_target_inputs(
        transaction: &DraftTransaction<T>,
        program_scenarios: &[FuzzProgramScenario<T>],
    ) -> Vec<usize> {
        (0..transaction.n_inputs())
            .filter(|index| {
                program_scenarios
                    .iter()
                    .any(|program_scenario| program_scenario.spends(*index))
            })
            .collect()
    }

    /// Program literals that fit a `u64`.
    fn literals(program_scenarios: &[FuzzProgramScenario<T>]) -> Vec<u64> {
        program_scenarios
            .iter()
            .flat_map(FuzzProgramScenario::literals)
            .filter_map(|literal| Word::from(*literal).to_u64())
            .collect()
    }

    /// The template's locktime, checking that the template can be extracted.
    fn locktime(transaction: &DraftTransaction<T>) -> Result<u32, SetupError> {
        transaction
            .extract_pst()
            .map_err(|error| SetupError::Transaction(error.to_string()))?;

        Ok(transaction.locktime().to_consensus_u32())
    }

    /// What can be taken from `output` and still leave a valid output.
    fn spendable(output: &T::PartialOutput) -> u64 {
        output.amount().saturating_sub(output.min_amount())
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::elements::confidential::{AssetBlindingFactor, ValueBlindingFactor};
    use simplicityhl::elements::{AssetId, OutPoint, Script, TxOut, TxOutSecrets};

    use proptest::test_runner::RngAlgorithm;

    use smplx_sdk::elements::{
        DraftTransaction, ElementsNetwork, IssuanceInput, PartialInput, PartialOutput, Signer, Utxo,
    };

    use crate::config::DEFAULT_TEST_MNEMONIC;

    use super::*;

    #[test]
    fn mutates_an_unblinded_input() {
        let asset = AssetId::default();
        let secrets = TxOutSecrets::new(asset, AssetBlindingFactor::zero(), 10, ValueBlindingFactor::zero());

        let mut transaction = DraftTransaction::new();
        transaction.add_input(
            PartialInput::new(Utxo {
                outpoint: OutPoint::default(),
                txout: TxOut::default(),
                secrets: Some(secrets),
            }),
            None,
        );
        transaction.add_output(PartialOutput::new(Script::new(), 10, asset));
        transaction.add_output(PartialOutput::default());

        assert!(Mutator::new(Mutations::default(), &transaction, &[]).is_ok());
    }

    #[test]
    fn blinded_outputs_are_never_emptied() {
        let asset = AssetId::default();
        let blinding_key =
            Signer::from_mnemonic(DEFAULT_TEST_MNEMONIC, ElementsNetwork::default_regtest()).get_ecdsa_public_key();

        let mut transaction = DraftTransaction::new();
        transaction.add_input(
            PartialInput::new(Utxo::explicit(OutPoint::default(), Script::new(), 1000, asset)),
            None,
        );
        transaction.add_output(PartialOutput::new(Script::new(), 500, asset).with_blinding_key(blinding_key));
        transaction.add_output(PartialOutput::new(Script::new(), 500, asset).with_blinding_key(blinding_key));

        let mutator = Mutator::new(Mutations::none().amounts().layout().everywhere(), &transaction, &[]).unwrap();
        let mut rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);

        for _ in 0..500 {
            let (_, mutated) = mutator.generate(&mut rng);

            assert!(
                mutated
                    .outputs()
                    .iter()
                    .all(|output| output.blinding_key.is_none() || output.amount > 0)
            );
        }
    }

    #[test]
    fn transaction_that_does_not_extract_is_a_setup_error() {
        let asset = AssetId::default();

        // Balanced, but an issuance of nothing can't be extracted
        let mut transaction = DraftTransaction::new();
        transaction.add_issuance_input(
            PartialInput::new(Utxo::explicit(OutPoint::default(), Script::new(), 10, asset)),
            IssuanceInput::new_issuance(0, 0, [0; 32]),
            None,
        );
        transaction.add_output(PartialOutput::new(Script::new(), 10, asset));

        assert!(matches!(
            Mutator::new(Mutations::default(), &transaction, &[]),
            Err(SetupError::Transaction(_))
        ));
    }
}
