use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::str::FromStr;

use proc_macro2::Span;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{Expr, ExprLit, Ident, Lit, LitStr, Token};

use smplx_sdk::target::TargetKind;

use super::contract_name::ContractName;

/// The arguments of `include_simf!("path.simf", target = "elements")`.
pub struct IncludeSimfArgs {
    path_literal: String,
    pub(crate) target: TargetKind,
}

pub struct SimfContent {
    pub content: String,
    pub contract_name: ContractName,
}

impl Parse for IncludeSimfArgs {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let expr = input.parse::<Expr>()?;
        let path_literal = match expr {
            Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) => Ok(s.value()),
            _ => Err(syn::Error::new(expr.span(), "Expected string literal")),
        }?;

        let missing_target = || {
            syn::Error::new(
                input.span(),
                "Expected a target: `include_simf!(\"path.simf\", target = \"elements\")` or `target = \"bitcoin\"`",
            )
        };

        input.parse::<Token![,]>().map_err(|_| missing_target())?;

        let key = input.parse::<Ident>().map_err(|_| missing_target())?;
        if key != "target" {
            return Err(missing_target());
        }

        input.parse::<Token![=]>()?;

        let value = input.parse::<LitStr>()?;
        let target = value
            .value()
            .parse::<TargetKind>()
            .map_err(|e| syn::Error::new(value.span(), e))?;

        input.parse::<Option<Token![,]>>()?;

        Ok(Self { path_literal, target })
    }
}

impl IncludeSimfArgs {
    #[inline]
    fn validate_path(&self) -> syn::Result<PathBuf> {
        let mut path = PathBuf::from_str(&self.path_literal).unwrap();

        if !path.is_absolute() {
            let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").map_err(|_| {
                syn::Error::new(
                    proc_macro2::Span::call_site(),
                    "CARGO_MANIFEST_DIR not set - macro must be used within a Cargo workspace",
                )
            })?;

            let mut path_local = PathBuf::from(manifest_dir);
            path_local.push(&self.path_literal);

            path = path_local;
        }

        if !path.is_file() {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                format!(
                    "File not found, look path: '{}', is file: '{}', canonical: '{:?}'",
                    path.display(),
                    path.is_file(),
                    path.canonicalize()
                ),
            ));
        }
        Ok(path)
    }
}

impl SimfContent {
    /// Evaluates the path expression and extracts Simf content.
    ///
    /// # Errors
    /// Returns a `syn::Error` if the path is invalid or the file cannot be read.
    pub fn new(args: &IncludeSimfArgs) -> syn::Result<Self> {
        let path = args.validate_path()?;

        Self::extract_content_from_path(&path).map_err(|e| syn::Error::new(Span::call_site(), e))
    }

    /// Extracts the contract content from the path and prepares the contract name.
    ///
    /// # Errors
    /// Returns a `std::io::Error` if the file cannot be opened or the contract name cannot be prepared.
    pub fn extract_content_from_path(path: &PathBuf) -> std::io::Result<SimfContent> {
        let contract_name = {
            let name = path
                .file_prefix()
                .ok_or(std::io::Error::other(format!(
                    "No file prefix in file: '{}'",
                    path.display()
                )))?
                .to_string_lossy();

            ContractName::new(name.as_ref())?
        };

        let mut content = String::new();
        let mut file = File::open(path)?;

        file.read_to_string(&mut content)?;

        Ok(SimfContent { content, contract_name })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn include_simf_needs_a_known_target() {
        let parse = |args: &str| syn::parse_str::<IncludeSimfArgs>(args).map(|path| path.target);

        assert_eq!(
            parse(r#""p2pk.simf", target = "bitcoin""#).unwrap(),
            TargetKind::Bitcoin
        );
        assert!(parse(r#""p2pk.simf""#).is_err());
        assert!(parse(r#""p2pk.simf", target = "liquid""#).is_err());
    }
}
