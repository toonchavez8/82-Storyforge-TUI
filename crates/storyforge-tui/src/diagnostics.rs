//! Local diagnostic logs and panic reporting.

use std::{backtrace::Backtrace, env, fs, io, path::PathBuf, sync::Mutex};

/// Returns the local log location, with an explicit override for tests.
pub(crate) fn log_path() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("STORYFORGE_LOG") {
        return Ok(path.into());
    }
    let root = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
    };
    root.map(|path| path.join("Storyforge/storyforge.log"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no local log directory"))
}

/// Starts file-only logging so terminal output remains intact.
pub(crate) fn initialize() -> io::Result<()> {
    let path = log_path()?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing_subscriber::filter::LevelFilter::INFO)
        .with_writer(Mutex::new(file))
        .try_init()
        .map_err(io::Error::other)?;
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(backtrace = %Backtrace::force_capture(), "application panic");
        previous(info);
        eprintln!("Storyforge stopped. Run doctor and review the local log before sharing it.");
    }));
    Ok(())
}
