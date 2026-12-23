use std::fmt::Write;
use std::path::Path;
use std::process::Command;

use toml_edit::{InlineTable, Value};

use crate::ArtifactsResolver;
use crate::config::dependency::Dependency;
use crate::error::TomlEditError;

/// The bare token that resolves to the `SimplicityHL` standard library.
const STD_ALIAS: &str = "std";

/// The repository backing [`STD_ALIAS`].
const STD_URL: &str = "https://github.com/BlockstreamResearch/simplicityhl-std.git";

/// A dependency as given to `simplex add`.
pub(super) struct DependencyArg {
    pub alias: String,
    pub source: Source,
}

pub(super) enum Source {
    Git { url: String, tag: Option<String> },
    Path(String),
}

impl DependencyArg {
    /// Parses a raw CLI token into a [`DependencyArg`].
    ///
    /// Accepted forms:
    /// - `std`: Shorthand for [`STD_URL`], pinned to its latest release tag.
    /// - `<source>`: The alias is derived from the last path segment of the source,
    ///   with a trailing `.git` stripped, and turned into an identifier (`my-lib` becomes `my_lib`).
    /// - `<alias>=<source>`: Both parts must be non-empty, and the alias must be an identifier.
    ///
    /// A `=` inside a URL is a part of the source.
    ///
    /// The source is then classified as [`Source::Git`] or [`Source::Path`] based on
    /// its scheme or `.git` suffix.
    ///
    /// # Errors
    /// - `TomlEditError::MalformedDep`: If either side of `<alias>=<source>` is empty,
    ///   if the alias cannot be derived from the source (e.g. the source contains
    ///   no non-empty path segment), or if a git URL has no repository path.
    /// - `TomlEditError::InvalidAlias`: If the given alias isn't an identifier, or is a keyword.
    /// - `TomlEditError::RemoteTags` / `TomlEditError::NoTags`: If `raw` is `std` and
    ///   its latest tag cannot be resolved.
    pub(super) fn parse(raw: &str) -> Result<Self, TomlEditError> {
        if raw == STD_ALIAS {
            return Self::std();
        }

        let malformed = || TomlEditError::MalformedDep(Dependency::redact_credentials(raw));
        let explicit = raw.split_once('=').filter(|(alias, _)| !alias.contains("://"));
        let (alias, source_str) = match explicit {
            Some((a, s)) if !a.is_empty() && !s.is_empty() => (Self::check_alias(a)?, s),
            Some(_) => return Err(malformed()),
            None => (Self::derive_alias(raw)?, raw),
        };

        let source = Self::classify_source(source_str);

        if matches!(&source, Source::Git { url, .. } if ArtifactsResolver::repo_name(url).is_none()) {
            return Err(malformed());
        }

        Ok(Self { alias, source })
    }

    /// Renders the dependency as the inline table written under `[dependencies]`.
    #[must_use]
    pub(super) fn to_inline(&self) -> InlineTable {
        let mut inline = InlineTable::new();

        match &self.source {
            Source::Git { url, tag } => {
                inline.insert("git", Value::from(url.as_str()));

                if let Some(tag) = tag {
                    inline.insert("tag", Value::from(tag.as_str()));
                }
            }
            Source::Path(p) => {
                inline.insert("path", Value::from(p.as_str()));
            }
        }

        inline
    }

    /// Makes a relative `path` source given from `base_dir` relative to `root_dir`, where
    /// `simplex build` resolves the path.
    pub(super) fn rebase(&mut self, base_dir: &Path, root_dir: &Path) {
        let Source::Path(path) = &mut self.source else {
            return;
        };

        if Path::new(path.as_str()).is_absolute() {
            return;
        }

        let absolute = ArtifactsResolver::normalize(&base_dir.join(path.as_str()));
        let root = ArtifactsResolver::normalize(root_dir);

        if let Some(relative) = pathdiff::diff_paths(absolute, root) {
            *path = relative.to_string_lossy().into_owned();
        }
    }

    /// Formats a batch of dependencies as a bracketed, one-per-line list, without the credentials
    /// in their URLs.
    #[must_use]
    pub(super) fn format_batch(args: &[Self]) -> String {
        if args.is_empty() {
            return "[]".to_owned();
        }

        let mut out = String::from("[");

        for (index, arg) in args.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }

            let source = Dependency::redact_credentials(&arg.to_inline().to_string());
            let _ = write!(out, "\n    {} = {source}", arg.alias);
        }

        out.push_str("\n]");

        out
    }

    /// Builds the dependency on the standard library, pinned to the newest tag currently
    /// published by [`STD_URL`].
    fn std() -> Result<Self, TomlEditError> {
        let tag = Self::latest_tag(STD_URL)?;

        Ok(Self {
            alias: STD_ALIAS.to_owned(),
            source: Source::Git {
                url: STD_URL.to_owned(),
                tag: Some(tag),
            },
        })
    }

    /// Returns the highest release tag advertised by the remote at `url`.
    ///
    /// # Errors
    /// - `TomlEditError::RemoteTags`: If `git ls-remote` cannot be run, exits non-zero,
    ///   or emits non-UTF-8 output.
    /// - `TomlEditError::NoTags`: If the remote advertises no release tag.
    fn latest_tag(url: &str) -> Result<String, TomlEditError> {
        let failed = |reason: String| TomlEditError::RemoteTags {
            url: url.to_owned(),
            reason,
        };

        let output = Command::new("git")
            .args(["ls-remote", "--tags", "--refs", "--sort=-v:refname", url])
            .output()
            .map_err(|err| failed(err.to_string()))?;

        if !output.status.success() {
            return Err(failed(String::from_utf8_lossy(&output.stderr).trim().to_owned()));
        }

        let stdout = String::from_utf8(output.stdout).map_err(|err| failed(err.to_string()))?;

        stdout
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(_, reference)| reference.strip_prefix("refs/tags/"))
            // skip pre-releases
            .find(|tag| !tag.contains('-'))
            .map(str::to_owned)
            .ok_or_else(|| TomlEditError::NoTags(url.to_owned()))
    }

    /// Derives a default alias from a source string by taking its last non-empty
    /// path segment and stripping a trailing `.git`. Invalid characters become `_`, and a `_` is added
    /// before a leading digit or after a keyword.
    ///
    /// # Errors
    /// - `TomlEditError::MalformedDep`: If `source` contains no non-empty path segment
    ///   (e.g. an empty string or one consisting only of separators).
    fn derive_alias(source: &str) -> Result<String, TomlEditError> {
        let last = source
            .rsplit(['/', '\\'])
            .find(|s| !s.is_empty())
            .ok_or_else(|| TomlEditError::MalformedDep(source.to_owned()))?;

        let mut alias: String = last
            .trim_end_matches(".git")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();

        if alias.is_empty() || alias.starts_with(|c: char| c.is_ascii_digit()) {
            alias.insert(0, '_');
        }

        if simplicityhl::lexer::is_keyword(&alias) {
            alias.push('_');
        }

        Ok(alias)
    }

    /// Returns `alias` if `simplex build` accepts the alias: an ASCII identifier that isn't a keyword.
    fn check_alias(alias: &str) -> Result<String, TomlEditError> {
        let is_identifier = alias.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && alias.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');

        if !is_identifier || simplicityhl::lexer::is_keyword(alias) {
            return Err(TomlEditError::InvalidAlias(alias.to_owned()));
        }

        Ok(alias.to_owned())
    }

    /// Classifies a source string as [`Source::Git`] if it carries a recognised
    /// scheme (`http`, `https`, `git`, `ssh`) or ends in `.git`, otherwise as
    /// [`Source::Path`]. The `.git` check is case-insensitive.
    fn classify_source(s: &str) -> Source {
        let git_ext = std::path::Path::new(s)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("git"));

        if s.starts_with("http://")
            || s.starts_with("https://")
            || s.starts_with("git://")
            || s.starts_with("ssh://")
            || git_ext
        {
            Source::Git {
                url: s.to_owned(),
                tag: None,
            }
        } else {
            Source::Path(s.to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_aliases_are_identifiers() {
        for (source, alias) in [
            ("https://github.com/org/simplicityhl-std.git", "simplicityhl_std"),
            ("../libs/my.lib", "my_lib"),
            ("../2fa", "_2fa"),
            ("../match", "match_"),
        ] {
            assert_eq!(DependencyArg::parse(source).unwrap().alias, alias);
        }
    }

    #[test]
    fn equals_sign_in_a_url_is_not_a_separator() {
        let url = "https://user:token=@example.com/a.git";

        for (raw, alias) in [(url.to_owned(), "a"), (format!("lib={url}"), "lib")] {
            let arg = DependencyArg::parse(&raw).unwrap();

            assert_eq!(arg.alias, alias);
            assert!(matches!(arg.source, Source::Git { url: parsed, .. } if parsed == url));
        }
    }

    #[test]
    fn git_urls_without_a_repository_path_are_rejected() {
        for raw in [
            "https://user:token@example.com",
            "https://user:token@example.com/",
            "lib=https://user:token@example.com",
        ] {
            let error = DependencyArg::parse(raw).err().unwrap().to_string();

            assert!(error.contains("malformed dependency"), "{error}");
            assert!(!error.contains("token"), "{error}");
        }
    }

    #[test]
    fn invalid_explicit_aliases_are_rejected() {
        for raw in ["my-lib=../lib", "2fa=../lib", "crate=../lib"] {
            assert!(
                matches!(DependencyArg::parse(raw), Err(TomlEditError::InvalidAlias(_))),
                "{raw}"
            );
        }
    }
}
