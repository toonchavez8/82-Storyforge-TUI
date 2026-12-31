//! Combat rendering and presentation.

mod battle;
pub(super) use battle::{render_combat_battle, render_combat_with_foresight};
mod updates;
#[cfg(test)]
pub(super) use updates::combat_player_role_label;
pub(super) use updates::{
    apply_boss_art, combat_player_role_label_for_app, hp_bar, opponent_hp_bar, opposing_line,
    recent_combat_updates,
};
mod actions;
pub(super) use actions::{render_combat_action_label, render_combat_actions, selected_action_line};
mod status;
pub(super) use status::{
    append_combat_condition_status, append_combat_exhaustion_status,
    append_combat_separation_status, effective_player_exhaustion, is_persistent_form,
};
mod reactions;
pub(super) use reactions::{
    hostile_spell_reaction_choices, hostile_spell_reaction_title, protection_reaction_choices,
    render_pending_additional_opponent_condition_foresight,
    render_pending_additional_opponent_foresight, render_pending_combat_reaction,
    render_pending_condition_resistance, render_pending_hazard_resistance,
    render_pending_hostile_spell_reaction, render_pending_protection_reaction,
};
