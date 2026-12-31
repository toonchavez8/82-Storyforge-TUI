//! Runs deterministic combat route fixtures through the normal game engine.
//!
//! These fixtures reuse campaign content and serialize the state before their
//! final action so the CLI checks the same command, event, and resume boundary
//! as a saved encounter.

use std::path::Path;

use clap::ValueEnum;
use color_eyre::{Result, eyre::eyre};
use storyforge_content::{
    ChoiceDefinition, LoadedCampaign, Severity, load_campaign, validate_campaign,
};
use storyforge_core::{
    Ability, AbilityScores, CastingStyle, CombatAction, CombatOutcome, ContentId, DuelSetup,
    GameCommand, GameEngine, GameEvent, PlayerCharacter, SceneChoiceSelection, SpellSlotState,
    SpellcastingState,
};

use crate::app;

/// Deterministic outcome requested from the headless duel fixture.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum HeadlessRoute {
    Victory,
    Escape,
    Defeat,
}

/// Runs a content-backed combat route without terminal I/O.
pub(crate) fn run(pack: &Path, route: HeadlessRoute, seed: u64) -> Result<()> {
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

    // A serialization boundary catches fixtures that rely on transient state.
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
    let events = finish_route_action(&mut engine, route, action);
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

fn finish_route_action(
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

/// Finds an authored choice used to build a route fixture.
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

/// Converts authored content into the serializable core command payload.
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

/// Builds a valid level-one caster for CLI-only route fixtures.
pub(crate) fn headless_character(hp: i32) -> PlayerCharacter {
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
