use std::fmt::{self, Display};

use proc_macro2::Ident;
use quote::format_ident;

/// A contract's name, derived from its file name. The Rust names of the generated code derive
/// from the contract name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractName(String);

impl ContractName {
    /// Prepares a contract name from a file name, for use as a Rust module and identifier.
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
    /// - `"MyContract"` -> `"mycontract"`
    /// - `"My-Contract-V2"` -> `"my_contract_v2"`
    /// - `"123Invalid"` -> `"_123invalid"`
    /// - `"valid_name"` -> `"valid_name"`
    pub fn new(name: &str) -> std::io::Result<Self> {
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

        Ok(Self(result))
    }

    /// The contract's struct name in `PascalCase`, keeping a leading underscore: `_9_lives` is
    /// `_9Lives`.
    #[must_use]
    pub fn struct_name(&self) -> String {
        let starts_with_underscore = self.0.starts_with('_');
        let words: Vec<String> = self
            .0
            .split('_')
            .filter(|w| !w.is_empty())
            .map(|word| {
                let mut chars = word.chars();

                match chars.next() {
                    None => String::new(),
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                }
            })
            .collect();

        let joined = words.join("");

        if starts_with_underscore {
            format!("_{joined}")
        } else {
            joined
        }
    }

    /// The program wrapper, `{StructName}Program`.
    #[must_use]
    pub fn program_ident(&self) -> Ident {
        format_ident!("{}Program", self.struct_name())
    }

    /// The module `include_simf!` generates, `derived_{name}`.
    #[must_use]
    pub fn module_ident(&self) -> Ident {
        format_ident!("derived_{}", self.0)
    }

    /// The source constant, `{NAME}_CONTRACT_SOURCE`.
    #[must_use]
    pub fn source_const_ident(&self) -> Ident {
        format_ident!("{}_CONTRACT_SOURCE", self.0.to_uppercase())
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

impl Display for ContractName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_names_preserve_a_leading_identifier_underscore() {
        assert_eq!(ContractName::new("_9_lives").unwrap().struct_name(), "_9Lives");
    }
}
