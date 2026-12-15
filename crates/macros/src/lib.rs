//! The `include_simf!` macro and the `#[simplex::test]`, `#[simplex::unit]` and `#[simplex::fuzz]`
//! attributes. Projects use them through `smplx-std`.
#![warn(clippy::all, clippy::pedantic, missing_docs)]

use proc_macro::TokenStream;

/// Compiles a `SimplicityHL` contract for a target and generates its Rust bindings. `simplex build`
/// writes the calls to `src/artifacts`, so projects rarely call the macro directly.
#[proc_macro]
pub fn include_simf(tokenstream: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(tokenstream as smplx_build::macros::parse::IncludeSimfArgs);

    match smplx_build::macros::IncludeSimf::new(&input).and_then(|include_simf| include_simf.expand()) {
        Ok(ts) => ts.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// Marks an integration test, which `simplex test` runs on the internal regtest or the configured
/// network. The function takes a `TestContext` and may return a `Result`. Under plain `cargo test`,
/// the test panics.
#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn test(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::TestMacro::new(smplx_test::macros::TestMode::Regular, args.into(), input) {
        Ok(test) => test.expand().into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// Marks a fuzz test, which `simplex test --fuzz` runs without a node. The function takes a
/// `TestContext<FuzzMode>`.
#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn fuzz(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::TestMacro::new(smplx_test::macros::TestMode::Fuzz, args.into(), input) {
        Ok(test) => test.expand().into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// Marks a unit test, which `simplex test` and `simplex test --unit` run without a node. The
/// function takes a `TestContext<UnitMode>`.
#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn unit(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::TestMacro::new(smplx_test::macros::TestMode::Unit, args.into(), input) {
        Ok(test) => test.expand().into(),
        Err(e) => e.to_compile_error().into(),
    }
}
