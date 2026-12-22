use std::fmt::Display;

use quote::quote;

use simplicityhl::ResolvedType;

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum RustType {
    Bool,
    U1,
    U2,
    U4,
    U8,
    U16,
    U32,
    U64,
    U128,
    U256Array,
    Array(Box<RustType>, usize),
    Tuple(Vec<RustType>),
    Either(Box<RustType>, Box<RustType>),
    Option(Box<RustType>),
    List(Box<RustType>, usize),
}

#[derive(Debug, Clone, Copy)]
enum RustTypeContext {
    Root,
    Array,
    Tuple,
    EitherLeft,
    EitherRight,
    Option,
    List,
}

#[derive(Debug, Clone, Copy, Default)]
pub enum AllocationType {
    #[default]
    Copy,
    Move,
}

impl Display for RustTypeContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let str = match self {
            RustTypeContext::Root => "root element".to_string(),
            RustTypeContext::Array => "array element".to_string(),
            RustTypeContext::Tuple => "tuple element".to_string(),
            RustTypeContext::EitherLeft => "left either branch".to_string(),
            RustTypeContext::EitherRight => "right either branch".to_string(),
            RustTypeContext::Option => "option element".to_string(),
            RustTypeContext::List => "list element".to_string(),
        };
        write!(f, "{str}")
    }
}

impl RustTypeContext {
    fn is_deref_needed(&self) -> bool {
        match self {
            RustTypeContext::Tuple | RustTypeContext::Root => false,
            RustTypeContext::Array
            | RustTypeContext::EitherLeft
            | RustTypeContext::EitherRight
            | RustTypeContext::Option
            | RustTypeContext::List => true,
        }
    }
}

impl RustType {
    pub fn from_resolved_type(ty: &ResolvedType) -> syn::Result<Self> {
        use simplicityhl::types::{TypeInner, UIntType};

        match ty.as_inner() {
            TypeInner::Boolean => Ok(RustType::Bool),
            TypeInner::UInt(uint_ty) => match uint_ty {
                UIntType::U1 => Ok(RustType::U1),
                UIntType::U2 => Ok(RustType::U2),
                UIntType::U4 => Ok(RustType::U4),
                UIntType::U8 => Ok(RustType::U8),
                UIntType::U16 => Ok(RustType::U16),
                UIntType::U32 => Ok(RustType::U32),
                UIntType::U64 => Ok(RustType::U64),
                UIntType::U128 => Ok(RustType::U128),
                UIntType::U256 => Ok(RustType::U256Array),
            },
            TypeInner::Either(left, right) => {
                let left_ty = Self::from_resolved_type(left)?;
                let right_ty = Self::from_resolved_type(right)?;
                Ok(RustType::Either(Box::new(left_ty), Box::new(right_ty)))
            }
            TypeInner::Option(inner) => {
                let inner_ty = Self::from_resolved_type(inner)?;
                Ok(RustType::Option(Box::new(inner_ty)))
            }
            TypeInner::Tuple(elements) => {
                let element_types: syn::Result<Vec<_>> = elements.iter().map(|e| Self::from_resolved_type(e)).collect();
                Ok(RustType::Tuple(element_types?))
            }
            TypeInner::Array(element, size) => {
                let element_ty = Self::from_resolved_type(element)?;
                Ok(RustType::Array(Box::new(element_ty), *size))
            }
            TypeInner::List(element, size) => {
                let element_ty = Self::from_resolved_type(element)?;
                Ok(RustType::List(Box::new(element_ty), size.get()))
            }
            _ => Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                format!("the type '{ty}' has no Rust bindings"),
            )),
        }
    }

    pub fn get_default_value(&self) -> proc_macro2::TokenStream {
        match self {
            RustType::Bool
            | RustType::U1
            | RustType::U2
            | RustType::U4
            | RustType::U8
            | RustType::U16
            | RustType::U32
            | RustType::U64
            | RustType::U128
            | RustType::Option(_)
            | RustType::List(..) => quote! { Default::default() },
            RustType::U256Array => quote! { [Default::default(); 32] },
            RustType::Array(element, _size) => {
                let element_ty = element.get_default_value();
                quote! { std::array::from_fn(|_| #element_ty) }
            }
            RustType::Tuple(elements) => {
                let element_types: Vec<_> = elements.iter().map(RustType::get_default_value).collect();
                quote! { (#(#element_types,)*) }
            }
            RustType::Either(left, _) => {
                let left_ty = left.get_default_value();
                quote! { simplex::either::Either::Left(#left_ty) }
            }
        }
    }

    /// Generate the Rust type as a `TokenStream` for struct field declarations
    pub fn to_type_token_stream(&self) -> proc_macro2::TokenStream {
        match self {
            RustType::Bool => quote! { bool },
            RustType::U1 | RustType::U2 | RustType::U4 | RustType::U8 => quote! { u8 },
            RustType::U16 => quote! { u16 },
            RustType::U32 => quote! { u32 },
            RustType::U64 => quote! { u64 },
            RustType::U128 => quote! { u128 },
            RustType::U256Array => quote! { [u8; 32] },
            RustType::Array(element, size) => {
                let element_ty = element.to_type_token_stream();
                quote! { [#element_ty; #size] }
            }
            RustType::Tuple(elements) => {
                let element_types: Vec<_> = elements.iter().map(RustType::to_type_token_stream).collect();
                quote! { (#(#element_types,)*) }
            }
            RustType::Either(left, right) => {
                let left_ty = left.to_type_token_stream();
                let right_ty = right.to_type_token_stream();
                quote! { simplex::either::Either<#left_ty, #right_ty> }
            }
            RustType::Option(inner) => {
                let inner_ty = inner.to_type_token_stream();
                quote! { Option<#inner_ty> }
            }
            RustType::List(element, _size) => {
                let element_ty = element.to_type_token_stream();
                quote! { Vec<#element_ty> }
            }
        }
    }

    pub fn generate_to_simplicity_conversion(
        &self,
        value_expr: &proc_macro2::TokenStream,
        alloc_type: AllocationType,
    ) -> proc_macro2::TokenStream {
        self.generate_to_simplicity_conversion_inner(value_expr, alloc_type, None)
    }

    pub fn generate_simplicity_type_construction(&self) -> proc_macro2::TokenStream {
        match self {
            RustType::Bool => {
                quote! { ResolvedType::boolean() }
            }
            RustType::U1
            | RustType::U2
            | RustType::U4
            | RustType::U8
            | RustType::U16
            | RustType::U32
            | RustType::U64
            | RustType::U128 => {
                let constructor = quote::format_ident!("{}", self.uint_variant().to_string().to_lowercase());
                quote! { ResolvedType::#constructor() }
            }
            RustType::U256Array => {
                quote! { ResolvedType::u256() }
            }
            RustType::Array(element, size) => {
                let elem_ty = element.generate_simplicity_type_construction();
                quote! { ResolvedType::array(#elem_ty, #size) }
            }
            RustType::Tuple(elements) => {
                let elem_types: Vec<_> = elements
                    .iter()
                    .map(RustType::generate_simplicity_type_construction)
                    .collect();
                quote! { ResolvedType::tuple([#(#elem_types),*]) }
            }
            RustType::Either(left, right) => {
                let left_ty = left.generate_simplicity_type_construction();
                let right_ty = right.generate_simplicity_type_construction();
                quote! { ResolvedType::either(#left_ty, #right_ty) }
            }
            RustType::Option(inner) => {
                let inner_ty = inner.generate_simplicity_type_construction();
                quote! { ResolvedType::option(#inner_ty) }
            }
            RustType::List(element, size) => {
                let elem_ty = element.generate_simplicity_type_construction();
                quote! { ResolvedType::list(#elem_ty, NonZeroPow2Usize::new(#size).expect("a list bound is a power of two")) }
            }
        }
    }

    pub fn generate_from_value_extraction(
        &self,
        args_expr: &proc_macro2::Ident,
        witness_name: &str,
        key_constructor: &proc_macro2::Ident,
    ) -> proc_macro2::TokenStream {
        let initial_arg_name = quote! { value };
        let expected_type = self.generate_simplicity_type_construction();
        let get_witness_expr_tokens = quote! {
            let witness_name = TemplateProgramWitness::#key_constructor(#witness_name);
            let #initial_arg_name = #args_expr
                .get(&witness_name)
                .ok_or_else(|| format!("Missing witness: {}", #witness_name))?;
            let expected_type = #expected_type;

            if !#initial_arg_name.is_of_type(&expected_type) {
                return Err(format!(
                    "Wrong type for {}: expected {}, got {}",
                    #witness_name,
                    expected_type,
                    #initial_arg_name.ty()
                ));
            }
        };
        let expand_value_extraction =
            self.generate_value_extraction_from_expr(&initial_arg_name, RustTypeContext::Root);

        quote! {
            {
                #get_witness_expr_tokens
                #expand_value_extraction
            }
        }
    }

    fn generate_to_simplicity_conversion_inner(
        &self,
        value_expr: &proc_macro2::TokenStream,
        alloc_type: AllocationType,
        prev_type: Option<RustTypeContext>,
    ) -> proc_macro2::TokenStream {
        let deref = {
            if let Some(type_context) = prev_type
                && type_context.is_deref_needed()
                && let AllocationType::Copy = alloc_type
            {
                quote! { * }
            } else {
                quote! {}
            }
        };
        match self {
            RustType::Bool => {
                quote! { Value::from(#deref #value_expr) }
            }
            RustType::U1 | RustType::U2 | RustType::U4 => {
                // These widths don't fill their Rust type, so a value can be out of range
                let variant = self.uint_variant().to_string();
                let constructor = quote::format_ident!("{}", variant.to_lowercase());
                let bits = &variant[1..];
                let name = variant.to_lowercase();

                quote! {
                    Value::from(UIntValue::#constructor(#deref #value_expr).unwrap_or_else(|_| {
                        panic!("A {} holds {} bit(s), got {}", #name, #bits, #value_expr)
                    }))
                }
            }
            RustType::U8 | RustType::U16 | RustType::U32 | RustType::U64 | RustType::U128 => {
                let variant = self.uint_variant();
                quote! { Value::from(UIntValue::#variant(#deref #value_expr)) }
            }
            RustType::U256Array => {
                quote! { Value::from(UIntValue::U256(U256::from_byte_array(#deref #value_expr))) }
            }
            RustType::Array(element, _size) => {
                let element_conversion = element.generate_to_simplicity_conversion_inner(
                    &quote! { x },
                    alloc_type,
                    Some(RustTypeContext::Array),
                );
                let elem_ty_generation = element.generate_simplicity_type_construction();
                let elements = match alloc_type {
                    AllocationType::Copy => quote! { #value_expr.iter() },
                    // Before the 2021 edition, `array.into_iter()` iterates over references
                    AllocationType::Move => quote! { IntoIterator::into_iter(#value_expr) },
                };

                quote! { Value::array(#elements.map(|x| #element_conversion), #elem_ty_generation) }
            }
            RustType::Tuple(elements) => {
                if elements.is_empty() {
                    quote! { Value::unit() }
                } else {
                    let tuple_conversions = elements.iter().enumerate().map(|(i, elem_ty)| {
                        let idx = syn::Index::from(i);
                        let elem_expr = quote! { #value_expr.#idx };

                        elem_ty.generate_to_simplicity_conversion_inner(
                            &elem_expr,
                            alloc_type,
                            Some(RustTypeContext::Tuple),
                        )
                    });

                    quote! {
                        Value::tuple([#(#tuple_conversions),*])
                    }
                }
            }
            RustType::Either(left, right) => {
                let left_conv = left.generate_to_simplicity_conversion_inner(
                    &quote! { left_val },
                    alloc_type,
                    Some(RustTypeContext::EitherLeft),
                );
                let right_conv = right.generate_to_simplicity_conversion_inner(
                    &quote! { right_val },
                    alloc_type,
                    Some(RustTypeContext::EitherRight),
                );
                let left_ty = left.generate_simplicity_type_construction();
                let right_ty = right.generate_simplicity_type_construction();
                let access = match alloc_type {
                    AllocationType::Copy => quote! {&},
                    AllocationType::Move => quote! {},
                };

                quote! {
                    match #access #value_expr {
                        simplex::either::Either::Left(left_val) => {
                            Value::left(
                                #left_conv,
                                #right_ty
                            )
                        }
                        simplex::either::Either::Right(right_val) => {
                            Value::right(
                                #left_ty,
                                #right_conv
                            )
                        }
                    }
                }
            }
            RustType::Option(inner) => {
                let inner_conv = inner.generate_to_simplicity_conversion_inner(
                    &quote! { inner_val },
                    alloc_type,
                    Some(RustTypeContext::Option),
                );
                let inner_ty = inner.generate_simplicity_type_construction();
                let access = match alloc_type {
                    AllocationType::Copy => quote! {&},
                    AllocationType::Move => quote! {},
                };

                quote! {
                    match #access #value_expr {
                        None => {
                            Value::none(#inner_ty)
                        }
                        Some(inner_val) => {
                            Value::some(#inner_conv)
                        }
                    }
                }
            }
            RustType::List(element, size) => {
                let iter_tmp_var_name = quote! { x };
                let element_conversion = {
                    element.generate_to_simplicity_conversion_inner(
                        &iter_tmp_var_name,
                        alloc_type,
                        Some(RustTypeContext::List),
                    )
                };
                let elem_ty_generation = element.generate_simplicity_type_construction();
                let iter_expression = match alloc_type {
                    AllocationType::Copy => quote! {
                        #value_expr.iter().map(|#iter_tmp_var_name| #element_conversion).collect::<Vec<_>>()
                    },
                    AllocationType::Move => quote! {
                        #value_expr.into_iter().map(|#iter_tmp_var_name| #element_conversion).collect::<Vec<_>>()
                    },
                };

                quote! {
                    {
                        let elements = #iter_expression;
                        let non_zero_pow2_size = NonZeroPow2Usize::new(#size).expect("a list bound is a power of two");

                        assert!(elements.len() < non_zero_pow2_size.get(), "There must be fewer list elements than the bound '{}'", non_zero_pow2_size.get());

                        Value::list(elements, #elem_ty_generation, non_zero_pow2_size)
                    }
                }
            }
        }
    }

    fn generate_value_extraction_from_expr(
        &self,
        value_expr: &proc_macro2::TokenStream,
        context: RustTypeContext,
    ) -> proc_macro2::TokenStream {
        let context = format!("{context:?}");
        match self {
            RustType::Bool => quote! {
                match #value_expr.inner() {
                    simplex::simplicityhl::value::ValueInner::Boolean(b) => *b,
                    _ => return Err(format!("Wrong type for {}: expected bool", #context)),
                }
            },
            RustType::U1
            | RustType::U2
            | RustType::U4
            | RustType::U8
            | RustType::U16
            | RustType::U32
            | RustType::U64
            | RustType::U128 => {
                let variant = self.uint_variant();
                let expected = variant.to_string();

                quote! {
                    match #value_expr.inner() {
                        simplex::simplicityhl::value::ValueInner::UInt(UIntValue::#variant(v)) => *v,
                        _ => return Err(format!("Wrong type for {}: expected {}", #context, #expected)),
                    }
                }
            }
            RustType::U256Array => quote! {
                match #value_expr.inner() {
                    simplex::simplicityhl::value::ValueInner::UInt(UIntValue::U256(u256)) => u256.to_byte_array(),
                    _ => return Err(format!("Wrong type for {}: expected U256", #context)),
                }
            },
            RustType::Array(element, size) => {
                let elem_extraction =
                    element.generate_value_extraction_from_expr(&quote! { element }, RustTypeContext::Array);

                quote! {
                    match #value_expr.inner() {
                        simplex::simplicityhl::value::ValueInner::Array(arr_val) => {
                            if arr_val.len() != #size {
                                return Err(format!("Wrong array length for {}: expected {}, got {}", #context, #size, arr_val.len()));
                            }

                            let mut elements = Vec::with_capacity(#size);

                            for element in arr_val.iter() {
                                elements.push(#elem_extraction);
                            }

                            <[_; #size]>::try_from(elements).unwrap_or_else(|_| unreachable!("the length is checked above"))
                        }
                        _ => return Err(format!("Wrong type for {}: expected Array", #context)),
                    }
                }
            }
            RustType::Tuple(elements) => {
                let tuple_len = elements.len();
                let elem_extractions: Vec<_> = elements
                    .iter()
                    .enumerate()
                    .map(|(i, elem_ty)| {
                        elem_ty.generate_value_extraction_from_expr(&quote! { tuple_val[#i] }, RustTypeContext::Tuple)
                    })
                    .collect();

                quote! {
                    match #value_expr.inner() {
                        simplex::simplicityhl::value::ValueInner::Tuple(tuple_val) => {
                            if tuple_val.len() != #tuple_len {
                                return Err(format!("Wrong tuple length for {}", #context));
                            }

                            (#(#elem_extractions,)*)
                        }
                        _ => return Err(format!("Wrong type for {}: expected Tuple", #context)),
                    }
                }
            }
            RustType::Either(left, right) => {
                let left_extraction =
                    left.generate_value_extraction_from_expr(&quote! { left_val }, RustTypeContext::EitherLeft);
                let right_extraction =
                    right.generate_value_extraction_from_expr(&quote! { right_val }, RustTypeContext::EitherRight);

                quote! {
                    match #value_expr.inner() {
                        simplex::simplicityhl::value::ValueInner::Either(either_val) => {
                            match either_val {
                                simplex::either::Either::Left(left_val) => {
                                    simplex::either::Either::Left(#left_extraction)
                                }
                                simplex::either::Either::Right(right_val) => {
                                    simplex::either::Either::Right(#right_extraction)
                                }
                            }
                        }
                        _ => return Err(format!("Wrong type for {}: expected Either", #context)),
                    }
                }
            }
            RustType::Option(inner) => {
                let inner_extraction =
                    inner.generate_value_extraction_from_expr(&quote! { some_val }, RustTypeContext::Option);

                quote! {
                    match #value_expr.inner() {
                        simplex::simplicityhl::value::ValueInner::Option(opt_val) => {
                            match opt_val {
                                None => None,
                                Some(some_val) => Some(#inner_extraction),
                            }
                        }
                        _ => return Err(format!("Wrong type for {}: expected Option", #context)),
                    }
                }
            }
            RustType::List(element, _size) => {
                let iter_index = quote! { i };
                let list_name = quote! { list_value };
                let elem_extraction = element
                    .generate_value_extraction_from_expr(&quote! { #list_name[#iter_index] }, RustTypeContext::List);

                quote! {
                    match #value_expr.inner() {
                        simplex::simplicityhl::value::ValueInner::List(#list_name, non_zero_pow2_size) => {
                            let list_len = #list_name.len();

                            if list_len >= non_zero_pow2_size.get() {
                                return Err(format!("Wrong list length for {}: expected less than {}, got {}", #context, non_zero_pow2_size.get(), list_len));
                            }

                            let mut elements = Vec::with_capacity(list_len);

                            for #iter_index in 0..list_len {
                                elements.push(#elem_extraction);
                            }

                            elements
                        }
                        _ => return Err(format!("Wrong type for {}: expected List", #context)),
                    }
                }
            }
        }
    }

    /// The `UIntValue` variant of an unsigned integer type.
    fn uint_variant(&self) -> proc_macro2::Ident {
        let name = match self {
            RustType::U1 => "U1",
            RustType::U2 => "U2",
            RustType::U4 => "U4",
            RustType::U8 => "U8",
            RustType::U16 => "U16",
            RustType::U32 => "U32",
            RustType::U64 => "U64",
            RustType::U128 => "U128",
            other => unreachable!("{other:?} is not an unsigned integer type"),
        };

        quote::format_ident!("{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_code_does_not_grow_with_the_length() {
        let code_len = |size| {
            let array = RustType::Array(Box::new(RustType::U64), size);
            let ident = quote::format_ident!("values");

            [
                array.generate_to_simplicity_conversion_inner(&quote! { value }, AllocationType::Copy, None),
                array.generate_to_simplicity_conversion_inner(&quote! { value }, AllocationType::Move, None),
                array.generate_from_value_extraction(&ident, "VALUES", &ident),
            ]
            .map(|code| code.to_string().len())
        };

        assert_eq!(code_len(100), code_len(999));
    }
}
