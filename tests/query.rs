use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::lang::queries::source;
use mcp_repo_mind::lang::query::{Role, TagQuery, tag_query};
use mcp_repo_mind::parse::SymbolKind;

#[test]
fn capture_names_map_to_roles() {
    assert_eq!(
        Role::from_capture("def.function"),
        Some(Role::Def(SymbolKind::Function))
    );
    assert_eq!(
        Role::from_capture("def.namespace"),
        Some(Role::Def(SymbolKind::Module))
    );
    assert_eq!(Role::from_capture("name"), Some(Role::Name));
    assert_eq!(Role::from_capture("body"), Some(Role::Body));
    assert_eq!(Role::from_capture("scope"), Some(Role::Scope));
    assert_eq!(Role::from_capture("ref.call"), Some(Role::Call));
    assert_eq!(Role::from_capture("_value"), Some(Role::Ignore));
    assert_eq!(Role::from_capture("def.bogus"), None);
    assert_eq!(Role::from_capture("reference"), None);
}

#[test]
fn every_bundled_query_compiles() {
    for lang in Lang::ALL {
        if source(lang).is_some() {
            let tags = tag_query(lang).unwrap_or_else(|e| panic!("{e}"));
            assert!(tags.roles.contains(&Role::Name), "{lang:?}");
            assert!(tags.roles.contains(&Role::Call), "{lang:?}");
        }
    }
    assert!(source(Lang::Rust).is_some());
}

#[test]
fn compile_errors_name_the_language_and_line() {
    let error = TagQuery::compile(Lang::Rust, "\n(no_such_node) @name")
        .err()
        .unwrap();
    assert!(error.starts_with("rust tag query, line 2"), "{error}");
    let error = TagQuery::compile(Lang::Rust, "(identifier) @what")
        .err()
        .unwrap();
    assert!(error.contains("unknown capture @what"), "{error}");
}
