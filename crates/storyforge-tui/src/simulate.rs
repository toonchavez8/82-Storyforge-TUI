//! CLI-facing combat simulation setup, reporting, and JSON output.

use std::{fs, path::Path};

use color_eyre::{Result, eyre::eyre};
use storyforge_content::{Severity, load_campaign, validate_campaign};
use storyforge_core::{ContentId, GameEngine};
use storyforge_sim::Request;

use crate::app;

mod runner;

use runner::{damage_race_setup, run_encounter};

fn average(total: u64, runs: u32) -> String {
    let hundredths = (u128::from(total) * 100 + u128::from(runs) / 2) / u128::from(runs);
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// Inputs that define one repeatable combat simulation request.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CombatOptions<'a> {
    /// Validated campaign path.
    pub(crate) pack: &'a Path,
    /// Authored encounter ID.
    pub(crate) encounter: &'a str,
    /// Number of consecutive seeds.
    pub(crate) runs: u32,
    /// First seed in the sequence.
    pub(crate) first_seed: u64,
    /// Round limit for each run.
    pub(crate) max_rounds: u32,
    /// Spend the headless character's one first-level slot before cantrips.
    pub(crate) limited_resources: bool,
    /// Disable objective and hazard behavior to compare the duel damage race.
    pub(crate) combat_only: bool,
    /// Authored companion to configure for direct Support actions.
    pub(crate) support_companion: Option<&'a str>,
    /// Optional path for the JSON report.
    pub(crate) output: Option<&'a Path>,
}

/// Runs a fixed player policy against an encounter in a validated campaign.
pub(crate) fn combat(options: CombatOptions<'_>) -> Result<()> {
    let CombatOptions {
        pack,
        encounter,
        runs,
        first_seed,
        max_rounds,
        limited_resources,
        combat_only,
        support_companion,
        output,
    } = options;
    let campaign = load_campaign(pack)?;
    if validate_campaign(&campaign)
        .iter()
        .any(|item| item.severity == Severity::Error)
    {
        return Err(eyre!("campaign validation failed"));
    }
    let setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .filter_map(|choice| choice.combat.as_ref())
        .find(|setup| setup.encounter_id.as_str() == encounter)
        .ok_or_else(|| eyre!("unknown encounter `{encounter}`"))?;
    let initial = app::initial_game_state(&campaign)?;
    let inventory = campaign.ruleset.inventory_rules()?;
    let rules = campaign.ruleset.catalog.clone();
    let loot = campaign.loot_rules()?;
    let social_rules = campaign
        .social_rules()
        .map_err(color_eyre::eyre::Report::msg)?;
    let support_companion = support_companion
        .map(ContentId::new)
        .transpose()
        .map_err(|reason| eyre!(reason))?;
    let request = Request {
        encounter: encounter.into(),
        first_seed,
        runs,
        max_rounds,
        limited_resources,
        combat_only,
        support_companion: support_companion.as_ref().map(ToString::to_string),
    };
    let simulation_setup = if combat_only {
        damage_race_setup(setup)
    } else {
        setup.clone()
    };
    let report = storyforge_sim::simulate(&request, |seed, limit| {
        let engine = GameEngine::new_with_loot_rules(
            initial.clone(),
            seed,
            inventory.clone(),
            rules.clone(),
            loot.clone(),
        )
        .with_social_rules(social_rules.clone());
        run_encounter(
            engine,
            &simulation_setup,
            limit,
            support_companion.as_ref(),
            limited_resources,
        )
    })?;
    println!(
        "Runs: {}  Victories: {}  Defeats: {}  Other: {}  Stalled: {}",
        report.runs, report.victories, report.defeats, report.other, report.stalled
    );
    println!(
        "Rounds: {}–{}, average {}",
        report.minimum_rounds,
        report.maximum_rounds,
        average(report.total_rounds, report.runs)
    );
    println!(
        "Average slots: {}  Sorcery points: {}  Reactions: {}",
        average(report.total_slots_spent, report.runs),
        average(report.total_sorcery_points_spent, report.runs),
        average(report.total_reactions, report.runs)
    );
    if let Some(actor) = &report.support_companion {
        println!(
            "Support companion {actor}: {} actions, {} aids, {} slots spent",
            average(report.total_companion_actions, report.runs),
            average(report.total_companion_aids, report.runs),
            average(report.total_companion_slots_spent, report.runs),
        );
    }
    if let Some(path) = output {
        fs::write(path, serde_json::to_string_pretty(&report)?)?;
    }
    Ok(())
}
