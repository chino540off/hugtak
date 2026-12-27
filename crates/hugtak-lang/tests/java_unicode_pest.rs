#![cfg(feature = "java")]

use pest::Parser;
use pest_derive::Parser;

use hugtak_lang::java::parse;

#[derive(Parser)]
#[grammar = "java_unicode_probe.pest"]
struct UnicodeProbe;

#[test]
fn pest_xid_rules_accept_unicode_identifier_characters() {
    for identifier in ["Café", "Δείγμα", "变量", "a\u{301}"] {
        assert!(
            UnicodeProbe::parse(Rule::identifier, identifier).is_ok(),
            "Pest XID rules should accept {identifier:?}"
        );
    }
}

#[test]
fn pest_xid_start_is_not_a_complete_match_for_java_identifier_start() {
    // Java identifiers permit '$' and '_' as identifier-start characters;
    // Unicode XID_Start is narrower and does not model those Java additions.
    assert!(UnicodeProbe::parse(Rule::identifier, "$Money").is_err());
    assert!(UnicodeProbe::parse(Rule::identifier, "_value").is_err());
}

#[test]
fn current_java_grammar_rejects_literal_non_ascii_identifiers() {
    assert!(parse("class Café {}").is_err());
    assert!(parse("class Δείγμα {}").is_err());

    // The existing ASCII grammar does already admit Java's '$' identifier form.
    assert!(parse("class $Money {}").is_ok());
}

#[test]
fn pest_does_not_translate_java_unicode_escapes_before_parsing() {
    assert!(parse(r"class \u0043lassName {}").is_err());

    // Without Java's pre-lexical escape translation, the escaped line terminator
    // remains inside the comment, so the apparent class declaration is swallowed.
    let unit = parse(r"// comment\u000aclass Sample {}").unwrap();
    assert!(unit.types.is_empty());
}
