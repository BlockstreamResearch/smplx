use smplx_sdk::target::Elements;

/// A [`RegularMode`](crate::context::RegularMode) on Elements.
pub type RegularMode = crate::context::RegularMode<Elements>;
/// A [`FuzzMode`](crate::context::FuzzMode) on Elements.
pub type FuzzMode = crate::context::FuzzMode<Elements>;
/// A [`UnitMode`](crate::context::UnitMode) on Elements.
pub type UnitMode = crate::context::UnitMode<Elements>;
/// A [`TestContext`](crate::context::TestContext), in the Elements [`RegularMode`] by default.
pub type TestContext<M = RegularMode> = crate::context::TestContext<M>;

/// A [`Scenario`](crate::fuzz::Scenario) on Elements.
pub type Scenario = crate::fuzz::Scenario<Elements>;
/// A [`FuzzCase`](crate::fuzz::FuzzCase) on Elements.
pub type FuzzCase<'a> = crate::fuzz::FuzzCase<'a, Elements>;
/// A [`FuzzProgram`](crate::fuzz::FuzzProgram) on Elements.
pub type FuzzProgram<'a, P> = crate::fuzz::FuzzProgram<'a, Elements, P>;
/// A [`Mutation`](crate::fuzz::Mutation) on Elements.
pub type Mutation = crate::fuzz::Mutation<Elements>;
/// A [`SimplexFuzzEngine`](crate::fuzz::SimplexFuzzEngine) on Elements.
pub type SimplexFuzzEngine = crate::fuzz::SimplexFuzzEngine<Elements>;
