//! Command-line parsing (no external crates).

use std::path::PathBuf;

use crate::error::{AppError, Result};
use crate::log::Level;

pub const ENV_ROOT: &str = "MCP_REPO_MIND_ROOT";
pub const ENV_DB: &str = "MCP_REPO_MIND_DB";
pub const ENV_LOG: &str = "MCP_REPO_MIND_LOG";

pub const HELP: &str = "\
mcp-repo-mind - local MCP server with Tree-sitter repo maps and project learnings

USAGE:
    mcp-repo-mind [OPTIONS]                         Serve MCP on stdin/stdout
    mcp-repo-mind gain [--daily] [--json] [OPTIONS] Print the estimated token savings

OPTIONS:
    --root <DIR>         Repository root to index
                         [env: MCP_REPO_MIND_ROOT] [default: current directory]
    --db <FILE>          Learnings database file
                         [env: MCP_REPO_MIND_DB] [default: <root>/.mcp-repo-mind/learnings.db]
    --log-level <LEVEL>  error | warn | info | debug
                         [env: MCP_REPO_MIND_LOG] [default: info]
    -h, --help           Print this help
    -V, --version        Print the version

GAIN OPTIONS:
    --daily              One row per day instead of one per tool
    --json               Print JSON instead of a table

The server speaks MCP (JSON-RPC 2.0) over stdin/stdout. Logs go to stderr.
";

/// Runtime configuration for `serve`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Repository root as given (canonicalized later by the workspace).
    pub root: PathBuf,
    /// Explicit learnings database; `None` means `<root>/.mcp-repo-mind/learnings.db`.
    pub db_path: Option<PathBuf>,
    pub log_level: Level,
}

/// Options of `mcp-repo-mind gain`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GainOptions {
    /// Chooses the database exactly like `serve`.
    pub config: Config,
    /// One row per day instead of one per tool.
    pub daily: bool,
    /// JSON instead of a text table.
    pub json: bool,
}

/// What the binary should do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Serve(Config),
    Gain(GainOptions),
    Help,
    Version,
}

/// Environment access, abstracted so tests can inject values.
pub trait Env {
    /// Returns the variable's value; empty values count as unset.
    fn var(&self, key: &str) -> Option<String>;
    fn current_dir(&self) -> Result<PathBuf>;
}

/// The real process environment.
pub struct ProcessEnv;

impl Env for ProcessEnv {
    fn var(&self, key: &str) -> Option<String> {
        std::env::var(key).ok().filter(|value| !value.is_empty())
    }

    fn current_dir(&self) -> Result<PathBuf> {
        std::env::current_dir().map_err(|e| AppError::io("reading the current directory", e))
    }
}

/// Parses arguments (without the program name).
pub fn parse<I>(args: I, env: &dyn Env) -> Result<Command>
where
    I: IntoIterator<Item = String>,
{
    let mut args = args.into_iter().peekable();
    let gain = args.next_if(|arg| arg == "gain").is_some();
    let mut root: Option<String> = None;
    let mut db: Option<String> = None;
    let mut level: Option<String> = None;
    let mut daily = false;
    let mut json = false;
    while let Some(arg) = args.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => {
                (flag.to_string(), Some(value.to_string()))
            }
            _ => (arg.clone(), None),
        };
        let slot = match flag.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--daily" | "--json" if gain => {
                if inline.is_some() {
                    return Err(AppError::Usage(format!("{flag} takes no value")));
                }
                if flag == "--daily" {
                    daily = true;
                } else {
                    json = true;
                }
                continue;
            }
            "--root" => &mut root,
            "--db" => &mut db,
            "--log-level" => &mut level,
            _ => {
                return Err(AppError::Usage(format!(
                    "unknown argument '{flag}' (see --help)"
                )));
            }
        };
        let value = match inline {
            Some(value) => value,
            None => args
                .next()
                .ok_or_else(|| AppError::Usage(format!("{flag} requires a value")))?,
        };
        if value.is_empty() {
            return Err(AppError::Usage(format!(
                "{flag} requires a non-empty value"
            )));
        }
        *slot = Some(value);
    }

    let root = match root.or_else(|| env.var(ENV_ROOT)) {
        Some(root) => PathBuf::from(root),
        None => env.current_dir()?,
    };
    let db_path = db.or_else(|| env.var(ENV_DB)).map(PathBuf::from);
    let log_level = match level.or_else(|| env.var(ENV_LOG)) {
        Some(text) => Level::parse(&text).ok_or_else(|| {
            AppError::Usage(format!(
                "invalid log level '{text}' (expected error, warn, info or debug)"
            ))
        })?,
        None => Level::Info,
    };
    let config = Config {
        root,
        db_path,
        log_level,
    };
    Ok(if gain {
        Command::Gain(GainOptions {
            config,
            daily,
            json,
        })
    } else {
        Command::Serve(config)
    })
}
