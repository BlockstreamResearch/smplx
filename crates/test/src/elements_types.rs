use smplx_sdk::target::Elements;

pub type RegularMode = crate::context::RegularMode<Elements>;
pub type FuzzMode = crate::context::FuzzMode<Elements>;
pub type UnitMode = crate::context::UnitMode<Elements>;
pub type TestContext<M = RegularMode> = crate::context::TestContext<M>;

pub type Scenario = crate::fuzz::Scenario<Elements>;
pub type FuzzCase<'a> = crate::fuzz::FuzzCase<'a, Elements>;
pub type FuzzProgram<'a, P> = crate::fuzz::FuzzProgram<'a, Elements, P>;
pub type Mutation = crate::fuzz::Mutation<Elements>;
pub type SimplexFuzzEngine = crate::fuzz::SimplexFuzzEngine<Elements>;
