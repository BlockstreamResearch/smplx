use smplx_sdk::target::Bitcoin;

/// A [`RegularMode`](crate::context::RegularMode) on Bitcoin.
pub type RegularMode = crate::context::RegularMode<Bitcoin>;
/// A [`FuzzMode`](crate::context::FuzzMode) on Bitcoin.
pub type FuzzMode = crate::context::FuzzMode<Bitcoin>;
/// A [`UnitMode`](crate::context::UnitMode) on Bitcoin.
pub type UnitMode = crate::context::UnitMode<Bitcoin>;
/// A [`TestContext`](crate::context::TestContext), in the Bitcoin [`RegularMode`] by default.
pub type TestContext<M = RegularMode> = crate::context::TestContext<M>;

/// A [`Scenario`](crate::fuzz::Scenario) on Bitcoin.
pub type Scenario = crate::fuzz::Scenario<Bitcoin>;
/// A [`FuzzCase`](crate::fuzz::FuzzCase) on Bitcoin.
pub type FuzzCase<'a> = crate::fuzz::FuzzCase<'a, Bitcoin>;
/// A [`FuzzProgram`](crate::fuzz::FuzzProgram) on Bitcoin.
pub type FuzzProgram<'a, P> = crate::fuzz::FuzzProgram<'a, Bitcoin, P>;
/// A [`Mutation`](crate::fuzz::Mutation) on Bitcoin.
pub type Mutation = crate::fuzz::Mutation<Bitcoin>;
/// A [`SimplexFuzzEngine`](crate::fuzz::SimplexFuzzEngine) on Bitcoin.
pub type SimplexFuzzEngine = crate::fuzz::SimplexFuzzEngine<Bitcoin>;
