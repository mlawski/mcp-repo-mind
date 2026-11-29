use std::collections::HashMap;
use std::path::PathBuf;

use mcp_repo_mind::cli::{Command, Env, GainOptions, HELP, parse};
use mcp_repo_mind::error::{AppError, Result};

struct FakeEnv(HashMap<&'static str, &'static str>);

impl Env for FakeEnv {
    fn var(&self, key: &str) -> Option<String> {
        self.0
            .get(key)
            .filter(|value| !value.is_empty())
            .map(|value| value.to_string())
    }

    fn current_dir(&self) -> Result<PathBuf> {
        Ok(PathBuf::from("/cwd"))
    }
}

fn env(pairs: &[(&'static str, &'static str)]) -> FakeEnv {
    FakeEnv(pairs.iter().copied().collect())
}

fn gain(args: &[&str], env: &FakeEnv) -> GainOptions {
    let args = args.iter().map(|arg| arg.to_string());
    match parse(args, env).expect("parse should succeed") {
        Command::Gain(options) => options,
        other => panic!("expected Gain, got {other:?}"),
    }
}

fn usage_error(args: &[&str]) -> String {
    let args = args.iter().map(|arg| arg.to_string());
    match parse(args, &env(&[])) {
        Err(AppError::Usage(message)) => message,
        other => panic!("expected a usage error, got {other:?}"),
    }
}

#[test]
fn gain_alone_reports_per_tool_as_text() {
    let options = gain(&["gain"], &env(&[]));
    assert_eq!(options.config.root, PathBuf::from("/cwd"));
    assert_eq!(options.config.db_path, None);
    assert!(!options.daily);
    assert!(!options.json);
}

#[test]
fn gain_takes_the_server_options_and_its_own_flags() {
    let options = gain(
        &[
            "gain",
            "--daily",
            "--root",
            "/repo",
            "--json",
            "--db=/tmp/l.db",
        ],
        &env(&[]),
    );
    assert_eq!(options.config.root, PathBuf::from("/repo"));
    assert_eq!(options.config.db_path, Some(PathBuf::from("/tmp/l.db")));
    assert!(options.daily);
    assert!(options.json);

    let from_env = gain(&["gain"], &env(&[("MCP_REPO_MIND_DB", "/env.db")]));
    assert_eq!(from_env.config.db_path, Some(PathBuf::from("/env.db")));
}

#[test]
fn gain_must_come_first_and_its_flags_only_after_it() {
    assert!(usage_error(&["--root", "/r", "gain"]).contains("'gain'"));
    assert!(usage_error(&["gain", "gain"]).contains("'gain'"));
    assert!(usage_error(&["--daily"]).contains("'--daily'"));
    assert!(usage_error(&["--json"]).contains("'--json'"));
    assert!(usage_error(&["gain", "--json=yes"]).contains("takes no value"));
}

#[test]
fn help_wins_and_documents_gain() {
    let args = ["gain", "--help"].map(String::from);
    assert_eq!(parse(args, &env(&[])).unwrap(), Command::Help);
    for text in ["mcp-repo-mind gain", "--daily", "--json"] {
        assert!(HELP.contains(text), "HELP does not mention {text}");
    }
}
