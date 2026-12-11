//! Terminal executable for Storyforge.

use std::{
    fs,
    path::{Path, PathBuf},
};

use clap::{Parser, Subcommand, ValueEnum};
use color_eyre::{Result, eyre::eyre};
use storyforge_content::{
    ChoiceDefinition, LoadedCampaign, Severity, load_campaign, load_ruleset, validate_campaign,
    validate_character, validate_ruleset,
};
use storyforge_core::{
    Ability, AbilityScores, CastingStyle, CharacterAggregate, CombatAction, CombatOutcome,
    ContentId, DuelSetup, GameCommand, GameEngine, GameEvent, PlayerCharacter,
    SceneChoiceSelection, SpellSlotState, SpellcastingState,
};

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
    /// Plays a campaign pack in the terminal UI.
    Play {
        #[arg(long)]
        pack: PathBuf,
    },
    Validate {
        #[arg(long)]
        pack: PathBuf,
        #[arg(long)]
        strict: bool,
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
    /// Checks campaign loading, validation, fingerprinting, and save location.
    Doctor {
        #[arg(long)]
        pack: PathBuf,
    },
    /// Validates and canonicalizes a generic character RON document.
    Character {
        #[command(subcommand)]
        command: CharacterCommand,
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

fn main() -> Result<()> {
    color_eyre::install()?;
    let cli = Cli::parse();

    match cli.command {
        Some(Command::Play { pack }) => play_pack(&pack),
        Some(Command::Validate { pack, strict }) => validate_pack(&pack, strict),
        Some(Command::ValidateRuleset { ruleset, strict }) => {
            validate_ruleset_pack(&ruleset, strict)
        }
        Some(Command::Headless { pack, route, seed }) => run_headless(&pack, route, seed),
        Some(Command::Doctor { pack }) => doctor_pack(&pack),
        Some(Command::Character { command }) => run_character_command(command),
        None => play_campaign_menu(Path::new("campaigns")),
    }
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
fn play_pack(pack: &Path) -> Result<()> {
    let app = App::load_pack(pack)?;
    ratatui::run(|terminal| app.run(terminal))?;
    Ok(())
}

/// Opens the campaign loader when no explicit pack was supplied.
fn play_campaign_menu(root: &Path) -> Result<()> {
    let app = App::campaign_menu(root)?;
    ratatui::run(|terminal| app.run(terminal))?;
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

/// Reports whether a campaign is safe to load with the current runtime.
fn doctor_pack(pack: &Path) -> Result<()> {
    let campaign = load_campaign(pack)?;
    let diagnostics = validate_campaign(&campaign);
    for diagnostic in &diagnostics {
        println!(
            "{:?} {}: {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        );
    }
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        return Err(eyre!("campaign doctor found validation errors"));
    }
    println!(
        "campaign: {} {}",
        campaign.manifest.id, campaign.manifest.version
    );
    println!(
        "ruleset: {} {}",
        campaign.ruleset.manifest.id, campaign.ruleset.manifest.version
    );
    println!("ruleset fingerprint: {}", campaign.ruleset.fingerprint);
    println!("fingerprint: {}", campaign.fingerprint);
    println!(
        "save: {}",
        campaign.root.join(".storyforge-save.ron").display()
    );
    println!("doctor: ok");
    Ok(())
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
