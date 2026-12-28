use hugtak_lang::java::{JavaParserOptions, JavaSourceLevel};
use rstest::fixture;

#[fixture]
pub fn java_parser_options() -> JavaParserOptions {
    JavaParserOptions {
        source_level: JavaSourceLevel::JAVA_21,
        enable_preview_features: true,
    }
}
