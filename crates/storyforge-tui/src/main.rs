//! Terminal executable for Storyforge.

use std::{
    fs,
    path::{Path, PathBuf},
};

use clap::{Parser, Subcommand, ValueEnum};
use color_eyre::{Result, eyre::eyre};
use storyforge_content::{
    ChoiceDefinition, LoadedCampaign, Severity, create_pack, load_campaign,
    load_campaign_with_mods, load_ruleset, mod_id, read_local_mods, validate_campaign,
    validate_character, validate_ruleset, write_local_mods,
};
use storyforge_core::{
    Ability, AbilityScores, CastingStyle, CharacterAggregate, CombatAction, CombatOutcome,
    ContentId, DuelSetup, GameCommand, GameEngine, GameEvent, PlayerCharacter,
    SceneChoiceSelection, SpellSlotState, SpellcastingState,
};

mod accessibility;
mod action;
mod animation;
mod app;
mod diagnostics;
mod dice_tray;
mod layout;
mod simulate;
mod terminal;
mod theme;
mod transcript;
mod ui;

use accessibility::{AccessibilitySettings, BorderMode, ColorMode, ContentPreference};
use app::App;

#[derive(Debug, Parser)]
#[command(name = "storyforge", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Plays a campaign pack in the terminal UI.
    Play {
        #[arg(long)]
        pack: PathBuf,
        /// Play using line-oriented input and output without terminal control sequences.
        #[arg(long)]
        transcript: bool,
        /// Enable the mods explicitly selected in the campaign's local configuration.
        #[arg(long)]
        with_mods: bool,
    },
    /// Reads or updates terminal preferences stored outside campaign saves.
    Settings {
        #[arg(long, value_enum)]
        color: Option<ColorMode>,
        #[arg(long, value_enum)]
        borders: Option<BorderMode>,
        #[arg(long)]
        reduced_motion: Option<bool>,
        #[arg(long)]
        instant_text: Option<bool>,
        #[arg(long)]
        persistent_hints: Option<bool>,
        #[arg(long)]
        confirm_combat_actions: Option<bool>,
        /// Set a content tag preference, for example --content academy.tag.spiders=reduce.
        #[arg(long = "content", value_name = "TAG=allow|reduce|skip")]
        content: Vec<String>,
    },
    Validate {
        #[arg(long)]
        pack: PathBuf,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        with_mods: bool,
    },
    /// Manage explicitly selected local campaign mods.
    Mods {
        #[command(subcommand)]
        command: ModsCommand,
    },
    /// Creates a playable campaign starter in a new directory.
    NewPack {
        id: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// Validates a standalone character ruleset pack.
    ValidateRuleset {
        #[arg(long)]
        ruleset: PathBuf,
        #[arg(long)]
        strict: bool,
    },
    /// Runs deterministic victory, escape, or defeat combat fixtures.
    Headless {
        #[arg(long)]
        pack: PathBuf,
        #[arg(long, value_enum, default_value_t = HeadlessRoute::Victory)]
        route: HeadlessRoute,
        #[arg(long, default_value_t = 42)]
        seed: u64,
    },
    /// Runs deterministic development simulations through the combat engine.
    Simulate {
        #[command(subcommand)]
        command: SimulateCommand,
    },
    /// Checks campaign loading, validation, fingerprinting, and save location.
    Doctor {
        #[arg(long)]
        pack: Option<PathBuf>,
        /// Inspect a save's metadata without displaying its payload.
        #[arg(long)]
        save: Option<PathBuf>,
        /// Write the report to a file for review.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Validates and canonicalizes a generic character RON document.
    Character {
        #[command(subcommand)]
        command: CharacterCommand,
    },
}

#[derive(Debug, Subcommand)]
enum ModsCommand {
    /// Lists locally selected mods in load order.
    List {
        #[arg(long)]
        pack: PathBuf,
    },
    /// Adds a mod after validating the complete selection.
    Add {
        path: PathBuf,
        #[arg(long)]
        pack: PathBuf,
    },
    /// Removes a mod when the remaining selection is valid.
    Remove {
        id: String,
        #[arg(long)]
        pack: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum CharacterCommand {
    /// Validates a character document against a ruleset pack.
    Validate {
        #[arg(long)]
        ruleset: PathBuf,
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        strict: bool,
    },
    /// Imports a character document and writes canonical RON after validation.
    Import {
        #[arg(long)]
        ruleset: PathBuf,
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    /// Exports a character document and validates it against a ruleset pack.
    Export {
        #[arg(long)]
        ruleset: PathBuf,
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum HeadlessRoute {
    Victory,
    Escape,
    Defeat,
}

#[derive(Debug, Subcommand)]
enum SimulateCommand {
    /// Simulates an authored combat encounter across consecutive seeds.
    Combat {
        /// Stable encounter identifier.
        encounter: String,
        /// Campaign containing the encounter.
        #[arg(long, default_value = "campaigns/shattered-observatory")]
        pack: PathBuf,
        /// Number of consecutive seeds.
        #[arg(long, default_value_t = 100)]
        runs: u32,
        /// First encounter seed.
        #[arg(long, default_value_t = 1)]
        first_seed: u64,
        /// Maximum rounds per run.
        #[arg(long, default_value_t = 30)]
        max_rounds: u32,
        /// Spend the headless character's one first-level slot before using cantrips.
        #[arg(long)]
        limited_resources: bool,
        /// Disable objectives and hazards to measure the authored duel's damage race.
        #[arg(long)]
        combat_only: bool,
        /// Recruit this authored companion and let them use the Support tactic.
        #[arg(long)]
        support_companion: Option<String>,
        /// Write the exact report totals as JSON.
        #[arg(long)]
        output: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    // Saved encounters contain nested RON data. Windows' default main-thread
    // stack can be too small for debug builds when a full combat log resumes.
    std::thread::Builder::new()
        .name("storyforge".to_owned())
        .stack_size(16 * 1024 * 1024)
        .spawn(run_cli)?
        .join()
        .map_err(|_| eyre!("the Storyforge runtime thread panicked"))?
}

fn run_cli() -> Result<()> {
    color_eyre::install()?;
    if let Err(error) = diagnostics::initialize() {
        eprintln!("Local diagnostic logging is unavailable: {error}");
    }
    let cli = Cli::parse();

    match cli.command {
        Some(Command::Play {
            pack,
            transcript,
            with_mods,
        }) => play_pack(&pack, transcript, with_mods),
        Some(Command::Settings {
            color,
            borders,
            reduced_motion,
            instant_text,
            persistent_hints,
            confirm_combat_actions,
            content,
        }) => configure_settings(
            color,
            borders,
            reduced_motion,
            instant_text,
            persistent_hints,
            confirm_combat_actions,
            content,
        ),
        Some(Command::Validate {
            pack,
            strict,
            with_mods,
        }) => validate_pack(&pack, strict, with_mods),
        Some(Command::Mods { command }) => run_mods(&command),
        Some(Command::NewPack { id, output }) => {
            create_pack(&id, &output)?;
            println!("created campaign `{id}` at {}", output.display());
            Ok(())
        }
        Some(Command::ValidateRuleset { ruleset, strict }) => {
            validate_ruleset_pack(&ruleset, strict)
        }
        Some(Command::Headless { pack, route, seed }) => run_headless(&pack, route, seed),
        Some(Command::Simulate {
            command:
                SimulateCommand::Combat {
                    encounter,
                    pack,
                    runs,
                    first_seed,
                    max_rounds,
                    limited_resources,
                    combat_only,
                    support_companion,
                    output,
                },
        }) => simulate::combat(simulate::CombatOptions {
            pack: &pack,
            encounter: &encounter,
            runs,
            first_seed,
            max_rounds,
            limited_resources,
            combat_only,
            support_companion: support_companion.as_deref(),
            output: output.as_deref(),
        }),
        Some(Command::Doctor { pack, save, output }) => {
            doctor_report(pack.as_deref(), save.as_deref(), output.as_deref())
        }
        Some(Command::Character { command }) => run_character_command(command),
        None => play_campaign_menu(Path::new("campaigns")),
    }
}

fn configure_settings(
    color: Option<ColorMode>,
    borders: Option<BorderMode>,
    reduced_motion: Option<bool>,
    instant_text: Option<bool>,
    persistent_hints: Option<bool>,
    confirm_combat_actions: Option<bool>,
    content: Vec<String>,
) -> Result<()> {
    let mut settings = AccessibilitySettings::load()?;
    let changed = color.is_some()
        || borders.is_some()
        || reduced_motion.is_some()
        || instant_text.is_some()
        || persistent_hints.is_some()
        || confirm_combat_actions.is_some()
        || !content.is_empty();
    if let Some(value) = color {
        settings.color_mode = value;
    }
    if let Some(value) = borders {
        settings.border_mode = value;
    }
    if let Some(value) = reduced_motion {
        settings.reduced_motion = value;
    }
    if let Some(value) = instant_text {
        settings.instant_text = value;
    }
    if let Some(value) = persistent_hints {
        settings.persistent_hints = value;
    }
    if let Some(value) = confirm_combat_actions {
        settings.confirm_combat_actions = value;
    }
    for entry in content {
        let (tag, preference) = entry
            .split_once('=')
            .ok_or_else(|| eyre!("expected TAG=allow|reduce|skip"))?;
        let tag = ContentId::new(tag)?;
        let preference = match preference {
            "allow" => ContentPreference::Allow,
            "reduce" => ContentPreference::Reduce,
            "skip" => ContentPreference::Skip,
            _ => return Err(eyre!("expected TAG=allow|reduce|skip")),
        };
        settings.content.insert(tag.to_string(), preference);
    }
    if changed {
        settings.save()?;
    }
    println!(
        "{}",
        ron::ser::to_string_pretty(&settings, ron::ser::PrettyConfig::default())?
    );
    Ok(())
}

fn run_character_command(command: CharacterCommand) -> Result<()> {
    match command {
        CharacterCommand::Validate {
            ruleset,
            input,
            strict,
        } => {
            let (character, ruleset) = load_character_document(&ruleset, &input)?;
            let diagnostics = validate_character(&character, &ruleset);
            print_diagnostics(&diagnostics);
            let errors = diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .count();
            let warnings = diagnostics.len().saturating_sub(errors);
            if errors > 0 || (strict && warnings > 0) {
                return Err(eyre!("character validation failed"));
            }
            println!("valid character: {}", character.identity.name);
            Ok(())
        }
        CharacterCommand::Import {
            ruleset,
            input,
            output,
        }
        | CharacterCommand::Export {
            ruleset,
            input,
            output,
        } => {
            let (character, ruleset) = load_character_document(&ruleset, &input)?;
            let diagnostics = validate_character(&character, &ruleset);
            print_diagnostics(&diagnostics);
            if diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == Severity::Error)
            {
                return Err(eyre!("character validation failed"));
            }
            let document = ron::ser::to_string_pretty(&character, ron::ser::PrettyConfig::new())?;
            fs::write(&output, document)?;
            println!(
                "wrote character `{}` to {}",
                character.identity.name,
                output.display()
            );
            Ok(())
        }
    }
}

fn run_mods(command: &ModsCommand) -> Result<()> {
    let pack = match command {
        ModsCommand::List { pack }
        | ModsCommand::Add { pack, .. }
        | ModsCommand::Remove { pack, .. } => pack,
    };
    let mut selected = read_local_mods(pack)?;
    match command {
        ModsCommand::List { .. } => {
            let campaign = load_campaign_with_mods(pack, &selected)?;
            for item in campaign.mods {
                println!("{} {} {}", item.id, item.version, item.fingerprint);
            }
            return Ok(());
        }
        ModsCommand::Add { path, .. } => {
            let path = path.canonicalize()?;
            let id = mod_id(&path)?;
            if selected.iter().any(|item| item.id == id) {
                return Err(eyre!("mod `{id}` is already selected"));
            }
            selected.push(storyforge_content::LocalMod { id, path });
        }
        ModsCommand::Remove { id, .. } => {
            let old_len = selected.len();
            selected.retain(|item| item.id != *id);
            if selected.len() == old_len {
                return Err(eyre!("mod `{id}` is not selected"));
            }
        }
    }
    let campaign = load_campaign_with_mods(pack, &selected)?;
    if validate_campaign(&campaign)
        .iter()
        .any(|item| item.severity == Severity::Error)
    {
        return Err(eyre!("selected mods fail campaign validation"));
    }
    write_local_mods(pack, &selected)?;
    println!("saved {} selected mod(s)", selected.len());
    Ok(())
}

fn load_character_document(
    ruleset_path: &Path,
    character_path: &Path,
) -> Result<(CharacterAggregate, storyforge_content::LoadedRuleset)> {
    let ruleset = load_ruleset(ruleset_path)?;
    let text = fs::read_to_string(character_path)?;
    let character = ron::from_str(&text)?;
    Ok((character, ruleset))
}

fn print_diagnostics(diagnostics: &[storyforge_content::Diagnostic]) {
    for diagnostic in diagnostics {
        println!(
            "{:?} {}: {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        );
    }
}

/// Loads and validates one standalone ruleset pack for content authors.
fn validate_ruleset_pack(path: &Path, strict: bool) -> Result<()> {
    let ruleset = load_ruleset(path)?;
    let diagnostics = validate_ruleset(&ruleset);
    for diagnostic in &diagnostics {
        println!(
            "{:?} {}: {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        );
    }
    let errors = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .count();
    let warnings = diagnostics.len().saturating_sub(errors);
    println!(
        "{} {}: {} abilities, {} skills, {} options, {warnings} warnings, {errors} errors",
        ruleset.manifest.id,
        ruleset.manifest.version,
        ruleset.catalog.abilities.len(),
        ruleset.catalog.skills.len(),
        ruleset.catalog.options.len(),
    );
    if errors > 0 || (strict && warnings > 0) {
        return Err(eyre!("ruleset validation failed"));
    }
    Ok(())
}

/// Loads and plays one campaign through the standard terminal lifecycle.
fn play_pack(pack: &Path, transcript: bool, with_mods: bool) -> Result<()> {
    let mut app = if with_mods {
        App::load_pack_with_mods(pack)?
    } else {
        App::load_pack(pack)?
    };
    app.configure_settings(AccessibilitySettings::load()?);
    if transcript {
        return transcript::run(&mut app, std::io::stdin().lock(), std::io::stdout().lock());
    }
    terminal::run(|terminal| app.run(terminal))?;
    Ok(())
}

/// Opens the campaign loader when no explicit pack was supplied.
fn play_campaign_menu(root: &Path) -> Result<()> {
    let mut app = App::campaign_menu(root)?;
    app.configure_settings(AccessibilitySettings::load()?);
    terminal::run(|terminal| app.run(terminal))?;
    Ok(())
}

/// Runs a small content-backed combat route without terminal I/O.
fn run_headless(pack: &Path, route: HeadlessRoute, seed: u64) -> Result<()> {
    let campaign = load_campaign(pack)?;
    let diagnostics = validate_campaign(&campaign);
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        return Err(eyre!("campaign validation failed"));
    }
    let route_scene = ContentId::new("academy.scene.route-found")?;
    let choice = campaign_choice(&campaign, &route_scene, "practice-ring")?;
    let mut setup = choice
        .combat
        .clone()
        .ok_or_else(|| eyre!("headless fixture has no duel setup"))?;
    let hp = match route {
        HeadlessRoute::Victory => {
            setup.enemy_hp = 1;
            setup.enemy_ac = 1;
            setup.enemy_attack_bonus = -20;
            8
        }
        HeadlessRoute::Escape => {
            setup.escape_dc = 1;
            8
        }
        HeadlessRoute::Defeat => {
            setup.enemy_hp = 100;
            setup.enemy_ac = 20;
            setup.enemy_attack_bonus = 20;
            1
        }
    };
    let inventory_rules = campaign.ruleset.inventory_rules()?;
    let ruleset_catalog = campaign.ruleset.catalog.clone();
    let loot_rules = campaign.loot_rules()?;
    let mut engine = GameEngine::new_with_loot_rules(
        app::initial_game_state(&campaign)?,
        seed,
        inventory_rules.clone(),
        ruleset_catalog.clone(),
        loot_rules.clone(),
    );
    engine.dispatch(GameCommand::InstallCharacter {
        character: Box::new(headless_character(hp)),
    });
    let arrival_choice = campaign_choice(
        &campaign,
        &campaign.manifest.entry_scene,
        "take-service-stair",
    )?;
    engine.dispatch(GameCommand::ChooseSceneChoice {
        choice: Box::new(choice_selection(arrival_choice, None)),
    });
    if engine.state().active_scene != route_scene {
        return Err(eyre!("headless fixture did not reach the duel approach"));
    }
    engine.dispatch(GameCommand::ChooseSceneChoice {
        choice: Box::new(choice_selection(choice, Some(setup))),
    });
    let checkpoint = ron::ser::to_string(engine.state())?;
    let resumed_state = ron::from_str(&checkpoint)?;
    let mut engine = GameEngine::new_with_loot_rules(
        resumed_state,
        seed,
        inventory_rules,
        ruleset_catalog,
        loot_rules,
    );

    let action = match route {
        HeadlessRoute::Victory | HeadlessRoute::Defeat => CombatAction::CastCantrip,
        HeadlessRoute::Escape => CombatAction::AttemptEscape,
    };
    let events = finish_headless_route_action(&mut engine, route, action);
    let outcome = events.iter().find_map(|event| match event {
        GameEvent::CombatEnded { outcome, .. } => Some(*outcome),
        _ => None,
    });
    if outcome
        != Some(match route {
            HeadlessRoute::Victory => CombatOutcome::Victory,
            HeadlessRoute::Escape => CombatOutcome::Escaped,
            HeadlessRoute::Defeat => CombatOutcome::Defeat,
        })
    {
        return Err(eyre!("headless route did not reach its expected outcome"));
    }
    println!(
        "headless {:?}: {} ({} events, {} RNG steps)",
        route,
        engine.state().active_scene,
        events.len(),
        engine.state().rng_counter
    );
    Ok(())
}

fn finish_headless_route_action(
    engine: &mut GameEngine,
    route: HeadlessRoute,
    action: CombatAction,
) -> Vec<GameEvent> {
    let first_events = engine.dispatch(GameCommand::CombatAction { action });
    if matches!(route, HeadlessRoute::Victory)
        && !first_events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatEnded { .. }))
        && engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.enemy_hp == 0)
    {
        engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::CastCantrip,
        })
    } else {
        first_events
    }
}

/// Finds one authored choice for the headless route fixture.
fn campaign_choice<'a>(
    campaign: &'a LoadedCampaign,
    scene_id: &ContentId,
    choice_id: &str,
) -> Result<&'a ChoiceDefinition> {
    campaign
        .scene(scene_id)
        .and_then(|scene| scene.choices.iter().find(|choice| choice.id == choice_id))
        .ok_or_else(|| eyre!("headless fixture choice `{choice_id}` is missing"))
}

/// Converts content data into the core command boundary.
fn choice_selection(choice: &ChoiceDefinition, combat: Option<DuelSetup>) -> SceneChoiceSelection {
    SceneChoiceSelection {
        choice_id: choice.id.clone(),
        hidden: choice.hidden,
        disabled: choice.disabled,
        condition: choice.condition.clone(),
        target: choice.target.clone(),
        effects: choice.effects.clone(),
        check: choice.check.clone(),
        combat: combat.or_else(|| choice.combat.clone()),
    }
}

fn append_doctor_save(report: &mut String, path: &Path) -> Result<bool> {
    use std::fmt::Write as _;

    if let Ok(summary) = app::save_summary(path) {
        writeln!(report, "{summary}")?;
        Ok(true)
    } else {
        writeln!(report, "save: unreadable")?;
        Ok(false)
    }
}

fn append_doctor_campaign(report: &mut String, pack: &Path, inspect_save: bool) -> Result<bool> {
    use std::fmt::Write as _;

    let Ok(campaign) = load_campaign(pack) else {
        writeln!(report, "campaign: could not load; run validate for details")?;
        return Ok(false);
    };
    writeln!(
        report,
        "campaign: {} {} (schema {})",
        campaign.manifest.id, campaign.manifest.version, campaign.manifest.schema_version
    )?;
    writeln!(
        report,
        "ruleset: {} {}",
        campaign.ruleset.manifest.id, campaign.ruleset.manifest.version
    )?;
    writeln!(
        report,
        "ruleset fingerprint: {}",
        campaign.ruleset.fingerprint
    )?;
    writeln!(report, "fingerprint: {}", campaign.fingerprint)?;
    let checks = validate_campaign(&campaign);
    for check in &checks {
        writeln!(report, "{:?}: {}", check.severity, check.code)?;
    }
    let mut valid = !checks.iter().any(|check| check.severity == Severity::Error);
    if inspect_save {
        let path = pack.join(".storyforge-save.ron");
        if path.is_file() {
            valid &= append_doctor_save(report, &path)?;
        } else {
            writeln!(report, "save: absent")?;
        }
    }
    Ok(valid)
}

/// Produces a reviewable report without story text, player names, or local paths.
fn doctor_report(pack: Option<&Path>, save: Option<&Path>, output: Option<&Path>) -> Result<()> {
    use std::fmt::Write as _;

    let mut report = String::new();
    let mut valid = true;
    writeln!(report, "Storyforge {}", env!("CARGO_PKG_VERSION"))?;
    writeln!(
        report,
        "system: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    )?;
    writeln!(report, "terminal: {:?}", crossterm::terminal::size().ok())?;
    writeln!(
        report,
        "color disabled: {}",
        std::env::var_os("NO_COLOR").is_some()
    )?;
    writeln!(
        report,
        "settings: {}",
        if accessibility::AccessibilitySettings::path().is_ok() {
            "local configuration available"
        } else {
            "unavailable"
        }
    )?;
    writeln!(
        report,
        "log: {}",
        if diagnostics::log_path().is_ok() {
            "local Storyforge log or STORYFORGE_LOG override"
        } else {
            "unavailable"
        }
    )?;
    if let Some(pack) = pack {
        valid &= append_doctor_campaign(&mut report, pack, save.is_none())?;
    }
    if let Some(save) = save {
        valid &= append_doctor_save(&mut report, save)?;
    }
    writeln!(report, "doctor: {}", if valid { "ok" } else { "failed" })?;
    if let Some(path) = output {
        fs::write(path, report)?;
    } else {
        print!("{report}");
    }
    if valid {
        Ok(())
    } else {
        Err(eyre!("doctor found problems"))
    }
}

/// Builds a valid level-one caster for CLI-only route fixtures.
fn headless_character(hp: i32) -> PlayerCharacter {
    let mut slots = [SpellSlotState {
        remaining: 0,
        maximum: 0,
    }; 9];
    slots[0] = SpellSlotState {
        remaining: 1,
        maximum: 1,
    };
    PlayerCharacter {
        name: "Headless Caster".to_owned(),
        pronouns: "they/them".to_owned(),
        level: 1,
        experience: 0,
        abilities: AbilityScores {
            strength: 10,
            dexterity: 10,
            constitution: 10,
            intelligence: 16,
            wisdom: 10,
            charisma: 10,
        },
        background: ContentId::new("headless.background").expect("static ID is valid"),
        casting_style: CastingStyle::Intellect,
        study_interest: ContentId::new("headless.study").expect("static ID is valid"),
        affiliation: ContentId::new("headless.affiliation").expect("static ID is valid"),
        equipment_package: ContentId::new("headless.equipment").expect("static ID is valid"),
        wand: ContentId::new("headless.wand").expect("static ID is valid"),
        companion: ContentId::new("headless.companion").expect("static ID is valid"),
        traits: vec![
            ContentId::new("headless.trait.one").expect("static ID is valid"),
            ContentId::new("headless.trait.two").expect("static ID is valid"),
        ],
        skill_proficiencies: Vec::new(),
        hp,
        spellcasting: SpellcastingState {
            casting_ability: Ability::Intelligence,
            known_cantrips: Vec::new(),
            known_spells: Vec::new(),
            prepared_spells: Vec::new(),
            slots,
        },
    }
}

fn validate_pack(pack: &Path, strict: bool, with_mods: bool) -> Result<()> {
    let campaign = if with_mods {
        load_campaign_with_mods(pack, &read_local_mods(pack)?)?
    } else {
        load_campaign(pack)?
    };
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{HeadlessRoute, run_headless};

    fn demo_pack() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo")
    }

    #[test]
    fn headless_victory_route_survives_checkpoint_resume() {
        run_headless(&demo_pack(), HeadlessRoute::Victory, 42)
            .expect("victory fixture should complete");
    }

    #[test]
    fn headless_escape_route_survives_checkpoint_resume() {
        run_headless(&demo_pack(), HeadlessRoute::Escape, 42)
            .expect("escape fixture should complete");
    }

    #[test]
    fn headless_defeat_route_survives_checkpoint_resume() {
        run_headless(&demo_pack(), HeadlessRoute::Defeat, 42)
            .expect("defeat fixture should complete");
    }
}
