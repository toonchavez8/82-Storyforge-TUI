//! Deterministic encounter policy and event accounting for combat simulations.

use std::io;

use storyforge_core::{
    CombatOutcome, CompanionAction, CompanionEvent, ContentId, DuelSetup, GameCommand, GameEngine,
    GameEvent, MagicEvent,
};
use storyforge_sim::{Outcome, Run};

use crate::headless_character;

mod policy;

use policy::{configure_support_companion, next_events, support_aid_events};

/// Disables objective and hazard behavior while preserving the authored duel.
pub(super) fn damage_race_setup(setup: &DuelSetup) -> DuelSetup {
    let mut setup = setup.clone();
    if let Some(tactics) = setup
        .battlefield
        .as_mut()
        .and_then(|field| field.tactics.as_mut())
    {
        for objective in &mut tactics.objectives {
            objective.required = false;
        }
        tactics.threat = None;
        tactics.boss = None;
        tactics.ai_goals.clear();
        tactics.hazards.clear();
    }
    setup
}

fn count_magic(events: &[MagicEvent], run: &mut Run) {
    for event in events {
        match event {
            MagicEvent::SpellSlotSpent { .. } | MagicEvent::TemporarySpellSlotSpent { .. } => {
                run.slots_spent += 1;
            }
            MagicEvent::SpellCastResolved { resolution } => {
                run.sorcery_points_spent += u64::from(resolution.sorcery_points_spent);
            }
            _ => {}
        }
    }
}

fn record(events: &[GameEvent], run: &mut Run) -> Option<CombatOutcome> {
    for event in events {
        match event {
            GameEvent::Magic(events) => count_magic(events, run),
            GameEvent::TargetedSpellCast(cast) => count_magic(&cast.magic_events, run),
            GameEvent::CombatSpellSlotSpent { .. } => run.slots_spent += 1,
            GameEvent::CombatReactionChosen { .. } => run.reactions += 1,
            GameEvent::Companion(event) => {
                if let CompanionEvent::TurnResolved(turn) = event.as_ref() {
                    run.companion_actions += 1;
                    if turn.action == CompanionAction::Aid {
                        run.companion_aids += 1;
                        run.companion_slots_spent += u64::from(turn.spent_slot.is_some());
                    }
                }
            }
            GameEvent::CombatObjectiveCompleted { objective } => {
                run.objectives.push(objective.to_string());
            }
            GameEvent::CombatEnded { outcome, .. } => return Some(*outcome),
            _ => {}
        }
    }
    None
}

fn finish_outcome(setup: &DuelSetup, events: &[GameEvent], outcome: CombatOutcome, run: &mut Run) {
    let threat_completed = events.iter().any(|event| match event {
        GameEvent::CombatThreatAdvanced { threat, step } => setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
            .and_then(|tactics| tactics.threat.as_ref())
            .is_some_and(|definition| definition.id == *threat && definition.rounds == *step),
        _ => false,
    });
    (run.outcome, run.reason) = match outcome {
        CombatOutcome::Victory => (
            Outcome::Victory,
            if run.objectives.is_empty() {
                "opponent-defeated"
            } else {
                "objectives-complete"
            }
            .into(),
        ),
        CombatOutcome::Defeat => (
            Outcome::Defeat,
            if threat_completed {
                "ritual-completed"
            } else {
                "player-defeated"
            }
            .into(),
        ),
        CombatOutcome::Escaped => (Outcome::Other, "escaped".into()),
        CombatOutcome::OpponentEscaped => (Outcome::Other, "opponent escaped".into()),
    };
}

pub(super) fn run_encounter(
    mut engine: GameEngine,
    setup: &DuelSetup,
    max_rounds: u32,
    support_companion: Option<&ContentId>,
    limited_resources: bool,
) -> Result<Run, io::Error> {
    let mut run = Run {
        outcome: Outcome::Stalled,
        rounds: 0,
        player_hp: 0,
        slots_spent: 0,
        sorcery_points_spent: 0,
        companion_actions: 0,
        companion_aids: 0,
        companion_slots_spent: 0,
        reactions: 0,
        objectives: Vec::new(),
        reason: "round-limit".into(),
    };
    engine.dispatch(GameCommand::InstallCharacter {
        character: Box::new(headless_character(24)),
    });
    if let Some(actor) = support_companion {
        configure_support_companion(&mut engine, actor)?;
    }
    let start = engine.dispatch(GameCommand::StartDuel {
        setup: Box::new(setup.clone()),
    });
    if let Some(reason) = start.iter().find_map(|event| match event {
        GameEvent::CommandRejected { reason } => Some(reason),
        _ => None,
    }) {
        return Err(io::Error::other(format!(
            "the encounter could not start: {reason}"
        )));
    }
    for _ in 0..u64::from(max_rounds).saturating_mul(6).saturating_add(6) {
        let Some(combat) = engine.state().combat.as_ref() else {
            break;
        };
        run.rounds = combat.round.min(max_rounds);
        if combat.round > max_rounds {
            break;
        }
        let Some(mut events) = next_events(&mut engine, limited_resources) else {
            run.reason = "no-legal-action".into();
            break;
        };
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatEnded { .. }))
            && let Some(actor) = support_companion
            && let Some(companion_events) = support_aid_events(&mut engine, actor)
        {
            events.extend(companion_events);
        }
        if let Some(outcome) = record(&events, &mut run) {
            finish_outcome(setup, &events, outcome, &mut run);
            break;
        }
    }
    run.player_hp = engine
        .state()
        .player_character
        .as_ref()
        .map_or(0, |player| player.hp);
    Ok(run)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use storyforge_content::load_campaign;

    use crate::app;

    use super::*;

    fn observatory_pack() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/shattered-observatory")
    }

    fn support_fixture_engine(seed: u64) -> (GameEngine, DuelSetup, ContentId) {
        let campaign = load_campaign(&observatory_pack()).expect("Observatory should load");
        let setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .filter_map(|choice| choice.combat.as_ref())
            .find(|setup| {
                setup.encounter_id.as_str() == "observatory.encounter.shattered-observatory"
            })
            .cloned()
            .expect("the authored Observatory duel should exist");
        let inventory = campaign
            .ruleset
            .inventory_rules()
            .expect("campaign inventory rules should load");
        let loot = campaign.loot_rules().expect("campaign loot should load");
        let engine = GameEngine::new_with_loot_rules(
            app::initial_game_state(&campaign).expect("campaign state should initialize"),
            seed,
            inventory,
            campaign.ruleset.catalog.clone(),
            loot,
        )
        .with_social_rules(
            campaign
                .social_rules()
                .expect("campaign companion rules should load"),
        );
        (
            engine,
            damage_race_setup(&setup),
            ContentId::new("observatory.actor.keeper").expect("static actor ID should be valid"),
        )
    }

    #[test]
    fn support_companion_and_one_slot_policy_are_deterministic() {
        let (first_engine, setup, actor) = support_fixture_engine(2);
        let (second_engine, _, _) = support_fixture_engine(2);
        let first = run_encounter(first_engine, &setup, 30, Some(&actor), true)
            .expect("first support run should complete");
        let second = run_encounter(second_engine, &setup, 30, Some(&actor), true)
            .expect("repeated support run should complete");

        assert_eq!(first, second);
        assert_eq!(first.outcome, Outcome::Victory);
        assert_eq!(first.slots_spent, 1);
        assert!(first.companion_aids > 0);
        assert_eq!(first.companion_slots_spent, 0);
    }
}
