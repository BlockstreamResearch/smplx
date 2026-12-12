use smplx_sdk::target::Elements;

pub type RegularMode = crate::context::RegularMode<Elements>;
pub type FuzzMode = crate::context::FuzzMode<Elements>;
pub type UnitMode = crate::context::UnitMode<Elements>;
pub type TestContext<M = RegularMode> = crate::context::TestContext<M>;
