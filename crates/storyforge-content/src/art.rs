//! Loading and validation of hand-authored terminal art.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

use serde::Deserialize;
use storyforge_core::ContentId;
use unicode_width::UnicodeWidthStr;

use crate::ContentError;

/// A loaded art asset and its optional animation.
#[derive(Debug, Clone)]
pub struct ArtAsset {
    /// Stable campaign-local identifier.
    pub id: ContentId,
    /// Compositions ordered by their declared minimum size.
    pub variants: Vec<ArtVariant>,
    /// Optional sequence of equally sized frames.
    pub animation: Option<ArtAnimation>,
    /// Identifier of an all-ASCII asset, when needed.
    pub ascii_fallback: Option<ContentId>,
    /// Attribution for the artwork.
    pub attribution: String,
    /// Whether the author intends the asset for public distribution.
    pub public: bool,
}

/// One complete composition that fits a specified panel.
#[derive(Debug, Clone)]
pub struct ArtVariant {
    /// Name used in diagnostics.
    pub name: String,
    /// Minimum panel width in terminal cells.
    pub min_width: u16,
    /// Minimum panel height in rows.
    pub min_height: u16,
    /// Original UTF-8 text.
    pub text: String,
}

/// A bounded sequence of equally sized art frames.
#[derive(Debug, Clone)]
pub struct ArtAnimation {
    /// Complete frame text, in playback order.
    pub frames: Vec<String>,
    /// Duration of each frame in milliseconds.
    pub frame_ms: u64,
    /// Number of times to play the sequence.
    pub loops: u8,
    /// Width of the widest frame line.
    pub width: usize,
    /// Number of rows in a frame.
    pub height: usize,
}

impl ArtAsset {
    /// Selects the largest complete composition that fits the panel.
    #[must_use]
    pub fn variant(&self, width: u16, height: u16) -> Option<&ArtVariant> {
        self.variants
            .iter()
            .filter(|variant| variant.min_width <= width && variant.min_height <= height)
            .max_by_key(|variant| {
                (
                    u32::from(variant.min_width) * u32::from(variant.min_height),
                    variant.min_width,
                )
            })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtDefinition {
    id: ContentId,
    variants: Vec<VariantDefinition>,
    #[serde(default)]
    animation: Option<AnimationDefinition>,
    #[serde(default)]
    ascii_fallback: Option<ContentId>,
    #[serde(default)]
    attribution: String,
    #[serde(default)]
    public: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VariantDefinition {
    name: String,
    file: PathBuf,
    min_width: u16,
    min_height: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnimationDefinition {
    frames: Vec<PathBuf>,
    frame_ms: u64,
    loops: u8,
}

fn invalid(path: &Path, reason: impl Into<String>) -> ContentError {
    ContentError::InvalidArt {
        path: path.to_owned(),
        reason: reason.into(),
    }
}

/// Resolves a relative asset path while preventing traversal and symlink escapes.
pub(crate) fn safe_asset_path(root: &Path, relative: &Path) -> Result<PathBuf, ContentError> {
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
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
    let canonical = path.canonicalize().map_err(|source| ContentError::Read {
        path: path.clone(),
        source,
    })?;
    if !canonical.starts_with(canonical_root) || !canonical.is_file() {
        return Err(invalid(
            &path,
            "asset is outside its directory or is not a file",
        ));
    }
    Ok(path)
}

fn read_asset(path: &Path) -> Result<String, ContentError> {
    let text = fs::read_to_string(path)
        .map_err(|source| ContentError::Read {
            path: path.to_owned(),
            source,
        })?
        .replace("\r\n", "\n");
    if text.lines().any(|line| line.chars().any(char::is_control)) {
        return Err(invalid(path, "control characters and tabs are not allowed"));
    }
    if text.trim().is_empty() {
        return Err(invalid(path, "art is empty"));
    }
    Ok(text)
}

fn dimensions(text: &str) -> (usize, usize) {
    (
        text.lines().map(UnicodeWidthStr::width).max().unwrap_or(0),
        text.lines().count(),
    )
}

fn load_art_file(
    directory: &Path,
    relative: &Path,
    sources: &mut Vec<PathBuf>,
) -> Result<String, ContentError> {
    let path = safe_asset_path(directory, relative)?;
    let text = read_asset(&path)?;
    sources.push(path);
    Ok(text)
}

fn load_asset(path: &Path, sources: &mut Vec<PathBuf>) -> Result<ArtAsset, ContentError> {
    let text = read_asset(path)?;
    let definition: ArtDefinition =
        ron::from_str(&text).map_err(|error| invalid(path, error.to_string()))?;
    let directory = path
        .parent()
        .ok_or_else(|| invalid(path, "missing art directory"))?;
    if definition.variants.is_empty()
        || (definition.public && definition.attribution.trim().is_empty())
    {
        return Err(invalid(
            path,
            "art requires variants and public art requires attribution",
        ));
    }
    let mut names = BTreeSet::new();
    let mut variants = Vec::new();
    for variant in definition.variants {
        if variant.name.trim().is_empty()
            || !names.insert(variant.name.clone())
            || variant.min_width == 0
            || variant.min_height == 0
        {
            return Err(invalid(
                path,
                "variant names must be unique and sizes positive",
            ));
        }
        let text = load_art_file(directory, &variant.file, sources)?;
        let (width, height) = dimensions(&text);
        if width > usize::from(variant.min_width) || height > usize::from(variant.min_height) {
            return Err(invalid(
                path,
                format!("variant `{}` exceeds its declared size", variant.name),
            ));
        }
        variants.push(ArtVariant {
            name: variant.name,
            min_width: variant.min_width,
            min_height: variant.min_height,
            text,
        });
    }
    let animation = definition
        .animation
        .map(|animation| {
            if !(30..=2000).contains(&animation.frame_ms)
                || !(1..=10).contains(&animation.loops)
                || !(2..=32).contains(&animation.frames.len())
            {
                return Err(invalid(
                    path,
                    "animation needs 2–32 frames, 30–2000 ms, and 1–10 loops",
                ));
            }
            let frames = animation
                .frames
                .iter()
                .map(|frame| load_art_file(directory, frame, sources))
                .collect::<Result<Vec<_>, _>>()?;
            let (width, height) = dimensions(&frames[0]);
            if frames
                .iter()
                .any(|frame| dimensions(frame) != (width, height))
            {
                return Err(invalid(path, "animation frame dimensions differ"));
            }
            Ok(ArtAnimation {
                frames,
                frame_ms: animation.frame_ms,
                loops: animation.loops,
                width,
                height,
            })
        })
        .transpose()?;
    let uses_unicode = variants.iter().any(|variant| !variant.text.is_ascii())
        || animation
            .as_ref()
            .is_some_and(|animation| animation.frames.iter().any(|frame| !frame.is_ascii()));
    if uses_unicode && definition.ascii_fallback.is_none() {
        return Err(invalid(path, "Unicode art requires an ASCII fallback"));
    }
    sources.push(path.to_owned());
    Ok(ArtAsset {
        id: definition.id,
        variants,
        animation,
        ascii_fallback: definition.ascii_fallback,
        attribution: definition.attribution,
        public: definition.public,
    })
}

/// Loads all art.ron catalogs under the optional art directory.
pub(crate) fn load_art(
    root: &Path,
) -> Result<(BTreeMap<ContentId, ArtAsset>, Vec<PathBuf>), ContentError> {
    let directory = root.join("art");
    if !directory.exists() {
        return Ok((BTreeMap::new(), Vec::new()));
    }
    let canonical_root = root.canonicalize().map_err(|source| ContentError::Read {
        path: root.to_owned(),
        source,
    })?;
    let canonical_directory = directory
        .canonicalize()
        .map_err(|source| ContentError::Read {
            path: directory.clone(),
            source,
        })?;
    if !canonical_directory.starts_with(canonical_root) {
        return Err(invalid(&directory, "art directory is outside the campaign"));
    }
    let mut paths = Vec::new();
    for entry in walkdir::WalkDir::new(&directory).min_depth(1).max_depth(8) {
        let entry = entry.map_err(|source| ContentError::Walk {
            path: directory.clone(),
            source,
        })?;
        if entry.file_type().is_file() && entry.file_name() == "art.ron" {
            paths.push(entry.into_path());
        }
    }
    paths.sort();
    let mut assets = BTreeMap::new();
    let mut sources = Vec::new();
    for path in paths {
        let asset = load_asset(&path, &mut sources)?;
        if assets.insert(asset.id.clone(), asset).is_some() {
            return Err(invalid(&path, "duplicate art ID"));
        }
    }
    for asset in assets.values() {
        if let Some(fallback) = &asset.ascii_fallback {
            let valid = assets.get(fallback).is_some_and(|other| {
                other.variants.iter().all(|variant| variant.text.is_ascii())
                    && other.animation.as_ref().is_none_or(|animation| {
                        animation.frames.iter().all(|frame| frame.is_ascii())
                    })
            });
            if !valid {
                return Err(invalid(
                    &directory,
                    format!("art `{}` has an invalid ASCII fallback", asset.id),
                ));
            }
        }
    }
    sources.sort();
    sources.dedup();
    Ok((assets, sources))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{dimensions, load_asset, safe_asset_path};

    #[test]
    fn dimensions_use_terminal_cells() {
        assert_eq!(dimensions("abc\n界"), (3, 2));
    }

    #[test]
    fn traversal_is_rejected_before_filesystem_access() {
        for path in ["../secret", "/absolute", "a/../../secret", ""] {
            assert!(safe_asset_path(Path::new("missing"), Path::new(path)).is_err());
        }
    }

    #[test]
    fn invalid_art_reports_the_primary_failure() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/art-validation");
        for (name, reason) in [
            ("missing", "read"),
            ("width", "exceeds its declared size"),
            ("frames", "dimensions differ"),
            ("timing", "30–2000 ms"),
            ("attribution", "requires attribution"),
            ("fallback", "requires an ascii fallback"),
            ("traversal", "without traversal"),
        ] {
            let error = load_asset(&fixtures.join(format!("{name}.ron")), &mut Vec::new())
                .expect_err("invalid art must be rejected");
            assert!(
                error.to_string().to_lowercase().contains(reason),
                "{name}: {error}"
            );
        }
    }
}
