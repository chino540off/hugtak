//! Compilation-unit headers: package and import declarations, and module
//! declarations.

use super::annotations::*;
use super::*;

pub(super) fn parse_package(pair: Pair<Rule>) -> PackageDeclaration {
    let source_span = span(&pair);
    let mut name = String::new();
    let mut annotations = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::qualified_name => name = child.as_str().to_owned(),
            Rule::annotation => annotations.push(parse_annotation(child)),
            _ => {}
        }
    }
    PackageDeclaration {
        name,
        annotations,
        span: source_span,
    }
}

pub(super) fn parse_import(pair: Pair<Rule>) -> ImportDeclaration {
    let source_span = span(&pair);
    let text = pair.as_str();
    let is_static = text.trim_start().starts_with("import static ");
    let body = text.trim().trim_start_matches("import").trim();
    let body = if is_static {
        body.trim_start_matches("static").trim()
    } else {
        body
    };
    let body = body.trim_end_matches(';').trim();
    ImportDeclaration {
        name: body.trim_end_matches(".*").to_owned(),
        is_static,
        is_wildcard: body.ends_with(".*"),
        span: source_span,
    }
}

pub(super) fn parse_module(pair: Pair<Rule>) -> ModuleDeclaration {
    let source_span = span(&pair);
    let raw_source = pair.as_str();
    let module_keyword = raw_source.rfind("module").unwrap_or(0);
    let is_open = raw_source[..module_keyword].split_whitespace().last() == Some("open");
    let mut name = String::new();
    let mut annotations = Vec::new();
    let mut directives = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::qualified_name if name.is_empty() => name = child.as_str().to_owned(),
            Rule::annotation => annotations.push(parse_annotation(child)),
            Rule::module_directive => {
                let directive_span = span(&child);
                let raw = child.as_str().to_owned();
                let directive_pair = child.into_inner().next();
                let kind = directive_pair.as_ref().map(|p| p.as_rule());
                let names: Vec<String> = directive_pair
                    .map(|directive| {
                        directive
                            .into_inner()
                            .filter(|p| p.as_rule() == Rule::qualified_name)
                            .map(|p| p.as_str().to_owned())
                            .collect()
                    })
                    .unwrap_or_default();
                let directive = match kind {
                    Some(Rule::requires_directive) => ModuleDirective::Requires {
                        module: names.first().cloned().unwrap_or_default(),
                        is_static: raw.split_whitespace().any(|v| v == "static"),
                        is_transitive: raw.split_whitespace().any(|v| v == "transitive"),
                        span: directive_span,
                    },
                    Some(Rule::exports_directive) => ModuleDirective::Exports {
                        package: names.first().cloned().unwrap_or_default(),
                        targets: names.into_iter().skip(1).collect(),
                        span: directive_span,
                    },
                    Some(Rule::opens_directive) => ModuleDirective::Opens {
                        package: names.first().cloned().unwrap_or_default(),
                        targets: names.into_iter().skip(1).collect(),
                        span: directive_span,
                    },
                    Some(Rule::uses_directive) => ModuleDirective::Uses {
                        service: names.first().cloned().unwrap_or_default(),
                        span: directive_span,
                    },
                    Some(Rule::provides_directive) => ModuleDirective::Provides {
                        service: names.first().cloned().unwrap_or_default(),
                        implementations: names.into_iter().skip(1).collect(),
                        span: directive_span,
                    },
                    _ => continue,
                };
                directives.push(directive);
            }
            _ => {}
        }
    }
    ModuleDeclaration {
        name,
        is_open,
        annotations,
        directives,
        span: source_span,
    }
}
