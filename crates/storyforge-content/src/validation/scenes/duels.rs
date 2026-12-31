//! Checks encounter setup and destinations referenced by scene choices.

use super::super::scene_rules::{HostileSpellActionValidation, validate_hostile_spell_action};
use super::super::tactics::validate_tactical_retrievals;
use super::opponents::validate_additional_opponents;
use crate::{ChoiceDefinition, Diagnostic, LoadedCampaign, SceneDefinition, Severity};
use std::collections::BTreeSet;

pub(super) fn validate_setup(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    choice: &ChoiceDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_duel_relationship_actor(campaign, scene, choice, diagnostics);
    if let Some(duel) = &choice.combat
        && !duel.has_valid_movement()
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.invalid-duel-movement",
            message: format!(
                "choice `{}` in scene `{}` defines invalid duel movement or separation",
                choice.id, scene.id
            ),
            path: None,
        });
    }
    validate_additional_opponents(campaign, scene, choice, diagnostics);
    if let Some(rest) = choice
        .combat
        .as_ref()
        .and_then(|duel| duel.rest_interruption)
        && (!rest.is_valid()
            || choice.check.is_some()
            || !choice.effects.is_empty()
            || choice.target.is_some())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.invalid-rest-interruption",
            message: format!("choice `{}` in scene `{}` must contain only an interrupted rest with 1 to 479 minutes", choice.id, scene.id),
            path: None,
        });
    }
    if let Some(duel) = &choice.combat {
        validate_tactical_retrievals(campaign, duel, diagnostics);
    }
    if let Some(duel) = &choice.combat
        && !duel.has_valid_battlefield(&campaign.ruleset.catalog)
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.invalid-battlefield",
            message: format!("choice `{}` in scene `{}` has invalid battlefield areas, tactics, or ruleset references", choice.id, scene.id),
            path: None,
        });
    }
    if let Some(duel) = &choice.combat
        && !duel.has_unique_enemy_damage_resistances()
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.duplicate-duel-damage-resistance",
            message: format!(
                "choice `{}` in scene `{}` repeats an enemy damage resistance",
                choice.id, scene.id
            ),
            path: None,
        });
    }
    if let Some(duel) = &choice.combat
        && !duel.has_unique_enemy_damage_immunities()
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.duplicate-duel-damage-immunity",
            message: format!(
                "choice `{}` in scene `{}` repeats an enemy damage immunity",
                choice.id, scene.id
            ),
            path: None,
        });
    }
    if let Some(duel) = &choice.combat
        && !duel.has_unique_enemy_damage_vulnerabilities()
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.duplicate-duel-damage-vulnerability",
            message: format!(
                "choice `{}` in scene `{}` repeats an enemy damage vulnerability",
                choice.id, scene.id
            ),
            path: None,
        });
    }
    if let Some(duel) = &choice.combat
        && let Some(action) = &duel.enemy_spell_action
    {
        validate_hostile_spell_action(
            action,
            HostileSpellActionValidation {
                enemy_saving_throw_modifiers: &duel.enemy_saving_throw_modifiers,
                opponent_distance_feet: duel.opponent.map(|opponent| opponent.distance_feet),
                features: &campaign.ruleset.catalog.features,
                spells: &campaign.ruleset.catalog.spells,
                scene_id: &scene.id,
                choice_id: &choice.id,
            },
            diagnostics,
        );
    }
}

fn validate_duel_relationship_actor(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    choice: &ChoiceDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(actor) = choice
        .combat
        .as_ref()
        .and_then(|duel| duel.enemy_relationship_actor.as_ref())
    else {
        return;
    };
    let is_authored_actor = campaign
        .relationships
        .actors
        .iter()
        .any(|definition| &definition.id == actor);
    let is_veela_charm_target = campaign
        .relationships
        .veela_charm_targets
        .iter()
        .any(|target| &target.actor == actor);
    if is_authored_actor && is_veela_charm_target {
        return;
    }
    diagnostics.push(Diagnostic {
        severity: Severity::Error,
        code: "scene.invalid-duel-relationship-actor",
        message: format!(
            "choice `{}` in scene `{}` links its primary opponent to `{actor}`, which is not an authored Veela Charm actor",
            choice.id, scene.id
        ),
        path: Some(campaign.root.join("relationships.ron")),
    });
}

pub(super) fn validate_routes(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    choice: &ChoiceDefinition,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Duel routes must point at real scenes so an encounter can never
    // resolve into an unplayable save state.
    if let Some(combat) = &choice.combat {
        let mut held_object_ids = BTreeSet::new();
        let invalid_held_object = combat
            .enemy_held_objects
            .iter()
            .any(|object| object.title.trim().is_empty() || !held_object_ids.insert(&object.id));
        for object in &combat.enemy_held_objects {
            if let Some(item) = &object.inventory_item
                && !campaign
                    .ruleset
                    .catalog
                    .items
                    .iter()
                    .any(|definition| definition.id == *item && definition.inventory.is_some())
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "combat.invalid-held-object-item",
                    message: format!(
                        "held object `{}` references item `{item}` without an inventory profile",
                        object.id
                    ),
                    path: None,
                });
            }
        }
        if combat.enemy_hp <= 0
            || combat.enemy_ac == 0
            || combat.item_heal <= 0
            || combat.item_name.trim().is_empty()
            || !combat.enemy_damage.is_valid()
            || !combat.has_valid_additional_opponents()
            || !combat.has_valid_initial_dropped_objects()
            || invalid_held_object
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "combat.invalid-setup",
                message: format!(
                    "choice `{}` in scene `{}` has an invalid duel setup",
                    choice.id, scene.id
                ),
                path: None,
            });
        }
        for (outcome, target) in [
            ("victory", combat.victory_target.as_ref()),
            ("escape", combat.escape_target.as_ref()),
            ("defeat", combat.defeat_target.as_ref()),
            (
                "opponent escape",
                combat
                    .battlefield
                    .as_ref()
                    .and_then(|field| field.tactics.as_ref())
                    .and_then(|tactics| tactics.opponent_escape_target.as_ref()),
            ),
        ] {
            if let Some(target) = target
                && !scene_ids.contains(target.as_str())
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "combat.missing-route",
                    message: format!(
                        "choice `{}` in scene `{}` has missing {outcome} route `{target}`",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
        }
    }
}
