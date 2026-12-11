use crate::target::Target;

/// A target environment in which every signature check passes.
///
/// A signature check either aborts the program or doesn't return anything, so passing every check keeps
/// the branches the spend takes. Used to measure a spend, never to sign one.
pub struct UnverifiedEnv<'env, T: Target>(pub(super) &'env T::Env);

impl<'env, T: Target> UnverifiedEnv<'env, T> {
    /// Wraps `env` with every signature check passing.
    #[must_use]
    pub fn new(env: &'env T::Env) -> Self {
        Self(env)
    }
}
