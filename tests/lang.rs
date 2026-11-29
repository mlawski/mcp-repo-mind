use std::path::Path;

use mcp_repo_mind::lang::Lang;

#[test]
fn detects_languages_by_extension() {
    let cases = [
        ("src/main.rs", Some(Lang::Rust)),
        ("app/models.py", Some(Lang::Python)),
        ("types.pyi", Some(Lang::Python)),
        ("web/app.jsx", Some(Lang::JavaScript)),
        ("index.mjs", Some(Lang::JavaScript)),
        ("api.d.ts", Some(Lang::TypeScript)),
        ("App.tsx", Some(Lang::Tsx)),
        ("main.c", Some(Lang::C)),
        ("util.h", Some(Lang::Cpp)),
        ("engine.cpp", Some(Lang::Cpp)),
        ("server.go", Some(Lang::Go)),
        ("LIB.RS", Some(Lang::Rust)),
        ("README.md", None),
        ("Makefile", None),
    ];
    for (path, expected) in cases {
        assert_eq!(Lang::from_path(Path::new(path)), expected, "{path}");
    }
}

#[test]
fn names_are_unique_and_lowercase() {
    let mut names: Vec<&str> = Lang::ALL.iter().map(|lang| lang.name()).collect();
    assert!(names.iter().all(|name| *name == name.to_lowercase()));
    names.sort();
    names.dedup();
    assert_eq!(names.len(), Lang::ALL.len());
}
