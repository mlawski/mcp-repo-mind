//! Helpers shared by the code-navigation tools.

use serde_json::{Value, json};

use super::registry::ToolError;
use crate::context::AppContext;
use crate::lang::Lang;
use crate::parse::{ParsedFile, SymbolKind, parse_source, read_source};

/// Longest source line shown in tool output, in characters.
pub const MAX_SNIPPET_CHARS: usize = 160;

/// A workspace file read and parsed just now, so spans match `source` exactly.
pub struct LoadedFile {
    pub rel: String,
    pub lang: Lang,
    pub source: String,
    pub parsed: ParsedFile,
}

/// Normalizes an optional `path` argument into an index scope (`""` = whole repo).
pub fn scope_arg(ctx: &AppContext, path: Option<&str>) -> Result<String, ToolError> {
    let Some(path) = path else {
        return Ok(String::new());
    };
    let scope = ctx.workspace.normalize(path)?;
    if !scope.is_empty() && !ctx.workspace.resolve(&scope)?.exists() {
        return Err(ToolError::InvalidArgs(format!(
            "path '{path}' does not exist in the workspace"
        )));
    }
    Ok(scope)
}

fn kind_names() -> Vec<&'static str> {
    SymbolKind::ALL.iter().map(|kind| kind.name()).collect()
}

/// JSON Schema of the optional `kind` argument.
pub fn kind_schema() -> Value {
    json!({
        "type": "string",
        "enum": kind_names(),
        "description": "Only definitions of this kind (function also matches methods)"
    })
}

/// Parses an optional `kind` argument such as `struct`, `fn` or `class`.
pub fn kind_arg(kind: Option<&str>) -> Result<Option<SymbolKind>, ToolError> {
    let Some(text) = kind else {
        return Ok(None);
    };
    SymbolKind::parse(text).map(Some).ok_or_else(|| {
        ToolError::InvalidArgs(format!(
            "unknown kind '{text}'; use one of: {}",
            kind_names().join(", ")
        ))
    })
}

/// `None` accepts every kind; `function` also accepts methods.
pub fn kind_matches(wanted: Option<SymbolKind>, kind: SymbolKind) -> bool {
    match wanted {
        None => true,
        Some(SymbolKind::Function) => matches!(kind, SymbolKind::Function | SymbolKind::Method),
        Some(wanted) => wanted == kind,
    }
}

/// Splits `net::Server.start` into `["net", "Server", "start"]`.
pub fn name_parts(name: &str) -> Vec<&str> {
    name.split("::")
        .flat_map(|part| part.split('.'))
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

/// True if the segments of `qualified` end with `parts`.
pub fn qualified_matches(qualified: &str, parts: &[&str]) -> bool {
    !parts.is_empty() && name_parts(qualified).ends_with(parts)
}

/// Reads and parses one workspace file named by a user or index path.
pub fn load_file(ctx: &AppContext, path: &str) -> Result<LoadedFile, ToolError> {
    let rel = ctx.workspace.normalize(path)?;
    if rel.is_empty() {
        return Err(ToolError::InvalidArgs(
            "path must name a file, not the repository root".to_string(),
        ));
    }
    let abs = ctx.workspace.resolve(&rel)?;
    if abs.is_dir() {
        return Err(ToolError::InvalidArgs(format!(
            "'{rel}' is a directory; pass it as `path` to get_repo_map instead"
        )));
    }
    if !abs.is_file() {
        return Err(ToolError::InvalidArgs(format!("file '{rel}' not found")));
    }
    let lang = Lang::from_path(&abs).ok_or_else(|| {
        ToolError::InvalidArgs(format!(
            "unsupported file type '{rel}'; supported: Rust, Python, JavaScript, TypeScript, C, C++, Go"
        ))
    })?;
    let source = read_source(&abs)?;
    let parsed = parse_source(lang, &source)?;
    Ok(LoadedFile {
        rel,
        lang,
        source,
        parsed,
    })
}

/// Trims a source line and caps it at `MAX_SNIPPET_CHARS` characters.
pub fn snippet(line: &str) -> String {
    let trimmed = line.trim();
    match trimmed.char_indices().nth(MAX_SNIPPET_CHARS) {
        Some((cut, _)) => format!("{}...", &trimmed[..cut]),
        None => trimmed.to_string(),
    }
}
