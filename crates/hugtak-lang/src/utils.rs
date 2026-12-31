//! Shared language detection and parser dispatch utilities.

use std::fmt;
use std::path::Path;

use crate::java::{self, CompilationUnit, JavaParseError};

/// A source language supported by this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// The Java programming language.
    Java,
}

impl Language {
    /// Returns the canonical command-line name of this language.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Java => "java",
        }
    }
}

/// Errors raised while selecting a language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguageError {
    /// An explicitly requested language is not supported.
    UnsupportedLanguage(String),
    /// No explicit language or recognizable file extension was available.
    CannotInferLanguage,
    /// The file extension does not identify a supported language.
    UnsupportedExtension(String),
    /// The input path has no extension.
    MissingExtension,
}

impl fmt::Display for LanguageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedLanguage(language) => {
                write!(f, "unsupported language '{language}' (available: java)")
            }
            Self::CannotInferLanguage => {
                write!(
                    f,
                    "cannot infer the language without a file name; specify it explicitly"
                )
            }
            Self::UnsupportedExtension(extension) => write!(
                f,
                "cannot infer a supported language from '.{extension}'; specify it explicitly"
            ),
            Self::MissingExtension => {
                write!(
                    f,
                    "input file has no extension; specify the language explicitly"
                )
            }
        }
    }
}

impl std::error::Error for LanguageError {}

/// A parsed compilation unit from one of the supported languages.
#[derive(Debug)]
pub enum ParsedUnit {
    /// A Java compilation unit.
    Java(CompilationUnit),
}

/// An error returned by a language parser.
#[derive(Debug)]
pub enum ParseSourceError {
    /// A Java syntax error.
    Java(JavaParseError),
}

impl fmt::Display for ParseSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Java(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ParseSourceError {}

/// Selects a language from an explicit name or, when absent, a file extension.
///
/// Standard input has no extension and therefore requires an explicit language.
pub fn resolve_language(
    explicit: Option<&str>,
    input_path: Option<&Path>,
) -> Result<Language, LanguageError> {
    if let Some(language) = explicit {
        return match language.to_ascii_lowercase().as_str() {
            "java" => Ok(Language::Java),
            _ => Err(LanguageError::UnsupportedLanguage(language.to_owned())),
        };
    }

    let Some(path) = input_path.filter(|path| *path != Path::new("-")) else {
        return Err(LanguageError::CannotInferLanguage);
    };

    match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) if extension.eq_ignore_ascii_case("java") => Ok(Language::Java),
        Some(extension) => Err(LanguageError::UnsupportedExtension(extension.to_owned())),
        None => Err(LanguageError::MissingExtension),
    }
}

/// Dispatches source text to the parser for the selected language.
pub fn parse_source(language: Language, source: &str) -> Result<ParsedUnit, ParseSourceError> {
    match language {
        Language::Java => java::parse(source)
            .map(ParsedUnit::Java)
            .map_err(ParseSourceError::Java),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_java_case_insensitively_from_extension() {
        assert_eq!(
            resolve_language(None, Some(Path::new("Example.JAVA"))).unwrap(),
            Language::Java
        );
    }

    #[test]
    fn explicit_language_takes_precedence_over_extension() {
        assert_eq!(
            resolve_language(Some("JAVA"), Some(Path::new("Example.txt"))).unwrap(),
            Language::Java
        );
    }

    #[test]
    fn requires_explicit_language_for_stdin() {
        assert_eq!(
            resolve_language(None, None),
            Err(LanguageError::CannotInferLanguage)
        );
    }

    #[test]
    fn rejects_unknown_extensions_and_languages() {
        assert_eq!(
            resolve_language(None, Some(Path::new("Example.kt"))),
            Err(LanguageError::UnsupportedExtension("kt".to_owned()))
        );
        assert_eq!(
            resolve_language(Some("kotlin"), None),
            Err(LanguageError::UnsupportedLanguage("kotlin".to_owned()))
        );
    }

    #[test]
    fn dispatches_to_java_parser() {
        let parsed = parse_source(Language::Java, "class Dispatch {}").unwrap();
        assert!(matches!(parsed, ParsedUnit::Java(_)));
    }
}
