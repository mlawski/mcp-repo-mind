mod common;

use std::collections::HashSet;

use mcp_repo_mind::index::{DefId, Index};
use mcp_repo_mind::rank::rank;

#[test]
fn widely_used_definition_ranks_first() {
    let index = common::index_of(&[
        (
            "core.py",
            "def parse_config():\n    pass\n\ndef unused_thing():\n    pass\n",
        ),
        ("a.py", "parse_config()\n"),
        ("b.py", "parse_config()\n"),
        ("c.py", "parse_config()\n"),
    ]);
    let ranking = rank(&index, "");
    assert_eq!(ranking.generation, 1);
    assert_eq!(ranking.scope, "");
    let total: f64 = ranking.file_scores.iter().sum();
    assert!((total - 1.0).abs() < 1e-9);
    assert!(
        ranking.file_scores[..3]
            .iter()
            .all(|&s| ranking.file_scores[3] > s)
    );

    assert_eq!(ranking.symbols[0].id, DefId { file: 3, def: 0 });
    assert_eq!(index.def(ranking.symbols[0].id).name, "parse_config");
    assert!(ranking.symbols[0].score > ranking.symbols[1].score);

    let unique: HashSet<DefId> = ranking.symbols.iter().map(|s| s.id).collect();
    assert_eq!(unique.len(), index.symbol_count());
    assert_eq!(ranking.symbols.len(), index.symbol_count());
    assert!(ranking.symbols.windows(2).all(|w| w[0].score >= w[1].score));
}

#[test]
fn scope_personalizes_the_ranking() {
    let index = common::index_of(&[
        ("app/p.py", "app_helper_fn()\n"),
        ("app/q.py", "def app_helper_fn():\n    pass\n"),
        ("lib/x.py", "lib_helper_fn()\n"),
        ("lib/y.py", "def lib_helper_fn():\n    pass\n"),
    ]);
    let app = rank(&index, "app");
    assert_eq!(app.scope, "app");
    assert!(app.file_scores[1] > app.file_scores[3]);
    assert_eq!(index.def(app.symbols[0].id).name, "app_helper_fn");

    let lib = rank(&index, "lib");
    assert!(lib.file_scores[3] > lib.file_scores[1]);
    assert_eq!(index.def(lib.symbols[0].id).name, "lib_helper_fn");
}

#[test]
fn empty_index_has_empty_ranking() {
    let ranking = rank(&Index::default(), "");
    assert!(ranking.file_scores.is_empty());
    assert!(ranking.symbols.is_empty());
}
