use proc_macro2::TokenStream;
use syn::parse::Parser;

use crate::TEST_ENV_NAME;

/// Expands to the suffix that `#[simplex::test]` adds to a test's name. With the argument `fuzz`
/// or `unit`, it expands to the suffix that `#[simplex::fuzz]` or `#[simplex::unit]` adds.
///
/// The attribute joins the function name and the suffix with `_`, so `fn owner_spends` runs
/// as `owner_spends__smplx_test`, the name that test output shows and test filters match.
/// `simplex test` uses the suffix to select tests: plain `simplex test` runs the `_smplx_test`
/// and `_smplx_unit` tests, `--unit` only the `_smplx_unit` tests, `--fuzz` only the
/// `_smplx_fuzz` tests, and `--no-simplex` only tests that have none of the three.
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

/// The name suffix of `#[simplex::test]` tests. See [`smplx_test_marker!`].
pub const SMPLX_TEST_MARKER: &str = smplx_test_marker!();
/// The name suffix of `#[simplex::fuzz]` tests. See [`smplx_test_marker!`].
pub const SMPLX_FUZZ_MARKER: &str = smplx_test_marker!(fuzz);
/// The name suffix of `#[simplex::unit]` tests. See [`smplx_test_marker!`].
pub const SMPLX_UNIT_MARKER: &str = smplx_test_marker!(unit);

type AttributeArgs = syn::punctuated::Punctuated<syn::Meta, syn::Token![,]>;

/// Expands `#[simplex::test]` on `input`. `smplx-macros` calls this; test code uses the attribute.
///
/// The expansion is a `#[test]` function, named with [`SMPLX_TEST_MARKER`], that builds a
/// [`TestContext`](crate::TestContext) in [`RegularMode`](crate::RegularMode) from the file named
/// in [`TEST_ENV_NAME`] and passes it to the original function. The attribute doesn't use any
/// arguments: it parses any that are given and ignores them.
///
/// # Errors
///
/// Returns an error if `args` isn't a comma-separated list of attribute arguments.
pub fn expand_test(args: TokenStream, input: syn::ItemFn) -> syn::Result<TokenStream> {
    let parser = AttributeArgs::parse_terminated;
    let args = parser.parse2(args)?;

    expand_inner(&input, args)
}

/// Expands `#[simplex::fuzz]` on `input`. `smplx-macros` calls this; test code uses the attribute.
///
/// Like [`expand_test`], but the test is named with [`SMPLX_FUZZ_MARKER`] and receives a
/// [`TestContext`](crate::TestContext) in [`FuzzMode`](crate::FuzzMode).
///
/// # Errors
///
/// Returns an error if `args` isn't a comma-separated list of attribute arguments.
pub fn expand_fuzz(args: TokenStream, input: syn::ItemFn) -> syn::Result<TokenStream> {
    let parser = AttributeArgs::parse_terminated;
    let args = parser.parse2(args)?;

    expand_fuzz_inner(&input, args)
}

/// Expands `#[simplex::unit]` on `input`. `smplx-macros` calls this; test code uses the attribute.
///
/// Like [`expand_test`], but the test is named with [`SMPLX_UNIT_MARKER`] and receives a
/// [`TestContext`](crate::TestContext) in [`UnitMode`](crate::UnitMode).
///
/// # Errors
///
/// Returns an error if `args` isn't a comma-separated list of attribute arguments.
pub fn expand_unit(args: TokenStream, input: syn::ItemFn) -> syn::Result<TokenStream> {
    let parser = AttributeArgs::parse_terminated;
    let args = parser.parse2(args)?;

    expand_unit_inner(&input, args)
}

// TODO: args?
fn expand_inner(input: &syn::ItemFn, _args: AttributeArgs) -> syn::Result<proc_macro2::TokenStream> {
    let ret = &input.sig.output;
    let name = quote::format_ident!("{}_{}", &input.sig.ident.to_string(), SMPLX_TEST_MARKER);
    let inputs = &input.sig.inputs;
    let body = &input.block;
    let attrs = &input.attrs;

    let simplex_test_env = TEST_ENV_NAME;
    let test_context = test_context_tokens(simplex_test_env);

    let expansion = quote::quote! {
        #[::core::prelude::v1::test]
        #(#attrs)*
        fn #name() #ret {
            fn #name(#inputs) #ret {
                #body
            }

            let test_context = #test_context;
            let test_context = test_context.regular().unwrap();

            #name(test_context)
        }
    };

    Ok(expansion)
}

// TODO: args?
fn expand_fuzz_inner(input: &syn::ItemFn, _args: AttributeArgs) -> syn::Result<proc_macro2::TokenStream> {
    let ret = &input.sig.output;
    let name = quote::format_ident!("{}_{}", &input.sig.ident.to_string(), SMPLX_FUZZ_MARKER);
    let inputs = &input.sig.inputs;
    let body = &input.block;
    let attrs = &input.attrs;

    let simplex_test_env = TEST_ENV_NAME;
    let test_context = test_context_tokens(simplex_test_env);

    let expansion = quote::quote! {
        #[::core::prelude::v1::test]
        #(#attrs)*
        fn #name() #ret {
            fn #name(#inputs) #ret {
                #body
            }

            let test_context = #test_context;

            let test_name = ::core::concat!(
                ::core::module_path!(),
                "::",
                ::core::stringify!(#name)
            );
            let source_file = ::core::concat!(
                ::core::env!("CARGO_MANIFEST_DIR"),
                "/src/",
                ::core::stringify!(#name),
                ".any"
            );
            let test_context = test_context.fuzz(test_name, source_file).unwrap();

            #name(test_context)
        }
    };

    Ok(expansion)
}

// TODO: args?
fn expand_unit_inner(input: &syn::ItemFn, _args: AttributeArgs) -> syn::Result<proc_macro2::TokenStream> {
    let ret = &input.sig.output;
    let name = quote::format_ident!("{}_{}", &input.sig.ident.to_string(), SMPLX_UNIT_MARKER);
    let inputs = &input.sig.inputs;
    let body = &input.block;
    let attrs = &input.attrs;

    let simplex_test_env = TEST_ENV_NAME;
    let test_context = test_context_tokens(simplex_test_env);

    let expansion = quote::quote! {
        #[::core::prelude::v1::test]
        #(#attrs)*
        fn #name() #ret {
            fn #name(#inputs) #ret {
                #body
            }

            let test_context = #test_context;
            let test_context = test_context.unit();

            #name(test_context)
        }
    };

    Ok(expansion)
}

fn test_context_tokens(simplex_test_env: &str) -> TokenStream {
    quote::quote! {
        match ::std::env::var(#simplex_test_env) {
            ::core::result::Result::Err(_) => {
                ::core::panic!("Failed to run this test, required to use `simplex test`");
            },
            ::core::result::Result::Ok(path) => {
                ::simplex::TestContext::new(::std::path::PathBuf::from(path)).unwrap()
            }
        }
    }
}
