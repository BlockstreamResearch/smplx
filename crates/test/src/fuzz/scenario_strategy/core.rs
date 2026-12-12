use crate::fuzz::mutations::Mutation;
use crate::fuzz::program_strategy::FuzzProgramValues;
use crate::fuzz::target::FuzzTarget;

/// The values of one case.
#[derive(Clone, Debug)]
pub(crate) struct CaseValues<T: FuzzTarget> {
    pub(crate) programs: Vec<FuzzProgramValues>,
    pub(crate) change: CaseChange<T>,
}

/// What a case changes besides program values.
#[derive(Clone, Debug)]
pub(crate) enum CaseChange<T: FuzzTarget> {
    None,
    Violation(u64),
    Mutations(Vec<Mutation<T>>),
}

impl<T: FuzzTarget> CaseChange<T> {
    pub(crate) fn violation(&self) -> Option<u64> {
        match self {
            Self::Violation(pick) => Some(*pick),
            Self::None | Self::Mutations(_) => None,
        }
    }

    pub(crate) fn mutations(&self) -> &[Mutation<T>] {
        match self {
            Self::Mutations(mutations) => mutations,
            Self::None | Self::Violation(_) => &[],
        }
    }
}
