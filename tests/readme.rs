//! The README stays in sync with the registered tools, CLI options and examples.

mod common;

use std::path::Path;

use mcp_repo_mind::cli::{ENV_DB, ENV_LOG, ENV_ROOT, HELP};
use mcp_repo_mind::tools::build_registry;

const README: &str = include_str!("../README.md");

const EXAMPLES: [&str; 5] = [
    "examples/clients/copilot.mcp.json",
    "examples/clients/zed.settings.json",
    "examples/clients/opencode.json",
    "examples/clients/claude-code.mcp.json",
    "examples/clients/claude-desktop.json",
];

#[test]
fn readme_documents_every_registered_tool() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(&common::context(dir.path())).unwrap();
    assert_eq!(registry.len(), 7);
    for name in registry.names() {
        assert!(
            README.contains(&format!("`{name}`")),
            "README does not mention `{name}`"
        );
    }
}

/// Every `--option` that `--help` prints, such as `--root` or `--daily`.
fn help_options() -> Vec<&'static str> {
    let mut options: Vec<&str> = HELP
        .split(|c: char| c.is_whitespace() || matches!(c, '[' | ']' | ','))
        .filter(|word| word.starts_with("--"))
        .collect();
    options.sort_unstable();
    options.dedup();
    options
}

#[test]
fn readme_documents_every_option_and_command() {
    let options = help_options();
    assert_eq!(
        options,
        [
            "--daily",
            "--db",
            "--help",
            "--json",
            "--log-level",
            "--root",
            "--version"
        ]
    );
    for option in options {
        assert!(README.contains(option), "README does not mention {option}");
    }
    for variable in [ENV_ROOT, ENV_DB, ENV_LOG] {
        assert!(
            README.contains(variable),
            "README does not mention {variable}"
        );
    }
    assert!(README.contains("mcp-repo-mind gain"));
    assert!(README.contains("## Token savings"));
}

#[test]
fn readme_links_existing_client_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for example in EXAMPLES {
        assert!(README.contains(example), "README does not link {example}");
        assert!(root.join(example).is_file(), "{example} is missing");
    }
}
