use simplicityhl::simplicity::ffi::CFrameItem;
use simplicityhl::simplicity::jet::JetEnvironment;

use crate::target::Target;

/// A target environment in which every signature check passes.
///
/// A signature check either aborts the program or doesn't return anything, so passing every check keeps
/// the branches the spend takes. Used to measure a spend, never to sign one.
pub struct UnverifiedEnv<'env, T: Target>(&'env T::Env);

impl<T: Target> JetEnvironment for UnverifiedEnv<'_, T> {
    type Jet = <T::Env as JetEnvironment>::Jet;
    type CJetEnvironment = <T::Env as JetEnvironment>::CJetEnvironment;

    fn c_jet_env(&self) -> &Self::CJetEnvironment {
        self.0.c_jet_env()
    }

    fn c_jet_ptr(jet: &Self::Jet) -> fn(&mut CFrameItem, CFrameItem, &Self::CJetEnvironment) -> bool {
        if T::is_signature_jet(jet) {
            Self::pass
        } else {
            T::Env::c_jet_ptr(jet)
        }
    }
}

impl<'env, T: Target> UnverifiedEnv<'env, T> {
    /// Wraps `env` with every signature check passing.
    #[must_use]
    pub fn new(env: &'env T::Env) -> Self {
        Self(env)
    }

    fn pass(_: &mut CFrameItem, _: CFrameItem, _: &<T::Env as JetEnvironment>::CJetEnvironment) -> bool {
        true
    }
}
