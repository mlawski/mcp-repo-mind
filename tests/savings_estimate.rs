mod common;

use mcp_repo_mind::index::Index;
use mcp_repo_mind::render::estimate_tokens;
use mcp_repo_mind::savings::{Estimate, covered_files, estimate_savings};

const LIB: &str = "pub fn one() {}\npub fn two() {}\n";
const APP: &str = "def run():\n    return 1\n";

fn index() -> Index {
    common::index_of(&[("src/lib.rs", LIB), ("app/run.py", APP)])
}

#[test]
fn every_metered_line_format_names_its_file() {
    let index = index();
    let map = "Repo map: 3 of 3 symbols in 2 files\nsrc/lib.rs:\n  L1: pub fn one() {}\n\
               app/run.py:\n  L1-2: def run()\n";
    assert_eq!(covered_files(&index, map), ["src/lib.rs", "app/run.py"]);
    let symbol = "src/lib.rs:L1 function one\npub fn one() {}\n\n";
    assert_eq!(covered_files(&index, symbol), ["src/lib.rs"]);
    let skeleton = "app/run.py (python, 2 lines)\n  L1-2: def run()\n";
    assert_eq!(covered_files(&index, skeleton), ["app/run.py"]);
}

#[test]
fn files_count_once_and_unknown_paths_are_ignored() {
    let index = index();
    let refs = "References to 'one': 3 in 2 files\nsrc/lib.rs:1:8 call: one()\n\
                src/lib.rs:2:8 call: one()\nnot/indexed.rs:1:1 call: one()\n";
    assert_eq!(covered_files(&index, refs), ["src/lib.rs"]);
    assert_eq!(
        estimate_savings(&index, refs),
        Estimate {
            files: 1,
            baseline_tokens: 8,
            output_tokens: estimate_tokens(refs),
        }
    );
}

#[test]
fn savings_are_baseline_minus_output() {
    let index = index();
    let short = "src/lib.rs:\napp/run.py:\n";
    let estimate = estimate_savings(&index, short);
    assert_eq!(
        estimate,
        Estimate {
            files: 2,
            baseline_tokens: 14,
            output_tokens: 6,
        }
    );
    assert_eq!(estimate.saved_tokens(), 8);
}

#[test]
fn results_larger_than_their_files_save_nothing() {
    let index = index();
    let skeleton = "app/run.py (python, 2 lines)\n  L1-2: def run()\n";
    let estimate = estimate_savings(&index, skeleton);
    assert_eq!(estimate.baseline_tokens, 6);
    assert!(estimate.output_tokens > 6, "{estimate:?}");
    assert_eq!(estimate.saved_tokens(), 0);
    assert_eq!(estimate_savings(&index, ""), Estimate::default());
}
