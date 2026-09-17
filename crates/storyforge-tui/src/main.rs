//! Terminal executable for Storyforge.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use color_eyre::{Result, eyre::eyre};
use storyforge_content::{Severity, load_campaign, validate_campaign};

mod action;
mod app;
mod dice_tray;
mod layout;
mod theme;
mod ui;

use app::App;

#[derive(Debug, Parser)]
#[command(name = "storyforge", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    Validate {
        #[arg(long)]
        pack: PathBuf,
        #[arg(long)]
        strict: bool,
    },
}

fn main() -> Result<()> {
    color_eyre::install()?;
    let cli = Cli::parse();

    match cli.command {
        Some(Command::Validate { pack, strict }) => validate_pack(&pack, strict),
        None => {
            let app = App::load_pack(Path::new("campaigns/academy-demo"))?;
            ratatui::run(|terminal| app.run(terminal))?;
            Ok(())
        }
    }
}

fn validate_pack(pack: &Path, strict: bool) -> Result<()> {
    let campaign = load_campaign(pack)?;
    let diagnostics = validate_campaign(&campaign);

    for diagnostic in &diagnostics {
        println!(
            "{:?} {}: {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        );
    }

    let error_count = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .count();
    let warning_count = diagnostics.len().saturating_sub(error_count);

    println!(
        "{} {}: {} scenes, {} warnings, {} errors",
        campaign.manifest.id,
        campaign.manifest.version,
        campaign.scenes.len(),
        warning_count,
        error_count
    );

    if error_count > 0 || strict && warning_count > 0 {
        return Err(eyre!("campaign validation failed"));
    }

    Ok(())
}
