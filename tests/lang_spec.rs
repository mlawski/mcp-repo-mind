use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::lang::grammar::language;
use mcp_repo_mind::lang::spec::spec;

#[test]
fn identifier_kinds_exist_in_each_grammar() {
    for lang in Lang::ALL {
        let grammar = language(lang);
        let settings = spec(lang);
        for kind in settings.ident_kinds {
            assert_ne!(
                grammar.id_for_node_kind(kind, true),
                0,
                "{lang:?} has no node kind {kind}"
            );
        }
        for kind in settings.type_kinds {
            assert!(settings.ident_kinds.contains(kind), "{lang:?}: {kind}");
        }
    }
}

#[test]
fn scope_separators() {
    assert_eq!(spec(Lang::Rust).scope_sep, "::");
    assert_eq!(spec(Lang::Cpp).scope_sep, "::");
    assert_eq!(spec(Lang::Go).scope_sep, ".");
    assert!(spec(Lang::Python).indent_bodies);
    assert!(spec(Lang::Python).ignore_names.contains(&"self"));
}
