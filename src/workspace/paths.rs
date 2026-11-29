//! Workspace root handling and traversal-safe path resolution.

use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, Result};

/// The repository being served. Tool paths are always relative to `root`.
#[derive(Clone, Debug)]
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// Canonicalizes `root` and checks that it is a directory.
    pub fn open(root: &Path) -> Result<Workspace> {
        let canonical = root
            .canonicalize()
            .map_err(|e| AppError::io(format!("opening workspace root '{}'", root.display()), e))?;
        if !canonical.is_dir() {
            return Err(AppError::invalid(format!(
                "workspace root '{}' is not a directory",
                root.display()
            )));
        }
        Ok(Workspace {
            root: strip_verbatim(canonical),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Converts user input into a clean root-relative path (`a/b.rs`; `""` is the root).
    pub fn normalize(&self, input: &str) -> Result<String> {
        let path = strip_verbatim(PathBuf::from(input.trim()));
        let unified = PathBuf::from(path.to_string_lossy().replace('\\', "/"));
        let relative = if unified.is_absolute() {
            self.strip_root(&unified).ok_or_else(|| outside(input))?
        } else {
            unified
        };
        let mut parts: Vec<String> = Vec::new();
        for component in relative.components() {
            match component {
                Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
                Component::CurDir | Component::RootDir => {}
                Component::ParentDir => {
                    if parts.pop().is_none() {
                        return Err(outside(input));
                    }
                }
                Component::Prefix(_) => return Err(outside(input)),
            }
        }
        Ok(parts.join("/"))
    }

    /// Normalizes `input` and returns the absolute path, rejecting symlink escapes.
    pub fn resolve(&self, input: &str) -> Result<PathBuf> {
        let path = self.absolute(&self.normalize(input)?);
        if let Ok(real) = path.canonicalize()
            && self.strip_root(&strip_verbatim(real)).is_none()
        {
            return Err(AppError::invalid(format!(
                "'{input}' resolves outside the workspace (symlink)"
            )));
        }
        Ok(path)
    }

    /// Joins a clean root-relative path onto the root.
    pub fn absolute(&self, relative: &str) -> PathBuf {
        let mut path = self.root.clone();
        for part in relative.split('/').filter(|part| !part.is_empty()) {
            path.push(part);
        }
        path
    }

    /// Converts an absolute path inside the root into `a/b.rs` form.
    pub fn relative(&self, path: &Path) -> Option<String> {
        let rest = self.strip_root(path)?;
        let parts: Vec<String> = rest
            .components()
            .filter_map(|component| match component {
                Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        Some(parts.join("/"))
    }

    fn strip_root(&self, path: &Path) -> Option<PathBuf> {
        let mut rest = path.components();
        for root_part in self.root.components() {
            let part = rest.next()?;
            if !same_component(root_part, part) {
                return None;
            }
        }
        Some(rest.as_path().to_path_buf())
    }
}

fn outside(input: &str) -> AppError {
    AppError::invalid(format!(
        "path '{input}' is outside the workspace; use a path relative to the repository root"
    ))
}

fn same_component(a: Component<'_>, b: Component<'_>) -> bool {
    if cfg!(windows) {
        a.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
    } else {
        a == b
    }
}

/// Removes the Windows verbatim prefix (`\\?\C:\x` -> `C:\x`, `\\?\UNC\s\x` -> `\\s\x`).
fn strip_verbatim(path: PathBuf) -> PathBuf {
    let stripped = {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            Some(PathBuf::from(format!(r"\\{rest}")))
        } else {
            text.strip_prefix(r"\\?\").map(PathBuf::from)
        }
    };
    stripped.unwrap_or(path)
}
