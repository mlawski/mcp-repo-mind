//! Per-language settings used by the generic parsing and rendering code.

use super::Lang;

/// Static facts about one language's grammar and conventions.
#[derive(Debug)]
pub struct LangSpec {
    pub ident_kinds: &'static [&'static str],
    pub type_kinds: &'static [&'static str],
    pub scope_sep: &'static str,
    pub comment_prefixes: &'static [&'static str],
    pub indent_bodies: bool,
    pub ignore_names: &'static [&'static str],
}

const C_LIKE_COMMENTS: &[&str] = &["//", "/*", "*"];

static RUST: LangSpec = LangSpec {
    ident_kinds: &["identifier", "type_identifier", "field_identifier"],
    type_kinds: &["type_identifier"],
    scope_sep: "::",
    comment_prefixes: &["//", "/*", "*", "#["],
    indent_bodies: false,
    ignore_names: &[],
};

static PYTHON: LangSpec = LangSpec {
    ident_kinds: &["identifier"],
    type_kinds: &[],
    scope_sep: ".",
    comment_prefixes: &["#", "@"],
    indent_bodies: true,
    ignore_names: &["self", "cls"],
};

static JAVASCRIPT: LangSpec = LangSpec {
    ident_kinds: &["identifier", "property_identifier"],
    type_kinds: &[],
    scope_sep: ".",
    comment_prefixes: &["//", "/*", "*", "@"],
    indent_bodies: false,
    ignore_names: &[],
};

static TYPESCRIPT: LangSpec = LangSpec {
    ident_kinds: &["identifier", "property_identifier", "type_identifier"],
    type_kinds: &["type_identifier"],
    scope_sep: ".",
    comment_prefixes: &["//", "/*", "*", "@"],
    indent_bodies: false,
    ignore_names: &[],
};

static C: LangSpec = LangSpec {
    ident_kinds: &["identifier", "type_identifier", "field_identifier"],
    type_kinds: &["type_identifier"],
    scope_sep: "::",
    comment_prefixes: C_LIKE_COMMENTS,
    indent_bodies: false,
    ignore_names: &[],
};

static CPP: LangSpec = LangSpec {
    ident_kinds: &[
        "identifier",
        "type_identifier",
        "field_identifier",
        "namespace_identifier",
    ],
    type_kinds: &["type_identifier"],
    scope_sep: "::",
    comment_prefixes: &["//", "/*", "*", "template"],
    indent_bodies: false,
    ignore_names: &[],
};

static GO: LangSpec = LangSpec {
    ident_kinds: &["identifier", "type_identifier", "field_identifier"],
    type_kinds: &["type_identifier"],
    scope_sep: ".",
    comment_prefixes: &["//"],
    indent_bodies: false,
    ignore_names: &[],
};

/// Returns the settings for `lang`.
pub fn spec(lang: Lang) -> &'static LangSpec {
    match lang {
        Lang::Rust => &RUST,
        Lang::Python => &PYTHON,
        Lang::JavaScript => &JAVASCRIPT,
        Lang::TypeScript | Lang::Tsx => &TYPESCRIPT,
        Lang::C => &C,
        Lang::Cpp => &CPP,
        Lang::Go => &GO,
    }
}
