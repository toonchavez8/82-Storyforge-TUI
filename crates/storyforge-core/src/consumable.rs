use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::{
    CombatTarget, ContentId, DiceRoll, DiceRollRequest, GameState, InventoryRules, ItemInstance,
    ItemInstanceId, RollMode, RulesetCatalog, SceneStatus,
    engine::{set_target_hit_points, target_hit_points, validate_stabilize_target},
    roll_dice,
};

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

pub(crate) fn is_stabilizing_item(
    state: &GameState,
    catalog: &RulesetCatalog,
    instance: ItemInstanceId,
) -> bool {
    state
        .inventory
        .unique_items()
        .get(&instance)
        .is_some_and(|item| {
            catalog
                .items
                .iter()
                .find(|definition| definition.id == item.definition_id)
                .and_then(|definition| definition.use_effects.get(&item.quality))
                .is_some_and(|effect| effect.stabilizes_downed_creature)
        })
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
