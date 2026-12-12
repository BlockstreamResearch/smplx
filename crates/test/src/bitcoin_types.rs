use smplx_sdk::target::Bitcoin;

pub type RegularMode = crate::context::RegularMode<Bitcoin>;
pub type FuzzMode = crate::context::FuzzMode<Bitcoin>;
pub type UnitMode = crate::context::UnitMode<Bitcoin>;
pub type TestContext<M = RegularMode> = crate::context::TestContext<M>;

pub type Scenario = crate::fuzz::Scenario<Bitcoin>;
pub type FuzzCase<'a> = crate::fuzz::FuzzCase<'a, Bitcoin>;
pub type FuzzProgram<'a, P> = crate::fuzz::FuzzProgram<'a, Bitcoin, P>;
pub type Mutation = crate::fuzz::Mutation<Bitcoin>;
pub type SimplexFuzzEngine = crate::fuzz::SimplexFuzzEngine<Bitcoin>;
