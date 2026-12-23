//! Resolve flexible casting and resource conversions.

use super::{
    CharacterResource, GameEvent, GameState, RulesetCatalog, derive_current_character,
    rejected_command,
};

pub(super) fn handle_flexible_casting(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    action: crate::FlexibleCastingAction,
) -> Vec<GameEvent> {
    match resolve_flexible_casting(state, ruleset_catalog, action) {
        Ok(resolution) => vec![GameEvent::FlexibleCastingResolved {
            resolution: Box::new(resolution),
        }],
        Err(reason) => rejected_command(reason),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one replayable conversion validates and snapshots both spell-slot pools atomically"
)]
pub(super) fn resolve_flexible_casting(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    action: crate::FlexibleCastingAction,
) -> Result<crate::FlexibleCastingResolution, String> {
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "Flexible Casting requires an installed character".to_owned())?;
    let [class] = character.classes.as_slice() else {
        return Err("Flexible Casting requires exactly one casting class".to_owned());
    };
    let profile = ruleset_catalog
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id == class.class_id)
        .ok_or_else(|| "the active class has no spellcasting profile".to_owned())?;
    let flexible = profile
        .flexible_casting
        .as_ref()
        .ok_or_else(|| "Flexible Casting is not granted by the active class".to_owned())?;
    if class.level < flexible.minimum_class_level {
        return Err(format!(
            "Flexible Casting requires class level {}",
            flexible.minimum_class_level
        ));
    }
    if let Some(combat) = state.combat.as_ref() {
        if combat.outcome.is_some() {
            return Err("Flexible Casting is unavailable after a duel has ended".to_owned());
        }
        if combat.bonus_action_used {
            return Err("the bonus action has already been used this round".to_owned());
        }
    }

    let magic_rules = ruleset_catalog
        .magic_rules_for_character(character)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the active class has no spellcasting profile".to_owned())?;
    let resource_id = magic_rules
        .sorcery_point_resource()
        .cloned()
        .ok_or_else(|| "the active class has no Sorcery Point resource".to_owned())?;
    let resource = character
        .resources
        .get(&resource_id)
        .copied()
        .ok_or_else(|| "the character's Sorcery Point pool is unavailable".to_owned())?;
    let derived = derive_current_character(state, ruleset_catalog)?
        .ok_or_else(|| "the character's Sorcery Point maximum is unavailable".to_owned())?;
    let maximum = derived
        .resources
        .get(&resource_id)
        .map(|value| value.maximum)
        .ok_or_else(|| "the active class does not grant Sorcery Points".to_owned())?;
    if resource.current < 0 || resource.current > maximum {
        return Err("the Sorcery Point pool does not match the active class profile".to_owned());
    }

    let mut current_resource = CharacterResource {
        current: resource.current,
        maximum,
    };
    let previous_spell_slots = character.spellcasting.slots.clone();
    let mut current_spell_slots = previous_spell_slots.clone();
    let previous_temporary_slots = character.spellcasting.temporary_slots.clone();
    let mut current_temporary_slots = previous_temporary_slots.clone();
    let mut converted_slot_source = None;
    let maximum_spell_level = profile.maximum_spell_level;

    match action {
        crate::FlexibleCastingAction::CreateSlot { slot_level } => {
            let cost = flexible
                .create_slot_costs
                .get(&slot_level)
                .copied()
                .ok_or_else(|| {
                    format!("Flexible Casting cannot create a level {slot_level} slot")
                })?;
            if slot_level == 0 || slot_level > maximum_spell_level {
                return Err(format!(
                    "slot level {slot_level} is outside this class's magic profile"
                ));
            }
            if current_resource.current < i32::from(cost) {
                return Err(format!(
                    "creating a level {slot_level} slot requires {cost} Sorcery Points"
                ));
            }
            current_resource.current -= i32::from(cost);
            let count = current_temporary_slots.entry(slot_level).or_default();
            *count = count
                .checked_add(1)
                .ok_or_else(|| "temporary spell-slot count is full".to_owned())?;
        }
        crate::FlexibleCastingAction::ConvertSlot { slot_level } => {
            if slot_level == 0 || slot_level > maximum_spell_level {
                return Err(format!(
                    "slot level {slot_level} is outside this class's magic profile"
                ));
            }
            let next_points = current_resource
                .current
                .checked_add(i32::from(slot_level))
                .ok_or_else(|| "Sorcery Point total exceeds the supported range".to_owned())?;
            if next_points > current_resource.maximum {
                return Err(
                    "converting this slot would exceed the Sorcery Point maximum".to_owned(),
                );
            }
            if let Some(count) = current_temporary_slots.get_mut(&slot_level)
                && *count > 0
            {
                *count -= 1;
                if *count == 0 {
                    current_temporary_slots.remove(&slot_level);
                }
                converted_slot_source = Some(crate::FlexibleCastingSlotSource::Temporary);
            } else {
                let slot = current_spell_slots
                    .get_mut(&slot_level)
                    .ok_or_else(|| format!("no level {slot_level} spell slot is available"))?;
                if slot.current <= 0 || slot.current > slot.maximum || slot.maximum <= 0 {
                    return Err(format!("no level {slot_level} spell slot is available"));
                }
                slot.current -= 1;
                converted_slot_source = Some(crate::FlexibleCastingSlotSource::Permanent);
            }
            current_resource.current = next_points;
        }
    }

    Ok(crate::FlexibleCastingResolution {
        action,
        sorcery_point_resource: resource_id,
        previous_sorcery_points: resource,
        current_sorcery_points: current_resource,
        previous_spell_slots,
        current_spell_slots,
        previous_temporary_slots,
        current_temporary_slots,
        converted_slot_source,
    })
}
