# mcp-repo-mind

A local [Model Context Protocol](https://modelcontextprotocol.io) server that gives coding agents a cheap, precise view of a repository plus a memory that survives between sessions.

- **Repo maps.** Tree-sitter parses the code, a PageRank over the symbol reference graph ranks definitions, and the most important signatures are rendered within a token budget, in the style of Aider's repo map.
- **Targeted reads.** File skeletons, single-symbol source, references and fuzzy symbol search, so agents stop reading whole files.
- **Text search.** Bounded literal search across code, documentation and configuration, even in languages that are not indexed.
- **Git context.** Uncommitted changes and recent commits, mapped to the functions and types they touch, followed by the stored learnings about that code so stale ones get fixed.
- **Learnings.** Decisions, conventions, bugs and gotchas stored in a local SQLite database with full-text search, tied to files and symbols.
- **Token savings.** Every targeted read is compared with reading the files it covers whole, and `mcp-repo-mind gain` shows the running total.

It is a single self-contained binary: no runtime, no network access, no telemetry. It speaks MCP over stdin/stdout.

## Install

Requires a recent stable Rust toolchain (the crate uses edition 2024) and a C compiler for the bundled SQLite and Tree-sitter grammars.

```sh
cargo install --path .
```

This builds the optimized release profile and puts `mcp-repo-mind` into `~/.cargo/bin`.

- **Windows (MSVC):** the C runtime is linked statically (`.cargo/config.toml`), so the `.exe` runs without the Visual C++ Redistributable.
- **Fully static Linux binary:** `rustup target add x86_64-unknown-linux-musl`, then `cargo build --release --target x86_64-unknown-linux-musl`. This needs a musl C compiler such as `musl-gcc`.

Check the installation:

```sh
mcp-repo-mind --version
echo '{"jsonrpc":"2.0","id":1,"method":"ping"}' | mcp-repo-mind --log-level error
```

The second command prints one JSON-RPC response with `"result":{}` and exits when its input ends.

## Usage

MCP clients start the server themselves; you normally only configure it (see [Client setup](#client-setup)).

```text
mcp-repo-mind [OPTIONS]                          Serve MCP on stdin/stdout
mcp-repo-mind gain [--daily] [--json] [OPTIONS]  Print the estimated token savings

--root <DIR>         Repository root to index
                     [env: MCP_REPO_MIND_ROOT] [default: current directory]
--db <FILE>          Learnings database file
                     [env: MCP_REPO_MIND_DB] [default: <root>/.mcp-repo-mind/learnings.db]
--log-level <LEVEL>  error | warn | info | debug
                     [env: MCP_REPO_MIND_LOG] [default: info]
-h, --help           Print help
-V, --version        Print the version

gain options:
--daily              One row per day instead of one per tool
--json               Print JSON instead of a table
```

Command-line options win over environment variables. Logs go to stderr; stdout carries only protocol messages. At startup the server logs the root it indexes:

```text
[mcp-repo-mind] INFO serving 8 tool(s) for /home/me/projects/app
```

If that path is not your project, pass `--root` explicitly.

## Tools

| Tool | Arguments | What it returns |
|---|---|---|
| `get_repo_map` | `path?`, `max_tokens?` (default 1024) | The highest-ranked files and signatures, within the token budget. Pass `path` to focus on a directory. |
| `get_file_skeleton` | `path` | One file's definitions with line ranges and bodies collapsed, e.g. `L5-7: pub fn load() -> Config { ... }`. |
| `read_symbol_source` | `name`, `path?`, `kind?`, `max_matches?` (default 3) | The exact source of a definition. `name` may be qualified: `Server::start` or `Server.start`. |
| `find_references` | `name`, `path?`, `include_definitions?`, `max_results?` (default 50) | Every use of an identifier as `file:line:column kind in enclosing_symbol: code`. |
| `get_git_context` | `mode?` (`uncommitted` or `recent`), `commits?` (default 3), `path?` | Changed files with added and removed line counts and the symbols each change touches, then the stored learnings about those files and symbols. |
| `search_symbols` | `query`, `kind?`, `path?`, `limit?` (default 20) | Definitions whose names fuzzy-match `query`, best first. |
| `search_text` | `query`, `path?`, `case_sensitive?` (default true), `max_results?` (default 50) | Literal matches in repository text as `path:line:byte-column: snippet`, one result per matching line. |
| `manage_learnings` | `action` (`query`, `store` or `delete`), then per action | Search, record, edit or invalidate project learnings. |

All tools except `manage_learnings` are marked read-only, so clients can auto-approve them. Paths are relative to the root and cannot escape it.

### Reference matching and ambiguity

`find_references` is syntactic, not a compiler or language server: it matches the last
identifier segment and does not resolve receiver types, imports or lexical bindings.
For example, `Server::start` still finds every `start` usage; qualification only
filters definitions shown with `include_definitions`.

When multiple indexed definitions share a name, the answer warns about ambiguity and
lists up to 10 candidate definitions. Candidates come from the whole workspace even
when `path` restricts the usage sites, so searching a consumers-only directory does
not hide competing definitions. An incomplete index is flagged; even a single indexed
definition does not prove that usages bind to it.

Repo-map ranking remains heuristic too. A name's reference weight is divided among
its defining files rather than giving every candidate the full weight, preventing
common names from amplifying their influence merely because they have many definitions.

### What gets indexed

Rust, Python, JavaScript, TypeScript (including TSX), C, C++ (`.h` headers parse as C++) and Go.

The file walk:
- honors `.gitignore` (also outside git repositories), your global gitignore, `.git/info/exclude`, and an extra `.repomindignore` file in gitignore syntax
- skips hidden files and `node_modules`, `target`, `venv`, `__pycache__` and `bower_components`
- indexes at most 20,000 files and skips files over 1 MiB

The index is built on a background thread at startup, so the server answers immediately. After that it refreshes lazily: a tool call re-checks the file system when the last check is more than 2 seconds old, and re-parses only files that changed.

### Repository text search

`search_text` reads files directly rather than using the symbol index. It can find
configuration keys, error messages, string literals, TODOs and documentation.
`query` is a nonempty literal on one line (not a regular expression); whitespace
is significant. `path` restricts the search to one existing file or directory.
`case_sensitive=false` folds ASCII letters only; non-ASCII text still matches exactly.

It uses the same ignore rules, hidden-file policy and excluded directories as the
source walk, including skipping `.min.js`, but accepts any file extension.
Ignored files stay ignored even when explicitly named by `path`; symlinks are not
followed. Binary files (NUL bytes) and non-UTF-8 files are skipped.

Each call examines at most 20,000 files and 64 MiB of file contents, and skips files
over 1 MiB. Output is capped at `max_results` matching lines (maximum 500), with one
1-based byte column for the first match on each line and a snippet of at most 160
characters plus ellipses, centered near that match. Search stops after discovering
one extra matching line, so exactly `max_results` results need not mean truncation.
Incomplete searches and counts of oversized, non-text or unreadable files are reported
explicitly; errors are also logged to stderr. Narrow `path` to search beyond a scan limit.

## Learnings

`manage_learnings` is the project memory shared by every agent session.

- `action=store` takes `title` and `body`. Optional fields:
  - `kind`: `decision`, `convention`, `bug`, `gotcha` or `note`
  - `module`: a file or directory
  - `symbol`
  - `tags`

  Storing the same title for the same module and symbol updates the existing entry. Pass `id` to edit a specific learning.
- `action=query` takes any of these:
  - `query`, a full-text search ranked by relevance
  - `kind`, `module` and `symbol` filters
  - `id`, which shows one learning in full

  Without a `query` it lists the most recently updated learnings.
- `action=delete` takes `id` and an optional `reason`. It invalidates the learning instead of erasing it, and `include_invalidated=true` shows it again.

`get_git_context` checks the learnings against the change. Under the changed files it lists the valid learnings tied to the change, newest first and at most 10. A learning is tied to a changed file when its `module`, if set, is that file or a directory containing it, and its `symbol`, if set, names a changed symbol in that file. Learnings with neither are never listed. A renamed file counts with its old path, so learnings about the old location show up too. Check that each one still holds; edit stale ones with `action=store` and `id`, or invalidate them with `action=delete`.

The database lives at `<root>/.mcp-repo-mind/learnings.db` unless `--db` says otherwise. The directory is created when the first learning is stored or the first [token savings](#token-savings) are recorded. It contains a `.gitignore` with `*`, so the database never shows up in `git status`. Point `--db` at a shared location to keep one memory across clones.

## Token savings

`get_repo_map`, `get_file_skeleton`, `read_symbol_source` and `find_references` count how many tokens each answer saved compared with reading every indexed file it covers in full, at about 4 characters per token. An answer longer than its files counts as 0 saved, never as a loss. The tool results are not changed; the counts go to a `savings` table in the learnings database, one row per day and tool.

```sh
mcp-repo-mind gain            # per tool
mcp-repo-mind gain --daily    # per day
mcp-repo-mind gain --json     # for scripts
```

```text
Estimated token savings by tool, compared with reading the covered files whole:
Tool                 Calls    Baseline      Output       Saved  Saved%
get_repo_map             3        2500         550        1950   78.0%
read_symbol_source       3         900         150         750   83.3%
find_references          1          40          90           0    0.0%
Total                    7        3440         790        2700   78.5%
```

The numbers are estimates: without the server an agent might have read only part of a file, or more files. `gain` takes the same `--root` and `--db` options and environment variables as the server, so it reads the database the server writes; run it in the project directory or pass `--root`. It never creates a database. Until the first metered call it reports that nothing has been recorded yet.

## Client setup

Ready-to-copy files are in [`examples/clients`](examples/clients). All of them assume `mcp-repo-mind` is on your `PATH`; otherwise use the absolute path to the binary as the command.

| Client | Example | Where it goes |
|---|---|---|
| VS Code / GitHub Copilot | [`examples/clients/copilot.mcp.json`](examples/clients/copilot.mcp.json) | `.mcp.json` in the workspace root |
| Zed | [`examples/clients/zed.settings.json`](examples/clients/zed.settings.json) | Merge into Zed's `settings.json`, and replace the `--root` path with your project |
| OpenCode | [`examples/clients/opencode.json`](examples/clients/opencode.json) | `opencode.json` in the project, or merge into your global OpenCode config |
| Claude Code | [`examples/clients/claude-code.mcp.json`](examples/clients/claude-code.mcp.json) | `.mcp.json` in the project root, or run `claude mcp add --scope project repo-mind -- mcp-repo-mind` |
| Claude Desktop | [`examples/clients/claude-desktop.json`](examples/clients/claude-desktop.json) | Settings → Developer → Edit Config opens `claude_desktop_config.json`. Merge the entry in, replace the `--root` path with your project, then quit and restart Claude Desktop |

Any other MCP client that can launch a stdio server works the same way: command `mcp-repo-mind`, plus `--root <project>` when the client does not start servers in the project directory.

Claude Code starts servers in the directory it was launched from. The example passes `--root ${CLAUDE_PROJECT_DIR:-.}` so that launching from a subfolder still indexes the whole project. Claude Code asks each teammate to approve project servers on first use.

Claude Desktop is not tied to a project, so `--root` must be an absolute path, such as `C:\\Users\\me\\project` on Windows (JSON needs escaped backslashes). Desktop apps may not inherit your shell's `PATH`; if the server does not start, use the absolute path to the binary as `command`. The server's stderr is written to `mcp-server-repo-mind.log` in Claude's log folder (`~/Library/Logs/Claude` on macOS, `%APPDATA%\Claude\logs` on Windows).

Older OpenCode releases expect server entries directly under `mcp` (`"mcp": {"repo-mind": {...}}`) with `"enabled": true` and no `protocol` field.

### Protocol support

- MCP revisions `2024-11-05`, `2025-03-26`, `2025-06-18` and `2025-11-25` use the classic `initialize` handshake.
- `2026-07-28` is stateless: no handshake, version and capabilities travel in each request's `_meta`, and `server/discover` advertises what the server supports.

The server offers tools only; it has no resources or prompts.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Git-related tests run against temporary repositories when `git` is on `PATH`; without it they return early instead of failing.

## License

Licensed under the Apache License 2.0 — see the [LICENSE](LICENSE) file.
