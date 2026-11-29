use mcp_repo_mind::parse::SymbolKind;

#[test]
fn kind_names_round_trip() {
    for kind in SymbolKind::ALL {
        assert_eq!(SymbolKind::parse(kind.name()), Some(kind));
    }
}

#[test]
fn kind_aliases_are_accepted() {
    assert_eq!(SymbolKind::parse("fn"), Some(SymbolKind::Function));
    assert_eq!(SymbolKind::parse(" Func "), Some(SymbolKind::Function));
    assert_eq!(SymbolKind::parse("namespace"), Some(SymbolKind::Module));
    assert_eq!(SymbolKind::parse("static"), Some(SymbolKind::Const));
    assert_eq!(SymbolKind::parse("variable"), None);
}

#[test]
fn kind_classification() {
    assert!(SymbolKind::Impl.holds_methods());
    assert!(!SymbolKind::Module.holds_methods());
    assert!(SymbolKind::Struct.is_data());
    assert!(!SymbolKind::Function.is_data());
    assert!(!SymbolKind::Impl.defines_name());
    assert!(SymbolKind::Trait.defines_name());
}
