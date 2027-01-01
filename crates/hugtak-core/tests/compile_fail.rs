//! Compile-fail tests for the `#[node]`, `#[structure]` and `#[behavior]`
//! attribute macros.
//!
//! Each case in `tests/ui/` must fail to compile with the error stored next
//! to it in a `.stderr` file. After an intended change to a message, or when
//! a new Rust release formats errors differently, regenerate them with
//! `TRYBUILD=overwrite cargo test -p hugtak-core --test compile_fail` and
//! review the diff.

#[test]
fn macros_reject_invalid_input() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
