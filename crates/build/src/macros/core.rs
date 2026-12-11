use std::error::Error;

use proc_macro2::Span;
use quote::quote;

use simplicityhl::{AbiMeta, TemplateAst, UnstableFeatures};

use smplx_sdk::target::TargetKind;

use super::codegen::{
    GeneratedArgumentTokens, GeneratedProgramTraitHelperTokens, GeneratedWitnessTokens, SimfContractMeta,
    convert_contract_name_to_contract_module,
};
use super::parse::{SimfContent, SynFilePath};

pub fn expand(input: &SynFilePath) -> syn::Result<proc_macro2::TokenStream> {
    let simf_content = SimfContent::new(input)?;
    let abi_meta = compile_simf(&simf_content, input.target).map_err(|e| syn::Error::new(Span::call_site(), e))?;
    let generated =
        expand_inner(simf_content, abi_meta, input.target).map_err(|e| syn::Error::new(Span::call_site(), e))?;

    Ok(generated)
}

fn expand_inner(
    simf_content: SimfContent,
    meta: AbiMeta,
    target: TargetKind,
) -> Result<proc_macro2::TokenStream, Box<dyn Error>> {
    let mod_ident = convert_contract_name_to_contract_module(&simf_content.contract_name);

    let derived_meta = SimfContractMeta::try_from(simf_content, meta, target)?;

    let program_helpers = construct_program_helpers(&derived_meta);
    let witness_helpers = construct_witness_helpers(&derived_meta)?;
    let arguments_helpers = construct_argument_helpers(&derived_meta)?;
    let program_trait_helpers = construct_program_trait_helpers(&derived_meta)?;

    Ok(quote! {
        pub mod #mod_ident{
            #program_helpers

            #witness_helpers

            #arguments_helpers

            #program_trait_helpers
        }
    })
}

fn construct_program_helpers(derived_meta: &SimfContractMeta) -> proc_macro2::TokenStream {
    let contract_content = &derived_meta.simf_content.content;
    let contract_source_name = &derived_meta.contract_source_const_name;

    quote! {
        pub const #contract_source_name: &str = #contract_content;
    }
}

fn construct_witness_helpers(derived_meta: &SimfContractMeta) -> syn::Result<proc_macro2::TokenStream> {
    let GeneratedWitnessTokens {
        imports,
        struct_token_stream,
        struct_impl,
    } = derived_meta.witness_struct.generate_witness_impl()?;

    Ok(quote! {
        pub use build_witness::*;
        mod build_witness {
            #imports

            #struct_token_stream

            #struct_impl
        }
    })
}

fn construct_argument_helpers(derived_meta: &SimfContractMeta) -> syn::Result<proc_macro2::TokenStream> {
    let GeneratedArgumentTokens {
        imports,
        struct_token_stream,
        struct_impl,
    } = derived_meta.args_struct.generate_arguments_impl()?;

    Ok(quote! {
        pub use build_arguments::*;
        mod build_arguments {
            #imports

            #struct_token_stream

            #struct_impl
        }
    })
}

fn compile_simf(content: &SimfContent, target: TargetKind) -> Result<AbiMeta, Box<dyn Error>> {
    let program = content.content.as_str();

    Ok(TemplateAst::new_with_unstable(program, &UnstableFeatures::all(), target.jet_hinter())?.generate_abi_meta()?)
}

fn construct_program_trait_helpers(derived_meta: &SimfContractMeta) -> syn::Result<proc_macro2::TokenStream> {
    let GeneratedProgramTraitHelperTokens { imports, helper_impls } =
        derived_meta.generate_program_trait_helpers_impl()?;

    Ok(quote! {
        mod program_helpers {
            #imports

            #helper_impls
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_jets_dont_compile_on_bitcoin() {
        let content = SimfContent {
            content: "fn main() { let _: (Asset1, Amount1) = jet::current_amount(); }".to_string(),
            contract_name: "amount".to_string(),
        };

        assert!(compile_simf(&content, TargetKind::Elements).is_ok());
        assert!(compile_simf(&content, TargetKind::Bitcoin).is_err());
    }
}
