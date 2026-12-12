use smplx_sdk::target::Bitcoin;

pub type RegularMode = crate::context::RegularMode<Bitcoin>;
pub type UnitMode = crate::context::UnitMode<Bitcoin>;
pub type TestContext<M = RegularMode> = crate::context::TestContext<M>;
