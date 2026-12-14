use std::collections::HashMap;

use proc_macro2::Ident;
use quote::{format_ident, quote};

use simplicityhl::{AbiMeta, Parameters, ResolvedType, TemplateProgramWitness, WitnessTypes};

use smplx_sdk::target::TargetKind;

use crate::macros::contract_name::ContractName;
use crate::macros::literals::LiteralExtractor;
use crate::macros::parse::SimfContent;
use crate::macros::types::{AllocationType, RustType};

/// The names a binding imports from `simplex::<target>`.
pub struct TargetTokens {
    /// `elements` or `bitcoin`.
    pub module: Ident,
    /// `Elements` or `Bitcoin`.
    pub target_type: Ident,
    /// `ElementsNetwork` or `BitcoinNetwork`.
    pub network_type: Ident,
    /// `Script` or `ScriptBuf`.
    pub script_type: Ident,
}

pub struct SimfContractMeta {
    pub target: TargetTokens,
    pub contract_source_const_name: proc_macro2::Ident,
    pub program_struct_name: proc_macro2::Ident,
    pub args_struct: WitnessStruct,
    pub witness_struct: WitnessStruct,
    pub simf_content: SimfContent,
    pub abi_meta: AbiMeta,
}

pub struct GeneratedArgumentTokens {
    pub imports: proc_macro2::TokenStream,
    pub struct_token_stream: proc_macro2::TokenStream,
    pub struct_impl: proc_macro2::TokenStream,
}

pub struct GeneratedWitnessTokens {
    pub imports: proc_macro2::TokenStream,
    pub struct_token_stream: proc_macro2::TokenStream,
    pub struct_impl: proc_macro2::TokenStream,
}

pub struct GeneratedProgramTraitHelperTokens {
    pub imports: proc_macro2::TokenStream,
    pub helper_impls: proc_macro2::TokenStream,
}

pub struct WitnessField {
    witness_simf_name: String,
    struct_rust_field: proc_macro2::Ident,
    rust_type: RustType,
    key_constructor: proc_macro2::Ident,
}

pub struct WitnessStruct {
    pub struct_name: proc_macro2::Ident,
    pub witness_values: Vec<WitnessField>,
}

impl TargetTokens {
    #[must_use]
    pub fn new(target: TargetKind) -> Self {
        let (target_type, network_type, script_type) = match target {
            TargetKind::Elements => ("Elements", "ElementsNetwork", "Script"),
            TargetKind::Bitcoin => ("Bitcoin", "BitcoinNetwork", "ScriptBuf"),
        };

        Self {
            module: format_ident!("{target}"),
            target_type: format_ident!("{target_type}"),
            network_type: format_ident!("{network_type}"),
            script_type: format_ident!("{script_type}"),
        }
    }
}

impl SimfContractMeta {
    /// Try to create a new `SimfContractMeta` from `SimfContent` and `AbiMeta`.
    ///
    /// # Errors
    /// Returns a `syn::Result` with an error if the arguments or witness structure cannot be generated.
    pub fn try_from(simf_content: SimfContent, abi_meta: AbiMeta, target: TargetKind) -> syn::Result<Self> {
        let args_struct = WitnessStruct::generate_args_struct(&simf_content.contract_name, &abi_meta.param_types)?;
        let witness_struct =
            WitnessStruct::generate_witness_struct(&simf_content.contract_name, &abi_meta.witness_types)?;
        let contract_source_const_name = simf_content.contract_name.source_const_ident();
        let program_struct_name = simf_content.contract_name.program_ident();

        Ok(SimfContractMeta {
            target: TargetTokens::new(target),
            contract_source_const_name,
            program_struct_name,
            args_struct,
            witness_struct,
            simf_content,
            abi_meta,
        })
    }

    /// Generates code necessary for fuzz testing.
    pub fn generate_program_trait_helpers_impl(&self) -> syn::Result<GeneratedProgramTraitHelperTokens> {
        let args_struct_name = &self.args_struct.struct_name;
        let witness_struct_name = &self.witness_struct.struct_name;
        let program_name = &self.program_struct_name;
        let TargetTokens {
            module, target_type, ..
        } = &self.target;
        let argument_types = self.args_struct.generate_schema();
        let witness_types = self.witness_struct.generate_schema();
        let literals = LiteralExtractor::extract(&self.simf_content.content)
            .into_iter()
            .map(|literal| {
                let bytes = literal.to_byte_array();
                quote! { U256::from_byte_array([#(#bytes),*]) }
            });

        let program_helpers_impl = quote! {
            impl ProgramFactory<#target_type, #program_name> for #program_name {
                fn instantiate_program(args: impl Into<Arguments>) -> Box<#program_name> {
                    Box::new(#program_name::new(args))
                }
            }

            impl ProgramSchema for #program_name {
                type Arguments = #args_struct_name;
                type Witness = #witness_struct_name;

                fn argument_types() -> Vec<(TemplateProgramWitness, ResolvedType)> {
                    vec![#(#argument_types),*]
                }

                fn witness_types() -> Vec<(TemplateProgramWitness, ResolvedType)> {
                    vec![#(#witness_types),*]
                }

                fn literals() -> Vec<U256> {
                    vec![#(#literals),*]
                }
            }
        };

        Ok(GeneratedProgramTraitHelperTokens {
            imports: quote! {
                use super::{super::#program_name, #args_struct_name, #witness_struct_name};
                use simplex::#module::{#target_type, Program};
                use simplex::program::{ProgramFactory, ProgramSchema};
                use simplex::simplicityhl::{Arguments, ResolvedType, TemplateProgramWitness};
                use simplex::simplicityhl::num::{NonZeroPow2Usize, U256};
                use simplex::simplicityhl::types::TypeConstructible;
            },
            helper_impls: quote! {
                #program_helpers_impl
            },
        })
    }
}

impl WitnessField {
    /// Creates the field of the `kind` ("Witness" or "Parameter") `witness_name`.
    ///
    /// # Errors
    /// Returns a `syn::Error` naming the witness if its lowercased name is a Rust keyword, or if its
    /// type has no Rust bindings.
    fn new(
        witness_name: &TemplateProgramWitness,
        resolved_type: &ResolvedType,
        key_constructor: &proc_macro2::Ident,
        kind: &str,
    ) -> syn::Result<Self> {
        let error = |message: String| syn::Error::new(proc_macro2::Span::call_site(), message);

        let witness_simf_name = witness_name.to_string();
        let field_name = witness_simf_name.to_lowercase();
        let struct_rust_field = syn::parse_str::<Ident>(&field_name).map_err(|_| {
            error(format!(
                "{kind} '{witness_simf_name}' becomes the Rust keyword '{field_name}', so it needs another name"
            ))
        })?;

        let rust_type = RustType::from_resolved_type(resolved_type)
            .map_err(|err| error(format!("{kind} '{witness_simf_name}': {err}")))?;

        Ok(Self {
            witness_simf_name,
            struct_rust_field,
            rust_type,
            key_constructor: key_constructor.clone(),
        })
    }

    /// Generate the conversion code from Rust value to Simplicity Value
    fn to_token_stream(&self, struct_name: &Ident, alloc_type: AllocationType) -> proc_macro2::TokenStream {
        let witness_name = &self.witness_simf_name;
        let field_name = &self.struct_rust_field;
        let key_constructor = &self.key_constructor;
        let field_access = quote! { #struct_name.#field_name };
        let conversion = self
            .rust_type
            .generate_to_simplicity_conversion(&field_access, alloc_type);

        quote! {
            (
                simplex::simplicityhl::TemplateProgramWitness::#key_constructor(#witness_name),
                #conversion
            )
        }
    }
}

impl WitnessStruct {
    /// Generate the implementation for the arguments struct.
    ///
    /// # Errors
    /// Returns a `syn::Result` with an error if the conversion from arguments map fails.
    pub fn generate_arguments_impl(&self) -> syn::Result<GeneratedArgumentTokens> {
        let generated_struct = self.generate_struct_token_stream();
        let struct_name = &self.struct_name;
        let struct_param = format_ident!("val");
        let copied_tuples: Vec<proc_macro2::TokenStream> =
            self.construct_witness_tuples(&struct_param, AllocationType::Copy);
        let moved_tuples: Vec<proc_macro2::TokenStream> =
            self.construct_witness_tuples(&struct_param, AllocationType::Move);
        let (arguments_conversion_from_args_map, struct_to_return): (
            proc_macro2::TokenStream,
            proc_macro2::TokenStream,
        ) = self.generate_from_args_conversion_with_param_name("args");
        let default_mapping: proc_macro2::TokenStream = self.generate_default_mapping();

        Ok(GeneratedArgumentTokens {
            imports: quote! {
                    use std::collections::HashMap;
                    use simplex::simplicityhl::{Arguments, Value, ResolvedType};
                    use simplex::simplicityhl::value::{UIntValue, ValueInner};
                    use simplex::simplicityhl::num::{NonZeroPow2Usize, U256};
                    use simplex::simplicityhl::{TemplateProgramWitness, WitnessNameToValueMap};
                    use simplex::simplicityhl::types::TypeConstructible;
                    use simplex::simplicityhl::value::ValueConstructible;
            },
            struct_token_stream: quote! {
                #generated_struct
            },
            struct_impl: quote! {
                impl #struct_name {
                    /// Build struct from Simplicity `Arguments`.
                    ///
                    /// # Errors
                    ///
                    /// Returns error if any required witness is missing, has the wrong type, or has an invalid value.
                    pub fn from_arguments(args: &Arguments) -> Result<Self, String> {
                        #arguments_conversion_from_args_map

                        Ok(#struct_to_return)
                    }
                }

                impl simplex::serde::Serialize for #struct_name {
                    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                    where
                    S: simplex::serde::Serializer,
                    {
                        let args: Arguments = self.into();
                        args.serialize(serializer)
                    }
                }

                impl<'de> simplex::serde::Deserialize<'de> for #struct_name {
                    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
                    where
                    D: simplex::serde::Deserializer<'de>,
                    {
                        let arguments = Arguments::deserialize(deserializer)?;
                        Self::from_arguments(&arguments).map_err(simplex::serde::de::Error::custom)
                    }
                }

                impl core::default::Default for #struct_name {
                    fn default() -> Self {
                        #default_mapping
                    }
                }

                impl TryFrom<&Arguments> for #struct_name {
                    type Error = String;

                    fn try_from(args: &Arguments) -> Result<Self, String> {
                        Self::from_arguments(args)
                    }
                }

                impl From<#struct_name> for Arguments {
                    fn from(#struct_param: #struct_name) -> Arguments {
                        Arguments::from_map(HashMap::from([
                            #(#moved_tuples),*
                        ]))
                    }
                }

                impl From<&#struct_name> for Arguments {
                    fn from(#struct_param: &#struct_name) -> Arguments {
                        Arguments::from_map(HashMap::from([
                            #(#copied_tuples),*
                        ]))
                    }
                }
            },
        })
    }

    /// Generate the implementation for the witness struct.
    ///
    /// # Errors
    /// Returns a `syn::Result` with an error if the conversion from witness values fails.
    pub fn generate_witness_impl(&self) -> syn::Result<GeneratedWitnessTokens> {
        let generated_struct = self.generate_struct_token_stream();
        let struct_name = &self.struct_name;
        let struct_param = format_ident!("val");
        let copied_tuples: Vec<proc_macro2::TokenStream> =
            self.construct_witness_tuples(&struct_param, AllocationType::Copy);
        let moved_tuples: Vec<proc_macro2::TokenStream> =
            self.construct_witness_tuples(&struct_param, AllocationType::Move);
        let (arguments_conversion_from_args_map, struct_to_return): (
            proc_macro2::TokenStream,
            proc_macro2::TokenStream,
        ) = self.generate_from_args_conversion_with_param_name("witness");
        let default_mapping: proc_macro2::TokenStream = self.generate_default_mapping();

        Ok(GeneratedWitnessTokens {
            imports: quote! {
                    use std::collections::HashMap;
                    use simplex::simplicityhl::{WitnessValues, Value, ResolvedType};
                    use simplex::simplicityhl::value::{UIntValue, ValueInner};
                    use simplex::simplicityhl::num::{NonZeroPow2Usize, U256};
                    use simplex::simplicityhl::{TemplateProgramWitness, WitnessNameToValueMap};
                    use simplex::simplicityhl::types::TypeConstructible;
                    use simplex::simplicityhl::value::ValueConstructible;
            },
            struct_token_stream: quote! {
                #generated_struct
            },
            struct_impl: quote! {
                impl #struct_name {
                    /// Build struct from Simplicity `WitnessValues`.
                    ///
                    /// # Errors
                    ///
                    /// Returns error if any required witness is missing, has the wrong type, or has an invalid value.
                    pub fn from_witness(witness: &WitnessValues) -> Result<Self, String> {
                        #arguments_conversion_from_args_map

                        Ok(#struct_to_return)
                    }
                }

                impl simplex::serde::Serialize for #struct_name {
                    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                    where
                        S: simplex::serde::Serializer,
                    {
                        let wit: WitnessValues = self.into();
                        wit.serialize(serializer)
                    }
                }

                impl<'de> simplex::serde::Deserialize<'de> for #struct_name {
                    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
                    where
                        D: simplex::serde::Deserializer<'de>,
                    {
                        let witness = WitnessValues::deserialize(deserializer)?;
                        Self::from_witness(&witness).map_err(simplex::serde::de::Error::custom)
                    }
                }

                impl core::default::Default for #struct_name {
                    fn default() -> Self {
                        #default_mapping
                    }
                }

                impl TryFrom<&WitnessValues> for #struct_name {
                    type Error = String;

                    fn try_from(witness: &WitnessValues) -> Result<Self, String> {
                        Self::from_witness(witness)
                    }
                }

                impl From<#struct_name> for WitnessValues {
                    fn from(#struct_param: #struct_name) -> WitnessValues {
                        WitnessValues::from_map(HashMap::from([
                            #(#moved_tuples),*
                        ]))
                    }
                }

                impl From<&#struct_name> for WitnessValues {
                    fn from(#struct_param: &#struct_name) -> WitnessValues {
                        WitnessValues::from_map(HashMap::from([
                            #(#copied_tuples),*
                        ]))
                    }
                }
            },
        })
    }

    /// Checks that the parameters and witnesses of `abi_meta` get Rust bindings, as `include_simf!`
    /// fails on the same errors.
    ///
    /// # Errors
    /// Returns a `syn::Error` naming the first parameter or witness without bindings.
    pub(crate) fn check_bindings(abi_meta: &AbiMeta) -> syn::Result<()> {
        Self::generate_witness_fields(
            abi_meta.param_types.iter(),
            &format_ident!("parameter_from_str"),
            "Parameter",
        )?;
        Self::generate_witness_fields(
            abi_meta.witness_types.iter(),
            &format_ident!("witness_from_str"),
            "Witness",
        )?;

        Ok(())
    }

    fn generate_args_struct(contract_name: &ContractName, meta: &Parameters) -> syn::Result<WitnessStruct> {
        Ok(WitnessStruct {
            struct_name: format_ident!("{}Arguments", contract_name.struct_name()),
            witness_values: WitnessStruct::generate_witness_fields(
                meta.iter(),
                &format_ident!("parameter_from_str"),
                "Parameter",
            )?,
        })
    }

    fn generate_witness_struct(contract_name: &ContractName, meta: &WitnessTypes) -> syn::Result<WitnessStruct> {
        Ok(WitnessStruct {
            struct_name: format_ident!("{}Witness", contract_name.struct_name()),
            witness_values: WitnessStruct::generate_witness_fields(
                meta.iter(),
                &format_ident!("witness_from_str"),
                "Witness",
            )?,
        })
    }

    /// Creates a field per witness, and checks that no two witnesses become the same field.
    fn generate_witness_fields<'a>(
        iter: impl Iterator<Item = (&'a TemplateProgramWitness, &'a ResolvedType)>,
        key_constructor: &proc_macro2::Ident,
        kind: &str,
    ) -> syn::Result<Vec<WitnessField>> {
        let fields = iter
            .map(|(name, resolved_type)| WitnessField::new(name, resolved_type, key_constructor, kind))
            .collect::<syn::Result<Vec<_>>>()?;
        let mut names = HashMap::new();

        for field in &fields {
            if let Some(other) = names.insert(field.struct_rust_field.to_string(), &field.witness_simf_name) {
                return Err(syn::Error::new(
                    proc_macro2::Span::call_site(),
                    format!(
                        "{kind} names '{other}' and '{}' both become the field '{}', so one of them needs another name",
                        field.witness_simf_name, field.struct_rust_field
                    ),
                ));
            }
        }

        Ok(fields)
    }

    fn generate_struct_token_stream(&self) -> proc_macro2::TokenStream {
        let name = format_ident!("{}", self.struct_name);
        let fields: Vec<proc_macro2::TokenStream> = self
            .witness_values
            .iter()
            .map(|field| {
                let field_name = format_ident!("{}", field.struct_rust_field);
                let field_type = field.rust_type.to_type_token_stream();

                quote! { pub #field_name: #field_type }
            })
            .collect();

        quote! {
            #[derive(Debug, Clone, PartialEq, Eq)]
            pub struct #name {
                #(#fields),*
            }
        }
    }

    fn generate_schema(&self) -> Vec<proc_macro2::TokenStream> {
        let mut fields: Vec<_> = self.witness_values.iter().collect();
        fields.sort_unstable_by(|a, b| a.witness_simf_name.cmp(&b.witness_simf_name));

        fields
            .into_iter()
            .map(|field| {
                let name = &field.witness_simf_name;
                let key_constructor = &field.key_constructor;
                let ty = field.rust_type.generate_simplicity_type_construction();

                quote! { (TemplateProgramWitness::#key_constructor(#name), #ty) }
            })
            .collect()
    }

    fn generate_default_mapping(&self) -> proc_macro2::TokenStream {
        let name = format_ident!("{}", self.struct_name);
        let fields: Vec<proc_macro2::TokenStream> = self
            .witness_values
            .iter()
            .map(|field| {
                let field_name = format_ident!("{}", field.struct_rust_field);
                let field_default_value = field.rust_type.get_default_value();
                quote! { #field_name: #field_default_value }
            })
            .collect();

        quote! {
            #name {
                #(#fields),*
            }
        }
    }

    #[inline]
    fn construct_witness_tuples(
        &self,
        struct_name: &Ident,
        alloc_type: AllocationType,
    ) -> Vec<proc_macro2::TokenStream> {
        self.witness_values
            .iter()
            .map(|wit_field| wit_field.to_token_stream(struct_name, alloc_type))
            .collect()
    }

    /// Generate conversion code from Arguments/WitnessValues back to struct fields.
    /// Returns a tuple of (`extraction_code`, `struct_initialization_code`).
    fn generate_from_args_conversion_with_param_name(
        &self,
        param_name: &str,
    ) -> (proc_macro2::TokenStream, proc_macro2::TokenStream) {
        let param_ident = format_ident!("{}", param_name);
        let field_extractions: Vec<proc_macro2::TokenStream> = self
            .witness_values
            .iter()
            .map(|field| {
                let field_name = &field.struct_rust_field;
                let witness_name = &field.witness_simf_name;
                let extraction =
                    field
                        .rust_type
                        .generate_from_value_extraction(&param_ident, witness_name, &field.key_constructor);

                quote! {
                    let #field_name = #extraction;
                }
            })
            .collect();

        let field_names: Vec<proc_macro2::Ident> = self
            .witness_values
            .iter()
            .map(|field| format_ident!("{}", field.struct_rust_field))
            .collect();

        let extractions = quote! {
            #(#field_extractions)*
        };

        let struct_init = quote! {
            Self {
                #(#field_names),*
            }
        };

        (extractions, struct_init)
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::types::TypeConstructible;
    use simplicityhl::{ResolvedType, TemplateProgramWitness};

    use super::WitnessStruct;

    #[test]
    fn schema_is_independent_of_metadata_order() {
        let metadata = [
            (TemplateProgramWitness::witness_from_str("Z"), ResolvedType::u16()),
            (TemplateProgramWitness::witness_from_str("A"), ResolvedType::boolean()),
            (TemplateProgramWitness::witness_from_str("M"), ResolvedType::u32()),
        ];

        let key_constructor = quote::format_ident!("witness_from_str");
        let iter = metadata.iter().map(|(name, ty)| (name, ty));

        let mut fields = WitnessStruct {
            struct_name: quote::format_ident!("SeededFields"),
            witness_values: WitnessStruct::generate_witness_fields(iter, &key_constructor, "Witness").unwrap(),
        };

        let schema = |fields: &WitnessStruct| -> String {
            fields
                .generate_schema()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        let ideal_schema = schema(&fields);

        fields.witness_values.reverse();
        assert_eq!(ideal_schema, schema(&fields));

        let (idx_a, idx_m, idx_z) = (
            ideal_schema.find("\"A\"").unwrap(),
            ideal_schema.find("\"M\"").unwrap(),
            ideal_schema.find("\"Z\"").unwrap(),
        );
        assert!(idx_a < idx_m && idx_m < idx_z);
    }

    #[test]
    fn witnesses_without_a_field_name_are_rejected() {
        let key_constructor = quote::format_ident!("witness_from_str");

        for (names, message) in [
            (vec!["TYPE"], "Witness 'TYPE' becomes the Rust keyword 'type'"),
            (
                vec!["Ab", "AB"],
                "Witness names 'Ab' and 'AB' both become the field 'ab'",
            ),
        ] {
            let metadata: Vec<_> = names
                .into_iter()
                .map(|name| (TemplateProgramWitness::witness_from_str(name), ResolvedType::u8()))
                .collect();
            let iter = metadata.iter().map(|(name, ty)| (name, ty));

            let error = WitnessStruct::generate_witness_fields(iter, &key_constructor, "Witness")
                .err()
                .unwrap();

            assert!(error.to_string().starts_with(message), "{error}");
        }
    }
}
