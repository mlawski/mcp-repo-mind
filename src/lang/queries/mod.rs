//! Tag queries bundled into the binary, one `.scm` file per language.

use super::Lang;

const RUST: &str = include_str!("rust.scm");
const PYTHON: &str = include_str!("python.scm");
const JAVASCRIPT: &str = include_str!("javascript.scm");
const TYPESCRIPT: &str = include_str!("typescript.scm");
const C: &str = include_str!("c.scm");
const CPP: &str = include_str!("cpp.scm");
const GO: &str = include_str!("go.scm");

/// Returns the tag query source for `lang`, if one is bundled.
pub fn source(lang: Lang) -> Option<&'static str> {
    Some(match lang {
        Lang::Rust => RUST,
        Lang::Python => PYTHON,
        Lang::JavaScript => JAVASCRIPT,
        Lang::TypeScript | Lang::Tsx => TYPESCRIPT,
        Lang::C => C,
        Lang::Cpp => CPP,
        Lang::Go => GO,
    })
}
