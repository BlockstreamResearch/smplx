use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::str::FromStr;

use proc_macro2::Span;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{Expr, ExprLit, Ident, Lit, LitStr, Token};

use smplx_sdk::target::TargetKind;

/// The arguments of `include_simf!("path.simf", target = "elements")`.
pub struct SynFilePath {
    path_literal: String,
    pub(crate) target: TargetKind,
}

pub struct SimfContent {
    pub content: String,
    pub contract_name: String,
}

impl Parse for SynFilePath {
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

impl SynFilePath {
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
    pub fn new(syn_file_path: &SynFilePath) -> syn::Result<Self> {
        let path = syn_file_path.validate_path()?;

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

            Self::prepare_contract_name(name.as_ref())?
        };

        let mut content = String::new();
        let mut x = File::open(path)?;

        x.read_to_string(&mut content)?;

        Ok(SimfContent { content, contract_name })
    }

    /// Prepares a contract name for use as a Rust module/identifier.
    ///
    /// Converts the input to a valid lowercase Rust identifier by:
    /// - Trimming whitespace
    /// - Converting to lowercase
    /// - Replacing invalid characters with underscores
    /// - Ensuring it starts with a letter or underscore (not a digit)
    /// - Validating it's not a reserved keyword
    ///
    /// # Errors
    /// Returns an `std::io::Error` if:
    /// - The contract name is empty after trimming.
    /// - The contract name is a reserved Rust keyword.
    /// - The contract name is not a valid Rust identifier.
    ///
    /// # Examples
    /// - `"MyContract"` → `"mycontract"`
    /// - `"My-Contract-V2"` → `"my_contract_v2"`
    /// - `"123Invalid"` → Error (starts with digit)
    /// - `"valid_name"` → `"valid_name"`
    pub fn prepare_contract_name(name: &str) -> std::io::Result<String> {
        let trimmed = name.trim_matches(|c: char| c.is_whitespace());

        if trimmed.is_empty() {
            return Err(std::io::Error::other("Contract name cannot be empty"));
        }

        let mut result = trimmed.to_lowercase();

        result = result
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' })
            .collect();

        while result.contains("__") {
            result = result.replace("__", "_");
        }

        result = result.trim_matches('_').to_string();

        if result.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            result = format!("_{result}");
        }

        if Self::is_reserved_keyword(&result) {
            return Err(std::io::Error::other(format!(
                "Contract name '{result}' is a reserved Rust keyword"
            )));
        }

        if !Self::is_valid_rust_identifier(&result) {
            return Err(std::io::Error::other(format!(
                "Contract name '{result}' is not a valid Rust identifier"
            )));
        }

        Ok(result)
    }

    /// Checks if a string is a valid Rust identifier
    #[inline]
    fn is_valid_rust_identifier(s: &str) -> bool {
        if s.is_empty() {
            return false;
        }

        let first = s.chars().next().unwrap();

        // First char must be letter or underscore
        if !first.is_alphabetic() && first != '_' {
            return false;
        }

        s.chars().all(|c| c.is_alphanumeric() || c == '_')
    }

    /// Checks if a string is a Rust reserved keyword (only checks keywords, not format)
    ///
    /// This function validates against Rust's actual reserved keywords.
    /// Valid identifiers like "hello" will return false (not a keyword).
    #[inline]
    fn is_reserved_keyword(s: &str) -> bool {
        syn::parse_str::<syn::Ident>(s).is_err()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn include_simf_needs_a_known_target() {
        let parse = |args: &str| syn::parse_str::<SynFilePath>(args).map(|path| path.target);

        assert_eq!(
            parse(r#""p2pk.simf", target = "bitcoin""#).unwrap(),
            TargetKind::Bitcoin
        );
        assert!(parse(r#""p2pk.simf""#).is_err());
        assert!(parse(r#""p2pk.simf", target = "liquid""#).is_err());
    }
}
