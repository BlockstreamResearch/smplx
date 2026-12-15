use proc_macro2::TokenStream;
use syn::parse::Parser;

use crate::TEST_ENV_NAME;

/// The name suffix of `#[simplex::test]` tests, or with `fuzz` or `unit`, of `#[simplex::fuzz]` or
/// `#[simplex::unit]` tests. `simplex test` selects tests by the suffix.
#[macro_export]
macro_rules! smplx_test_marker {
    () => {
        "_smplx_test"
    };
    (fuzz) => {
        "_smplx_fuzz"
    };
    (unit) => {
        "_smplx_unit"
    };
}

/// The name suffix of `#[simplex::test]` tests.
pub const SMPLX_TEST_MARKER: &str = smplx_test_marker!();
/// The name suffix of `#[simplex::fuzz]` tests.
pub const SMPLX_FUZZ_MARKER: &str = smplx_test_marker!(fuzz);
/// The name suffix of `#[simplex::unit]` tests.
pub const SMPLX_UNIT_MARKER: &str = smplx_test_marker!(unit);

type AttributeArgs = syn::punctuated::Punctuated<syn::Meta, syn::Token![,]>;

/// The expansion of `#[simplex::test]`, `#[simplex::fuzz]` and `#[simplex::unit]`: a Rust test that
/// builds the `TestContext` in the mode and passes the context to the function.
pub struct TestMacro {
    mode: TestMode,
    input: syn::ItemFn,
}

/// The mode a test runs in, one per attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestMode {
    /// `#[simplex::test]`, on a regtest or a configured network.
    Regular,
    /// `#[simplex::fuzz]`.
    Fuzz,
    /// `#[simplex::unit]`, without a network.
    Unit,
}

impl TestMacro {
    /// Takes the test function. The attribute takes no arguments yet, but malformed ones still
    /// fail to parse.
    ///
    /// # Errors
    /// Returns a `syn::Error` if the attribute arguments don't parse.
    pub fn new(mode: TestMode, args: TokenStream, input: syn::ItemFn) -> syn::Result<Self> {
        AttributeArgs::parse_terminated.parse2(args)?;

        Ok(Self { mode, input })
    }

    /// The test function, renamed with the mode's marker, which `simplex test` filters on.
    #[must_use]
    pub fn expand(&self) -> TokenStream {
        let ret = &self.input.sig.output;
        // `String` so that double underscore does not trigger `non_snake_case` in the user's code.
        let name = quote::format_ident!("{}_{}", self.input.sig.ident.to_string(), self.mode.marker());
        let inputs = &self.input.sig.inputs;
        let body = &self.input.block;
        let attrs = &self.input.attrs;

        let test_context = Self::test_context();
        let enter_mode = self.mode.enter_mode(&name);

        quote::quote! {
            #[core::prelude::v1::test]
            #(#attrs)*
            fn #name() #ret {
                fn #name(#inputs) #ret {
                    #body
                }

                let test_context = #test_context;
                #enter_mode

                #name(test_context)
            }
        }
    }

    /// The `TestContext` from the config `simplex test` passes in the environment.
    fn test_context() -> TokenStream {
        let simplex_test_env = TEST_ENV_NAME;

        quote::quote! {
            match std::env::var(#simplex_test_env) {
                core::result::Result::Err(_) => {
                    core::panic!("Failed to run this test, required to use `simplex test`");
                },
                core::result::Result::Ok(path) => {
                    simplex::TestContext::new(std::path::PathBuf::from(path)).unwrap_or_else(|error| core::panic!("{error}"))
                }
            }
        }
    }
}

impl TestMode {
    /// The suffix of the generated test's name.
    #[must_use]
    pub const fn marker(self) -> &'static str {
        match self {
            Self::Regular => SMPLX_TEST_MARKER,
            Self::Fuzz => SMPLX_FUZZ_MARKER,
            Self::Unit => SMPLX_UNIT_MARKER,
        }
    }

    /// Turns `test_context` into the context of the mode.
    fn enter_mode(self, name: &syn::Ident) -> TokenStream {
        match self {
            Self::Regular => quote::quote! {
                let test_context = test_context.regular().unwrap_or_else(|error| core::panic!("{error}"));
            },
            Self::Fuzz => quote::quote! {
                let test_name = core::concat!(
                    core::module_path!(),
                    "::",
                    core::stringify!(#name)
                );
                let source_file = core::concat!(
                    core::env!("CARGO_MANIFEST_DIR"),
                    "/src/",
                    core::stringify!(#name),
                    ".any"
                );
                let test_context = test_context.fuzz(test_name, source_file).unwrap_or_else(|error| core::panic!("{error}"));
            },
            Self::Unit => quote::quote! {
                let test_context = test_context.unit();
            },
        }
    }
}
