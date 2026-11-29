use std::collections::HashMap;
use std::path::PathBuf;

use mcp_repo_mind::cli::{Command, Config, Env, parse};
use mcp_repo_mind::error::{AppError, Result};
use mcp_repo_mind::log::Level;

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

fn serve(args: &[&str], env: &FakeEnv) -> Config {
    let args = args.iter().map(|arg| arg.to_string());
    match parse(args, env).expect("parse should succeed") {
        Command::Serve(config) => config,
        other => panic!("expected Serve, got {other:?}"),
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
fn defaults_use_current_dir_and_info() {
    let config = serve(&[], &env(&[]));
    assert_eq!(config.root, PathBuf::from("/cwd"));
    assert_eq!(config.db_path, None);
    assert_eq!(config.log_level, Level::Info);
}

#[test]
fn accepts_space_and_equals_syntax() {
    let config = serve(
        &["--root", "/repo", "--db=/tmp/l.db", "--log-level=DEBUG"],
        &env(&[]),
    );
    assert_eq!(config.root, PathBuf::from("/repo"));
    assert_eq!(config.db_path, Some(PathBuf::from("/tmp/l.db")));
    assert_eq!(config.log_level, Level::Debug);
}

#[test]
fn env_vars_are_fallbacks_and_flags_win() {
    let vars = env(&[
        ("MCP_REPO_MIND_ROOT", "/env-root"),
        ("MCP_REPO_MIND_DB", "/env.db"),
        ("MCP_REPO_MIND_LOG", "warn"),
    ]);
    let from_env = serve(&[], &vars);
    assert_eq!(from_env.root, PathBuf::from("/env-root"));
    assert_eq!(from_env.db_path, Some(PathBuf::from("/env.db")));
    assert_eq!(from_env.log_level, Level::Warn);

    let from_flags = serve(&["--root", "/flag-root", "--log-level", "error"], &vars);
    assert_eq!(from_flags.root, PathBuf::from("/flag-root"));
    assert_eq!(from_flags.log_level, Level::Error);
}

#[test]
fn empty_env_vars_are_ignored() {
    let config = serve(&[], &env(&[("MCP_REPO_MIND_ROOT", "")]));
    assert_eq!(config.root, PathBuf::from("/cwd"));
}

#[test]
fn help_and_version_short_circuit() {
    let parse_one = |arg: &str| parse([arg.to_string()], &env(&[])).unwrap();
    assert_eq!(parse_one("-h"), Command::Help);
    assert_eq!(parse_one("--help"), Command::Help);
    assert_eq!(parse_one("-V"), Command::Version);
    assert_eq!(parse_one("--version"), Command::Version);
}

#[test]
fn reports_usage_errors() {
    assert!(usage_error(&["--bogus"]).contains("--bogus"));
    assert!(usage_error(&["--root"]).contains("requires a value"));
    assert!(usage_error(&["--root="]).contains("non-empty"));
    assert!(usage_error(&["--log-level", "loud"]).contains("loud"));
}
