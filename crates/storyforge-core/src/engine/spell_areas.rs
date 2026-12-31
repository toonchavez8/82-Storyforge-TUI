//! Coordinates focused modules for area spell resolution and targeting.

mod area_effects;
mod conditions;
mod push;
mod targeting;

pub(super) use area_effects::{
    resolve_area_spell_effect, resolve_combat_area_creation,
    resolve_hit_point_budget_area_condition,
};
pub(super) use conditions::{
    condition_is_inside_dousing_area, conditions_removed_by_area,
    exposed_flame_conditions_in_dousing_areas,
};
pub(super) use push::apply_area_push;
#[cfg(test)]
pub(super) use push::area_push_application;
#[cfg(test)]
pub(super) use targeting::spell_area_radius_for_cast;
pub(super) use targeting::{
    area_affected_targets, area_affected_targets_for_spell, area_target_damage_rolls,
    spell_area_radius_for_cast_with_features,
};
