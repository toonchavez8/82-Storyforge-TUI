use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::{
    CombatCondition, CombatTarget, ConditionSuppression, ContentId, DiceRoll, DiceRollRequest,
    GameState, InventoryRules, ItemInstance, ItemInstanceId, ItemUseEffect, RollMode,
    RulesetCatalog, SceneStatus,
    engine::{set_target_hit_points, target_hit_points, validate_stabilize_target},
    roll_dice,
};

mod antidotes;

/// A single consumed dose and its deterministic effect on the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemUseResolution {
    /// The scene in which the dose was used.
    pub scene: ContentId,
    /// Exact owned item instance that was consumed.
    pub item: ItemInstance,
    /// Display name of the item that was consumed.
    pub title: String,
    /// The seeded dice result before capping healing to maximum HP.
    pub healing: DiceRoll,
    /// Player HP before the use.
    pub previous_hp: i32,
    /// Player HP after healing and before any enemy response.
    pub current_hp: i32,
    /// Status added or refreshed until the next scene entry.
    pub scene_status: Option<SceneStatus>,
}

/// One dose spent to stabilize a downed creature in a duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStabilizationResolution {
    /// The item before the dose was spent.
    pub item: ItemInstance,
    /// Display name of the item.
    pub title: String,
    /// The creature stabilized by the dose.
    pub target: CombatTarget,
    /// Doses left in the bottle, or zero when it was removed.
    pub remaining_charges: u16,
}

/// One dose removed a condition caused by a spell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemConditionRemovalResolution {
    /// The dose consumed by the action.
    pub item: ItemInstance,
    /// Display name of the item.
    pub title: String,
    /// The exact condition removed from the target.
    pub removed: CombatCondition,
}

/// A finite condition applied to the user by a dose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemTimedConditionResolution {
    /// The dose consumed by the action.
    pub item: ItemInstance,
    /// Display name of the item.
    pub title: String,
    /// Display name of the condition.
    pub condition_title: String,
    /// Previous duration of this item condition, when already active.
    pub previous_rounds: Option<u16>,
    /// The dose was consumed without applying its condition because an active
    /// antidote blocked it or its configured ability minimums were already met.
    /// The snapshot below describes the proposed condition in that case.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_effect: bool,
    /// Conditions removed from the user by the dose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<CombatCondition>,
    /// The condition after application.
    pub applied: CombatCondition,
    /// Additional timed conditions that represent secondary dose effects.
    ///
    /// Draught of Peace uses this to keep its breakable indifference separate
    /// from the one-hour saving-throw ward and condition restoration.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_applied: Vec<CombatCondition>,
}

fn item_use_effect<'a>(
    state: &GameState,
    catalog: &'a RulesetCatalog,
    instance: ItemInstanceId,
) -> Option<&'a ItemUseEffect> {
    let item = state.inventory.unique_items().get(&instance)?;
    catalog
        .items
        .iter()
        .find(|definition| definition.id == item.definition_id)?
        .use_effects
        .get(&item.quality)
}

pub(crate) fn is_stabilizing_item(
    state: &GameState,
    catalog: &RulesetCatalog,
    instance: ItemInstanceId,
) -> bool {
    item_use_effect(state, catalog, instance)
        .is_some_and(|effect| effect.stabilizes_downed_creature)
}

pub(crate) fn is_magical_remedy(
    state: &GameState,
    catalog: &RulesetCatalog,
    instance: ItemInstanceId,
) -> bool {
    item_use_effect(state, catalog, instance)
        .is_some_and(|effect| effect.removes_magical_condition.is_some())
}

pub(crate) fn is_timed_condition_item(
    state: &GameState,
    catalog: &RulesetCatalog,
    instance: ItemInstanceId,
) -> bool {
    item_use_effect(state, catalog, instance).is_some_and(|effect| effect.timed_condition.is_some())
}

fn validate_use_context(state: &GameState) -> Result<(), String> {
    if state
        .world
        .as_ref()
        .is_some_and(|world| world.journey.is_some())
    {
        return Err("Finish traveling before using this item.".to_owned());
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.outcome.is_some())
    {
        return Err("Leave the finished duel before using this item.".to_owned());
    }
    Ok(())
}

pub(crate) fn consume_stabilizing(
    state: &mut GameState,
    catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    instance: ItemInstanceId,
) -> Result<ItemStabilizationResolution, String> {
    validate_use_context(state)?;
    let item = state
        .inventory
        .unique_items()
        .get(&instance)
        .ok_or_else(|| "This item is no longer in your inventory.".to_owned())?;
    if state.equipment.contains_instance(instance)
        || state.equipment.attuned_items().contains(&instance)
    {
        return Err("Select an unequipped potion bottle.".to_owned());
    }
    let definition = catalog
        .items
        .iter()
        .find(|definition| definition.id == item.definition_id)
        .filter(|definition| definition.is_single_dose())
        .ok_or_else(|| "This item has no configured use.".to_owned())?;
    if !definition
        .use_effects
        .get(&item.quality)
        .is_some_and(|effect| effect.stabilizes_downed_creature && effect.is_valid())
    {
        return Err("This dose has no valid stabilization effect.".to_owned());
    }
    let target = CombatTarget::Enemy;
    validate_stabilize_target(state, catalog, target)?;
    if state
        .combat
        .as_ref()
        .and_then(|combat| combat.setup.opponent.as_ref())
        .is_none_or(|opponent| opponent.distance_feet > 5)
    {
        return Err("The downed creature must be within 5 feet.".to_owned());
    }
    let (item, remaining_charges) = state
        .inventory
        .spend_unique_charge(instance, inventory_rules)
        .map_err(|error| error.to_string())?;
    state
        .combat
        .as_mut()
        .ok_or_else(|| "Stabilization requires an active duel.".to_owned())?
        .set_life_state(target, crate::CombatLifeState::Stable);
    Ok(ItemStabilizationResolution {
        item,
        title: definition.title.clone(),
        target,
        remaining_charges,
    })
}

pub(crate) fn consume_magical_remedy(
    state: &mut GameState,
    catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    instance: ItemInstanceId,
) -> Result<ItemConditionRemovalResolution, String> {
    validate_use_context(state)?;
    let item = state
        .inventory
        .unique_items()
        .get(&instance)
        .ok_or_else(|| "This item is no longer in your inventory.".to_owned())?;
    if item.charges.is_some()
        || state.equipment.contains_instance(instance)
        || state.equipment.attuned_items().contains(&instance)
    {
        return Err("Select an unequipped, single-use dose.".to_owned());
    }
    let definition = catalog
        .items
        .iter()
        .find(|definition| definition.id == item.definition_id)
        .filter(|definition| definition.is_single_dose())
        .ok_or_else(|| "This item has no configured use.".to_owned())?;
    let effect = definition
        .use_effects
        .get(&item.quality)
        .filter(|effect| effect.is_valid())
        .ok_or_else(|| "This dose has no valid use effect.".to_owned())?;
    let condition = effect
        .removes_magical_condition
        .as_ref()
        .ok_or_else(|| "This dose cannot remove a magical condition.".to_owned())?;
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "Select a creature in an active duel.".to_owned())?;
    if crate::engine::condition_prevents_actions(combat, CombatTarget::Player, catalog) {
        return Err("You cannot use an item while incapacitated.".to_owned());
    }
    if combat
        .setup
        .opponent
        .as_ref()
        .is_none_or(|opponent| !opponent.visible || opponent.distance_feet > 5)
    {
        return Err("The creature must be visible and within 5 feet.".to_owned());
    }
    let index = combat
        .conditions
        .iter()
        .position(|active| {
            active.target == CombatTarget::Enemy
                && active.condition == *condition
                && active.rounds_remaining > 0
                && active.source_spell.is_some()
        })
        .ok_or_else(|| "The nearby creature has no matching spell condition.".to_owned())?;
    let removed = combat.conditions[index].clone();
    let item = state
        .inventory
        .remove_unique_item(instance, inventory_rules)
        .map_err(|error| error.to_string())?;
    state
        .combat
        .as_mut()
        .ok_or_else(|| "Select a creature in an active duel.".to_owned())?
        .conditions
        .remove(index);
    Ok(ItemConditionRemovalResolution {
        item,
        title: definition.title.clone(),
        removed,
    })
}

fn remove_matching_player_conditions(
    conditions: &mut Vec<CombatCondition>,
    catalog: &RulesetCatalog,
    tags: &[crate::ConditionTag],
    antidote: &ContentId,
) -> Vec<CombatCondition> {
    let mut removed = Vec::new();
    conditions.retain(|active| {
        // Named antidotes remove the active condition even when a spell
        // applied it. The original spell event remains in the history.
        let matches = active.target == CombatTarget::Player
            && (antidotes::counters(catalog, antidote, &active.condition)
                || catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == active.condition)
                    .is_some_and(|definition| {
                        tags.iter().any(|tag| definition.tags.contains(tag))
                    }));
        if matches {
            removed.push(active.clone());
        }
        !matches
    });
    removed
}

fn apply_timed_item_condition(
    conditions: &mut Vec<CombatCondition>,
    catalog: &RulesetCatalog,
    effect: &crate::TimedItemCondition,
    no_effect: bool,
) -> (
    Option<u16>,
    Vec<CombatCondition>,
    CombatCondition,
    Vec<CombatCondition>,
) {
    let removed = if no_effect {
        Vec::new()
    } else {
        remove_matching_player_conditions(
            conditions,
            catalog,
            &effect.removes_condition_tags,
            &effect.condition,
        )
    };
    let existing = conditions.iter_mut().find(|active| {
        !no_effect
            && active.target == CombatTarget::Player
            && active.condition == effect.condition
            && active.source_spell.is_none()
    });
    let (previous_rounds, applied) = if let Some(active) = existing {
        let previous = active.rounds_remaining;
        active.rounds_remaining = previous.max(effect.rounds);
        (Some(previous), active.clone())
    } else {
        let active = CombatCondition {
            appearance_description: None,
            target: CombatTarget::Player,
            condition: effect.condition.clone(),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: effect.rounds,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        };
        if !no_effect {
            conditions.push(active.clone());
        }
        (None, active)
    };
    let additional_applied = if no_effect {
        Vec::new()
    } else {
        effect
            .temporary_indifference_condition
            .iter()
            .map(|condition| {
                let existing = conditions.iter_mut().find(|active| {
                    active.target == CombatTarget::Player
                        && active.condition == *condition
                        && active.source_spell.is_none()
                });
                if let Some(active) = existing {
                    active.rounds_remaining = active.rounds_remaining.max(effect.rounds);
                    active.clone()
                } else {
                    let active = CombatCondition {
                        appearance_description: None,
                        target: CombatTarget::Player,
                        condition: condition.clone(),
                        source_spell: None,
                        source_spell_level: None,
                        concentration_slot_level: None,
                        rounds_remaining: effect.rounds,
                        ends_on_save: None,
                        save_timing: crate::ConditionSaveTiming::EndOfTurn,
                        save_dc: None,
                        pending_damage: None,
                        sustained_cast: None,
                    };
                    conditions.push(active.clone());
                    active
                }
            })
            .collect()
    };
    (previous_rounds, removed, applied, additional_applied)
}

fn timed_condition_has_no_effect(
    state: &GameState,
    catalog: &RulesetCatalog,
    condition: &ContentId,
) -> Result<bool, String> {
    let conditions = state.combat.as_ref().map_or_else(
        || {
            state
                .world
                .as_ref()
                .map_or(&[][..], |world| world.timed_conditions.as_slice())
        },
        |combat| combat.conditions.as_slice(),
    );
    let protected = antidotes::blocks(conditions, catalog, condition);
    let floors = catalog
        .condition_ability_score_floors
        .iter()
        .filter(|floor| floor.condition == *condition)
        .collect::<Vec<_>>();
    if protected || floors.is_empty() {
        return Ok(protected);
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "This dose requires a ruleset character with ability scores.".to_owned())?;
    let derived = crate::derive_character_in_state(character, catalog, state)
        .map_err(|error| error.to_string())?;
    let mut already_met = true;
    for floor in floors {
        let score = derived
            .ability_scores
            .get(&floor.ability)
            .ok_or_else(|| format!("The ability `{}` is unavailable.", floor.ability))?;
        already_met &= *score >= i16::from(floor.minimum);
    }
    // An antidote still removes its matching effect when the ability floors
    // are already met. The dose then protects against that effect.
    let has_countered_condition = conditions.iter().any(|active| {
        active.target == CombatTarget::Player
            && active.rounds_remaining > 0
            && antidotes::counters(catalog, condition, &active.condition)
    });
    Ok(already_met && !has_countered_condition)
}

pub(crate) fn consume_timed_condition(
    state: &mut GameState,
    catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    instance: ItemInstanceId,
) -> Result<ItemTimedConditionResolution, String> {
    validate_use_context(state)?;
    let item = state
        .inventory
        .unique_items()
        .get(&instance)
        .ok_or_else(|| "This item is no longer in your inventory.".to_owned())?;
    if item.charges.is_some()
        || state.equipment.contains_instance(instance)
        || state.equipment.attuned_items().contains(&instance)
    {
        return Err("Select an unequipped, single-use dose.".to_owned());
    }
    let definition = catalog
        .items
        .iter()
        .find(|definition| definition.id == item.definition_id)
        .filter(|definition| definition.is_single_dose())
        .ok_or_else(|| "This item has no configured use.".to_owned())?;
    let effect = definition
        .use_effects
        .get(&item.quality)
        .filter(|effect| effect.is_valid())
        .and_then(|effect| effect.timed_condition.as_ref())
        .ok_or_else(|| "This dose has no valid timed effect.".to_owned())?;
    if !crate::engine::condition_can_live_in_world(catalog, &effect.condition) {
        return Err("This condition cannot be tracked on the world clock.".to_owned());
    }
    if state.player_character.is_none() || (state.combat.is_none() && state.world.is_none()) {
        return Err("This dose requires a character and a tracked timeline.".to_owned());
    }
    if state.combat.as_ref().is_some_and(|combat| {
        crate::engine::condition_prevents_actions(combat, CombatTarget::Player, catalog)
    }) {
        return Err("You cannot use an item while incapacitated.".to_owned());
    }
    let condition_definition = catalog
        .conditions
        .iter()
        .find(|condition| condition.id == effect.condition)
        .ok_or_else(|| "This dose has an unknown condition.".to_owned())?;
    if condition_definition
        .tags
        .contains(&crate::ConditionTag::UntilDispelled)
    {
        return Err("This dose requires a condition with a finite duration.".to_owned());
    }
    let condition_title = condition_definition.title.clone();
    let no_effect = timed_condition_has_no_effect(state, catalog, &effect.condition)?;
    let item = state
        .inventory
        .remove_unique_item(instance, inventory_rules)
        .map_err(|error| error.to_string())?;
    let (previous_rounds, removed, applied, additional_applied) = {
        let conditions = if let Some(combat) = state.combat.as_mut() {
            &mut combat.conditions
        } else {
            &mut state
                .world
                .as_mut()
                .ok_or_else(|| "This dose requires a tracked timeline.".to_owned())?
                .timed_conditions
        };
        apply_timed_item_condition(conditions, catalog, effect, no_effect)
    };
    if effect.restore_removed_conditions_on_expiry {
        state
            .condition_suppressions
            .extend(
                removed
                    .iter()
                    .cloned()
                    .map(|condition| ConditionSuppression {
                        suppressor: effect.condition.clone(),
                        condition,
                    }),
            );
    }
    Ok(ItemTimedConditionResolution {
        item,
        title: definition.title.clone(),
        condition_title,
        previous_rounds,
        no_effect,
        removed,
        applied,
        additional_applied,
    })
}

/// Applies a dose to a candidate state using a candidate RNG.
pub(crate) fn consume(
    state: &mut GameState,
    catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    instance: ItemInstanceId,
    rng: &mut ChaCha8Rng,
) -> Result<ItemUseResolution, String> {
    validate_use_context(state)?;
    let item = state
        .inventory
        .unique_items()
        .get(&instance)
        .ok_or_else(|| "This item is no longer in your inventory.".to_owned())?;
    if item.charges.is_some()
        || state.equipment.contains_instance(instance)
        || state.equipment.attuned_items().contains(&instance)
    {
        return Err("Select an unequipped, single-use dose.".to_owned());
    }
    let definition = catalog
        .items
        .iter()
        .find(|definition| definition.id == item.definition_id)
        .filter(|definition| definition.is_single_dose())
        .ok_or_else(|| "This item has no configured use.".to_owned())?;
    let effect = definition
        .use_effects
        .get(&item.quality)
        .filter(|effect| effect.is_valid() && !effect.stabilizes_downed_creature)
        .ok_or_else(|| "This dose has no valid use effect for its quality.".to_owned())?;
    let (previous_hp, maximum_hp) = target_hit_points(state, catalog, CombatTarget::Player)?;
    if previous_hp >= maximum_hp {
        return Err("Your hit points are already full.".to_owned());
    }
    let request = DiceRollRequest {
        label: format!("{} healing", definition.title),
        dice: effect.healing.clone(),
        modifier: effect.modifier,
        mode: RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let item = state
        .inventory
        .remove_unique_item(instance, inventory_rules)
        .map_err(|error| error.to_string())?;
    let healing = roll_dice(rng, &request)
        .ok_or_else(|| "The healing roll could not be resolved.".to_owned())?;
    let current_hp = previous_hp
        .max(0)
        .saturating_add(i32::from(healing.total))
        .min(maximum_hp);
    set_target_hit_points(state, CombatTarget::Player, current_hp)?;
    if let Some(status) = &effect.scene_status {
        state
            .scene_conditions
            .insert(status.id.clone(), status.title.clone());
    }
    state.rng_counter = state
        .rng_counter
        .saturating_add(u64::try_from(healing.dice.len()).unwrap_or(u64::MAX));
    Ok(ItemUseResolution {
        scene: state.active_scene.clone(),
        item,
        title: definition.title.clone(),
        healing,
        previous_hp,
        current_hp,
        scene_status: effect.scene_status.clone(),
    })
}
