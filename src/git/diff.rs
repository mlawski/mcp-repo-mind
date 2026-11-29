//! Parser for `git diff --unified=0` output (hunk headers only).

/// How a file changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    /// Not tracked by git yet (uncommitted mode only).
    Untracked,
}

impl FileStatus {
    /// One-letter code as in `git status --short` (`?` = untracked).
    pub fn code(self) -> char {
        match self {
            FileStatus::Added => 'A',
            FileStatus::Modified => 'M',
            FileStatus::Deleted => 'D',
            FileStatus::Renamed => 'R',
            FileStatus::Untracked => '?',
        }
    }
}

/// One `@@ -old_start,old_lines +new_start,new_lines @@` header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub old_start: usize,
    pub old_lines: usize,
    pub new_start: usize,
    pub new_lines: usize,
}

/// The changes to one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiff {
    /// Path after the change (before it, for deletions), relative to the root.
    pub path: String,
    /// Path before a rename.
    pub old_path: Option<String>,
    pub status: FileStatus,
    /// No line diff: git reported a binary file (or an untracked file could not be read as text).
    pub binary: bool,
    pub hunks: Vec<Hunk>,
}

impl FileDiff {
    /// Path of the file before the change.
    pub fn before_path(&self) -> &str {
        self.old_path.as_deref().unwrap_or(&self.path)
    }

    pub fn added_lines(&self) -> usize {
        self.hunks.iter().map(|hunk| hunk.new_lines).sum()
    }

    pub fn removed_lines(&self) -> usize {
        self.hunks.iter().map(|hunk| hunk.old_lines).sum()
    }

    /// Inclusive line ranges of the new version that were added or changed.
    pub fn new_ranges(&self) -> Vec<(usize, usize)> {
        self.hunks
            .iter()
            .filter(|hunk| hunk.new_lines > 0)
            .map(|hunk| (hunk.new_start, hunk.new_start + hunk.new_lines - 1))
            .collect()
    }

    /// Inclusive line ranges of the old version that were removed or changed.
    pub fn old_ranges(&self) -> Vec<(usize, usize)> {
        self.hunks
            .iter()
            .filter(|hunk| hunk.old_lines > 0)
            .map(|hunk| (hunk.old_start, hunk.old_start + hunk.old_lines - 1))
            .collect()
    }
}

/// Parses a whole `git diff` / `git diff-tree -p` output.
pub fn parse_diff(text: &str) -> Vec<FileDiff> {
    let mut files = Vec::new();
    let mut current: Option<Builder> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            if let Some(done) = current.take() {
                files.extend(done.finish());
            }
            current = Some(Builder::new(rest));
        } else if let Some(builder) = current.as_mut() {
            builder.line(line);
        }
    }
    if let Some(done) = current {
        files.extend(done.finish());
    }
    files
}

#[derive(Default)]
struct Builder {
    git_old: Option<String>,
    git_new: Option<String>,
    old: Option<String>,
    new: Option<String>,
    rename_from: Option<String>,
    rename_to: Option<String>,
    added: bool,
    deleted: bool,
    binary: bool,
    in_hunks: bool,
    hunks: Vec<Hunk>,
}

impl Builder {
    fn new(git_line: &str) -> Builder {
        let (git_old, git_new) = split_git_paths(git_line).unzip();
        Builder {
            git_old,
            git_new,
            ..Builder::default()
        }
    }

    fn line(&mut self, line: &str) {
        if line.starts_with("@@") {
            self.in_hunks = true;
            self.hunks.extend(parse_hunk(line));
            return;
        }
        if self.in_hunks {
            // A content line: `--- x` here is a removed line, not a header.
            return;
        }
        if line.starts_with("new file mode ") {
            self.added = true;
        } else if line.starts_with("deleted file mode ") {
            self.deleted = true;
        } else if let Some(path) = line.strip_prefix("rename from ") {
            self.rename_from = Some(unquote(path));
        } else if let Some(path) = line.strip_prefix("rename to ") {
            self.rename_to = Some(unquote(path));
        } else if let Some(path) = line.strip_prefix("--- ") {
            self.old = side_path(path, "a/");
        } else if let Some(path) = line.strip_prefix("+++ ") {
            self.new = side_path(path, "b/");
        } else if line.starts_with("Binary files ") || line == "GIT binary patch" {
            self.binary = true;
        }
    }

    fn finish(self) -> Option<FileDiff> {
        let renamed = self.rename_from.is_some();
        let new_path = self.new.or(self.rename_to).or(self.git_new);
        let old_path = self.old.or(self.rename_from).or(self.git_old);
        let (status, path, old_path) = if self.added {
            (FileStatus::Added, new_path?, None)
        } else if self.deleted {
            (FileStatus::Deleted, old_path?, None)
        } else {
            let path = new_path.or_else(|| old_path.clone())?;
            match old_path {
                Some(old) if renamed || old != path => (FileStatus::Renamed, path, Some(old)),
                _ => (FileStatus::Modified, path, None),
            }
        };
        Some(FileDiff {
            path,
            old_path,
            status,
            binary: self.binary,
            hunks: self.hunks,
        })
    }
}

/// `@@ -3,2 +3,0 @@ fn ctx` -> the four numbers (a missing count means 1).
fn parse_hunk(line: &str) -> Option<Hunk> {
    let rest = line.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    let (old_start, old_lines) = parse_range(old)?;
    let (new_start, new_lines) = parse_range(new)?;
    Some(Hunk {
        old_start,
        old_lines,
        new_start,
        new_lines,
    })
}

fn parse_range(text: &str) -> Option<(usize, usize)> {
    match text.split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((text.parse().ok()?, 1)),
    }
}

/// The path on a `---`/`+++` line; `None` for `/dev/null`.
fn side_path(text: &str, prefix: &str) -> Option<String> {
    let text = text.strip_suffix('\t').unwrap_or(text);
    if text == "/dev/null" {
        return None;
    }
    let path = unquote(text);
    Some(
        path.strip_prefix(prefix)
            .map(str::to_string)
            .unwrap_or(path),
    )
}

/// Splits `a/X b/Y` from a `diff --git` line into `(X, Y)`.
fn split_git_paths(rest: &str) -> Option<(String, String)> {
    let (old, new) = if rest.starts_with('"') {
        let (old, tail) = take_quoted(rest)?;
        (old, unquote(tail.strip_prefix(' ')?))
    } else if let Some(at) = rest.find(" \"b/") {
        (rest[..at].to_string(), unquote(&rest[at + 1..]))
    } else {
        split_unquoted(rest)?
    };
    let old = old.strip_prefix("a/")?.to_string();
    let new = new.strip_prefix("b/")?.to_string();
    Some((old, new))
}

/// `a/X b/X` is split in the middle when both names are equal, else at the first ` b/`.
fn split_unquoted(rest: &str) -> Option<(String, String)> {
    if rest.len() > 5 && (rest.len() - 5).is_multiple_of(2) {
        let half = (rest.len() - 5) / 2;
        if let (Some(old), Some(new)) = (rest.get(2..2 + half), rest.get(5 + half..))
            && old == new
            && rest.get(2 + half..5 + half) == Some(" b/")
        {
            return Some((format!("a/{old}"), format!("b/{new}")));
        }
    }
    let at = rest.find(" b/")?;
    Some((rest[..at].to_string(), rest[at + 1..].to_string()))
}

/// Reads one leading C-style quoted string; returns it decoded plus the rest.
fn take_quoted(text: &str) -> Option<(String, &str)> {
    let bytes = text.as_bytes();
    let mut i = 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return Some((unquote(&text[..=i]), &text[i + 1..])),
            _ => i += 1,
        }
    }
    None
}

/// Decodes git's C-style quoting (`"a/t\303\251st\tx"`); other text is returned as-is.
fn unquote(text: &str) -> String {
    let Some(inner) = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return text.to_string();
    };
    let bytes = inner.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' || i + 1 == bytes.len() {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        let escaped = bytes[i + 1];
        i += 2;
        let byte = match escaped {
            b'n' => b'\n',
            b't' => b'\t',
            b'r' => b'\r',
            b'a' => 0x07,
            b'b' => 0x08,
            b'f' => 0x0c,
            b'v' => 0x0b,
            b'0'..=b'7' => {
                let mut value = u32::from(escaped - b'0');
                for _ in 0..2 {
                    match bytes.get(i) {
                        Some(&digit @ b'0'..=b'7') => {
                            value = value * 8 + u32::from(digit - b'0');
                            i += 1;
                        }
                        _ => break,
                    }
                }
                u8::try_from(value).unwrap_or(b'?')
            }
            other => other,
        };
        out.push(byte);
    }
    String::from_utf8_lossy(&out).into_owned()
}
