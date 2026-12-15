use proc_macro2::{Span, TokenStream};
use quote::quote;

use simplicityhl::{AbiMeta, TemplateAst, UnstableFeatures};

use smplx_sdk::target::TargetKind;

use super::codegen::{
    GeneratedArgumentTokens, GeneratedProgramTraitHelperTokens, GeneratedWitnessTokens, SimfContractMeta,
};
use super::parse::{IncludeSimfArgs, SimfContent};

/// The expansion of `include_simf!`: the contract compiled for its target, and the module of
/// helpers generated from the contract.
pub struct IncludeSimf {
    meta: SimfContractMeta,
}

impl IncludeSimf {
    /// Reads the contract and compiles it with the target's jets.
    ///
    /// # Errors
    /// Returns a `syn::Error` if the file can't be read or the contract doesn't compile.
    pub fn new(args: &IncludeSimfArgs) -> syn::Result<Self> {
        let content = SimfContent::new(args)?;
        let abi_meta = Self::compile(&content, args.target)?;

        Ok(Self {
            meta: SimfContractMeta::try_from(content, abi_meta, args.target)?,
        })
    }

    /// The `derived_{name}` module with the source, the witness and argument structs and the
    /// program traits.
    ///
    /// # Errors
    /// Returns a `syn::Error` if a type of the contract has no Rust counterpart.
    pub fn expand(&self) -> syn::Result<TokenStream> {
        let mod_ident = self.meta.simf_content.contract_name.module_ident();

        let program_helpers = self.program_helpers();
        let witness_helpers = self.witness_helpers()?;
        let arguments_helpers = self.argument_helpers()?;
        let program_trait_helpers = self.program_trait_helpers()?;

        Ok(quote! {
            pub mod #mod_ident{
                #program_helpers

                #witness_helpers

                #arguments_helpers

                #program_trait_helpers
            }
        })
    }

    fn compile(content: &SimfContent, target: TargetKind) -> syn::Result<AbiMeta> {
        let error = |e: String| syn::Error::new(Span::call_site(), e);

        TemplateAst::new_with_unstable(content.content.as_str(), &UnstableFeatures::all(), target.jet_hinter())
            .map_err(|diags| error(diags.to_string()))?
            .generate_abi_meta()
            .map_err(error)
    }

    fn program_helpers(&self) -> TokenStream {
        let contract_content = &self.meta.simf_content.content;
        let contract_source_name = &self.meta.contract_source_const_name;

        quote! {
            pub const #contract_source_name: &str = #contract_content;
        }
    }

    fn witness_helpers(&self) -> syn::Result<TokenStream> {
        let GeneratedWitnessTokens {
            imports,
            struct_token_stream,
            struct_impl,
        } = self.meta.witness_struct.generate_witness_impl()?;

        Ok(quote! {
            pub use build_witness::*;
            mod build_witness {
                #imports

                #struct_token_stream

                #struct_impl
            }
        })
    }

    fn argument_helpers(&self) -> syn::Result<TokenStream> {
        let GeneratedArgumentTokens {
            imports,
            struct_token_stream,
            struct_impl,
        } = self.meta.args_struct.generate_arguments_impl()?;

        Ok(quote! {
            pub use build_arguments::*;
            mod build_arguments {
                #imports

                #struct_token_stream

                #struct_impl
            }
        })
    }

    fn program_trait_helpers(&self) -> syn::Result<TokenStream> {
        let GeneratedProgramTraitHelperTokens { imports, helper_impls } =
            self.meta.generate_program_trait_helpers_impl()?;

        Ok(quote! {
            mod program_helpers {
                #imports

                #helper_impls
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::macros::contract_name::ContractName;

    #[test]
    fn elements_jets_dont_compile_on_bitcoin() {
        let content = SimfContent {
            content: "fn main() { let _: (Asset1, Amount1) = jet::current_amount(); }".to_string(),
            contract_name: ContractName::new("amount").unwrap(),
        };

        assert!(IncludeSimf::compile(&content, TargetKind::Elements).is_ok());
        assert!(IncludeSimf::compile(&content, TargetKind::Bitcoin).is_err());
    }
}
