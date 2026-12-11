//! Procedural macros for Simplex projects: `include_simf!`, `#[simplex::test]` and
//! `#[simplex::fuzz]`.
//!
//! Projects use them through `smplx-std`, as `simplex::include_simf!`, `#[simplex::test]` and
//! `#[simplex::fuzz]`. The test attributes need the `test` feature, which `smplx-std` enables by
//! default.
#![warn(clippy::all, clippy::pedantic, missing_docs)]

use proc_macro::TokenStream;

/// Compiles a SimplicityHL contract at build time and generates its Rust bindings.
///
/// The argument is the contract's path, as a string literal, relative to the crate's
/// `CARGO_MANIFEST_DIR` unless it's absolute. The expansion is a module named
/// `derived_` followed by the contract's name, holding the contract source and the types for its
/// arguments and witness, such as `P2pkArguments` and `P2pkWitness` for `p2pk.simf`. A
/// SimplicityHL compile error becomes a Rust compile error.
///
/// The expansion also implements traits for a type named after the contract, such as
/// `P2pkProgram`, which must be defined in the module that calls the macro. `simplex build`
/// generates that type and the macro call together, in one file per contract under
/// `src/artifacts` by default, so projects use the generated files rather than calling the macro
/// directly.
#[proc_macro]
pub fn include_simf(tokenstream: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(tokenstream as smplx_build::macros::parse::SynFilePath);

    match smplx_build::macros::expand(&input) {
        Ok(ts) => ts.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// Marks a function as a Simplex integration test, which `simplex test` runs on a regtest node.
///
/// The function takes a `simplex::TestContext` and may return a `Result`. The attribute wraps it
/// in a `#[test]` function named with the suffix `__smplx_test`, so `fn owner_spends` appears as
/// `owner_spends__smplx_test` in test output. The wrapper builds the context from the
/// configuration `simplex test` passes, which, by default, starts a new regtest node for the test
/// with a funded default signer.
///
/// ```ignore
/// #[simplex::test]
/// fn owner_spends(context: simplex::TestContext) -> anyhow::Result<()> {
///     let signer = context.get_default_signer();
///     // Fund a contract, then spend from it.
///     Ok(())
/// }
/// ```
///
/// Run these tests with `simplex test`. Under plain `cargo test` they panic with
/// ``Failed to run this test, required to use `simplex test` ``, and `simplex test --no-simplex`
/// skips them.
#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn test(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::expand_test(args.into(), input) {
        Ok(ts) => ts.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// Marks a function as a Simplex fuzz test, which `simplex test --fuzz` runs without a network.
///
/// The function takes a `simplex::TestContext<simplex::FuzzMode>`. The attribute wraps it in a
/// `#[test]` function named with the suffix `__smplx_fuzz`. Plain `simplex test` skips these
/// tests. The `[test.fuzz]` section of `Simplex.toml` sets the case count, seed and network.
#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn fuzz(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::expand_fuzz(args.into(), input) {
        Ok(ts) => ts.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn unit(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::expand_unit(args.into(), input) {
        Ok(ts) => ts.into(),
        Err(e) => e.to_compile_error().into(),
    }
}
