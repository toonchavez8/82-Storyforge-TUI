//! Boundaries for filesystem input supplied by content packs.

use std::path::{Component, Path, PathBuf};

use crate::ContentError;

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_PACK_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PACK_FILES: usize = 4096;
const MAX_PACK_DEPTH: usize = 16;

fn invalid(path: &Path, reason: &'static str) -> ContentError {
    ContentError::InvalidPackPath {
        path: path.to_owned(),
        reason,
    }
}

/// Resolves a portable manifest path inside the selected pack.
pub(crate) fn relative_path(root: &Path, relative: &Path) -> Result<PathBuf, ContentError> {
    if relative.as_os_str().is_empty()
        || relative.to_string_lossy().contains(['\\', ':'])
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid(
            relative,
            "expected a relative path without traversal",
        ));
    }
    let canonical_root = root.canonicalize().map_err(|source| ContentError::Read {
        path: root.to_owned(),
        source,
    })?;
    let path = root.join(relative);
    let resolved = path.canonicalize().map_err(|source| ContentError::Read {
        path: path.clone(),
        source,
    })?;
    if !resolved.starts_with(canonical_root) {
        return Err(invalid(relative, "resolved path leaves the pack root"));
    }
    Ok(path)
}

/// Checks runtime input before parsing. Author notes and local saves are excluded.
pub(crate) fn check_pack(root: &Path) -> Result<(), ContentError> {
    let mut bytes = 0_u64;
    let mut files = 0_usize;
    let entries = walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0
                || !matches!(
                    entry.file_name().to_str(),
                    Some(".git" | "source-notes" | "provenance" | "tests")
                ) && !entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".storyforge")
        });
    for entry in entries {
        let entry = entry.map_err(|source| ContentError::Walk {
            path: root.to_owned(),
            source,
        })?;
        let path = entry.path();
        if entry.file_type().is_symlink() {
            return Err(invalid(
                path,
                "symbolic links are not allowed in runtime packs",
            ));
        }
        if entry.depth() > MAX_PACK_DEPTH {
            return Err(ContentError::PackLimit {
                path: path.to_owned(),
                reason: "directory depth exceeds 16",
            });
        }
        if entry.file_type().is_file() {
            let size = entry
                .metadata()
                .map_err(|source| ContentError::Walk {
                    path: path.to_owned(),
                    source,
                })?
                .len();
            files += 1;
            bytes = bytes.saturating_add(size);
            let reason = if size > MAX_FILE_BYTES {
                Some("file exceeds 2 MiB")
            } else if files > MAX_PACK_FILES {
                Some("file count exceeds 4096")
            } else if bytes > MAX_PACK_BYTES {
                Some("total size exceeds 32 MiB")
            } else {
                None
            };
            if let Some(reason) = reason {
                return Err(ContentError::PackLimit {
                    path: path.to_owned(),
                    reason,
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::relative_path;

    #[test]
    fn rejects_nonportable_paths_before_access() {
        for path in ["", "../secret", "/absolute", "C:\\secret", "a/../../secret"] {
            assert!(relative_path(Path::new("missing"), Path::new(path)).is_err());
        }
    }
}
