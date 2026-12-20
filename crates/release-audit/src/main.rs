//! Audits an allowlisted public staging directory for private content.

use std::{error::Error, fs, io::Read, path::Path};

use clap::Parser;
use walkdir::WalkDir;

const PRIVATE_MARKERS: &[&str] = &["wizarding-world-private"];
const FORBIDDEN_PATHS: &[&str] = &[
    ".git",
    ".obsidian",
    "source-notes",
    "provenance",
    "private-campaigns",
    "wizarding-world-private",
    "campaigns-private",
    ".storyforge",
    ".env",
];
const FORBIDDEN_EXTENSIONS: &[&str] = &["pdf", "xls", "xlsx", "docx", "odt"];

#[derive(Parser)]
struct Cli {
    /// The staged public release directory.
    #[arg(long)]
    root: std::path::PathBuf,
}

fn main() -> Result<(), Box<dyn Error>> {
    let failures = audit(&Cli::parse().root)?;
    if failures.is_empty() {
        println!("public release audit passed");
        return Ok(());
    }
    for failure in &failures {
        eprintln!("release audit failed: {failure}");
    }
    Err(format!("{} release audit failure(s)", failures.len()).into())
}

fn audit(root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let root = root.canonicalize()?;
    if !root.is_dir() {
        return Err("release root must be a directory".into());
    }
    let mut failures = Vec::new();
    let mut demo = false;
    let mut license = false;
    for entry in WalkDir::new(&root).follow_links(false) {
        let entry = entry?;
        let path = entry.path();
        let relative = path
            .strip_prefix(&root)?
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        if relative.is_empty() {
            continue;
        }
        if relative.starts_with("campaigns/arc-demo/") && entry.file_type().is_file() {
            demo = true;
        }
        if matches!(relative.as_str(), "license-apache" | "license-mit") {
            license |= entry.file_type().is_file();
        }
        if FORBIDDEN_PATHS
            .iter()
            .any(|marker| relative.split('/').any(|part| part.starts_with(marker)))
            || path
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|ext| {
                    FORBIDDEN_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
                })
        {
            failures.push(format!("forbidden path: {relative}"));
        }
        if entry.file_type().is_symlink() {
            failures.push(format!("symbolic link: {relative}"));
        } else if entry.file_type().is_file() && contains_private_marker(path)? {
            failures.push(format!("private content marker: {relative}"));
        }
    }
    if !demo {
        failures.push("public arc-demo content is missing".into());
    }
    if !license {
        failures.push("LICENSE-APACHE or LICENSE-MIT is missing".into());
    }
    failures.sort();
    Ok(failures)
}

fn contains_private_marker(path: &Path) -> Result<bool, Box<dyn Error>> {
    let mut file = fs::File::open(path)?;
    let overlap = PRIVATE_MARKERS
        .iter()
        .map(|marker| marker.len())
        .max()
        .unwrap_or(0);
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut tail = Vec::new();
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(false);
        }
        tail.extend(buffer[..count].iter().map(u8::to_ascii_lowercase));
        if PRIVATE_MARKERS.iter().any(|marker| {
            tail.windows(marker.len())
                .any(|part| part == marker.as_bytes())
        }) {
            return Ok(true);
        }
        let keep = tail.len().saturating_sub(overlap);
        tail.drain(..keep);
    }
}

#[cfg(test)]
mod tests {
    use super::{audit, contains_private_marker};
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn catches_private_paths_and_markers_across_read_boundaries() {
        let root = std::env::temp_dir().join(format!(
            "storyforge-audit-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(root.join("campaigns/arc-demo")).unwrap();
        fs::write(root.join("campaigns/arc-demo/campaign.toml"), "public").unwrap();
        fs::write(root.join("LICENSE-APACHE"), "license").unwrap();
        assert!(audit(&root).unwrap().is_empty());
        fs::create_dir(root.join("source-notes")).unwrap();
        let file = root.join("innocent.txt");
        fs::write(
            &file,
            format!("{}WIZARDING-WORLD-PRIVATE", "x".repeat(65_530)),
        )
        .unwrap();
        assert!(contains_private_marker(&file).unwrap());
        assert_eq!(audit(&root).unwrap().len(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}
