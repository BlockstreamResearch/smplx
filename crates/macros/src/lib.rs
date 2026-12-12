#![warn(clippy::all, clippy::pedantic)]

use proc_macro::TokenStream;

#[proc_macro]
pub fn include_simf(tokenstream: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(tokenstream as smplx_build::macros::parse::IncludeSimfArgs);

    match smplx_build::macros::IncludeSimf::new(&input).and_then(|include_simf| include_simf.expand()) {
        Ok(ts) => ts.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn test(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::TestMacro::new(smplx_test::macros::TestMode::Regular, args.into(), input) {
        Ok(test) => test.expand().into(),
        Err(e) => e.to_compile_error().into(),
    }
}

#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn fuzz(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::TestMacro::new(smplx_test::macros::TestMode::Fuzz, args.into(), input) {
        Ok(test) => test.expand().into(),
        Err(e) => e.to_compile_error().into(),
    }
}

#[cfg(feature = "test")]
#[proc_macro_attribute]
pub fn unit(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::ItemFn);

    match smplx_test::macros::TestMacro::new(smplx_test::macros::TestMode::Unit, args.into(), input) {
        Ok(test) => test.expand().into(),
        Err(e) => e.to_compile_error().into(),
    }
}
