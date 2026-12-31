//! Facade for authored check modifiers, exam actions, and check resolution.

#[path = "scene_checks/exams.rs"]
mod exams;
#[path = "scene_checks/modifiers.rs"]
mod modifiers;
#[path = "scene_checks/resolution.rs"]
mod resolution;

pub(super) use exams::handle_exam_command;
pub(super) use modifiers::{
    configured_ability_modifier, configured_derived_value, intimidation_check_request,
    proficient_ability_check_d20_floor, scene_check_advantage, scene_check_feature_modifier,
    scene_check_skill_modifier,
};
#[cfg(test)]
pub(super) use resolution::travel_passive_modifier;
pub(super) use resolution::{
    investigate_secret, resolve_scene_ability_check, resolve_scene_choice_check,
};
