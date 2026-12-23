//! Compose the combat board.

use super::super::layout::derived_player;
use super::super::{App, derived_value, foresight_story_hint};
use super::{
    apply_boss_art, combat_player_role_label_for_app, hp_bar, opponent_hp_bar, opposing_line,
    recent_combat_updates,
};
use std::fmt::Write as _;

/// Builds the static ASCII battle board used while combat is active.
pub(in crate::ui) fn render_combat_with_foresight(
    app: &App,
    combat: &storyforge_core::CombatState,
    width: u16,
) -> String {
    let mut text = render_combat_battle(app, combat, width);
    if combat.foresight_used_round != Some(combat.round) {
        let actions = app.combat_actions();
        let action = actions.get(app.engine.state().selected_choice);
        if action.is_some_and(|action| {
            action.supports_foresight_attack() || action.supports_foresight_check()
        }) && let Some(hint) = foresight_story_hint(app.engine.state(), "this action")
        {
            text.push_str(&hint);
        }
        if app.engine.can_use_spell_foresight()
            && action.is_some_and(|action| action.supports_opponent_foresight())
        {
            let rolls = app
                .engine
                .state()
                .foresight_rolls
                .iter()
                .enumerate()
                .map(|(index, value)| format!("{}={value}", index + 4))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = write!(
                text,
                "\nForesight {rolls}. Press a number for the opponent's check or save."
            );
        }
    }
    text
}

pub(in crate::ui) fn render_combat_battle(
    app: &App,
    combat: &storyforge_core::CombatState,
    width: u16,
) -> String {
    let state = app.engine.state();
    let derived_maximum = derived_player(app)
        .map(|derived| derived_value(&derived, "core.derived.max_hit_points"))
        .filter(|maximum| *maximum > 0);
    let (player_name, player_hp, player_max_hp) =
        state
            .player_character
            .as_ref()
            .map_or(("You".to_owned(), 0, 1), |character| {
                let max_hp = derived_maximum.unwrap_or_else(|| {
                    i32::from(
                        8 + storyforge_core::ability_modifier(character.abilities.constitution),
                    )
                    .max(1)
                });
                (character.name.clone(), character.hp, max_hp)
            });
    let player_life_label =
        match combat.life_state(storyforge_core::CombatTarget::Player, player_hp) {
            storyforge_core::CombatLifeState::Conscious => String::new(),
            storyforge_core::CombatLifeState::Downed => "DOWNED".to_owned(),
            storyforge_core::CombatLifeState::Stable => "STABLE".to_owned(),
        };
    let enemy_life_label = match combat.life_state(storyforge_core::CombatTarget::Enemy, player_hp)
    {
        storyforge_core::CombatLifeState::Conscious => String::new(),
        storyforge_core::CombatLifeState::Downed => "DOWNED".to_owned(),
        storyforge_core::CombatLifeState::Stable => "STABLE".to_owned(),
    };
    let player = [
        combat_player_role_label_for_app(app, state.character.as_ref()),
        player_name,
        hp_bar(player_hp, player_max_hp),
        player_life_label,
        "          /\\".to_owned(),
        "         /  \\".to_owned(),
        "        /_/\\_\\".to_owned(),
        "          ||".to_owned(),
        "      .---||---.".to_owned(),
        "     /    ||    \\".to_owned(),
        "          /\\".to_owned(),
        "         /__\\".to_owned(),
    ];
    let mut enemy = [
        "ENEMY 01 / 01 // WRAITH".to_owned(),
        combat.setup.enemy_name.clone(),
        opponent_hp_bar(combat.enemy_hp, combat.setup.enemy_hp),
        enemy_life_label,
        "       .-~~~~-.".to_owned(),
        "     .'  .--.  '.".to_owned(),
        "    /   (o  o)   \\".to_owned(),
        "   |      /\\      |".to_owned(),
        "   |   .-____-.   |".to_owned(),
        "    \\  \\_||||_/  /".to_owned(),
        "     '._/||||\\_.'".to_owned(),
        "        /_||_\\".to_owned(),
    ];
    apply_boss_art(combat, &mut enemy[4..]);
    let inner_width = usize::from(width);
    let gap = 4;
    let column_width = inner_width.saturating_sub(gap) / 2;
    let mut lines = vec![
        opposing_line(
            "COMBAT / PRACTICE RING",
            &format!("ROUND {:02}", combat.round),
            inner_width,
        ),
        "=".repeat(inner_width),
        String::new(),
    ];
    lines.extend(
        player
            .iter()
            .zip(enemy.iter())
            .map(|(left, right)| format!("{left:<column_width$}    {right:>column_width$}")),
    );
    if let Some(aura) = app.engine.visible_duel_aura() {
        lines.push(format!("Aura · {} · {aura:?}", combat.setup.enemy_name));
    }
    if let Some((elapsed, required)) = app.engine.duel_observation_progress() {
        lines.push(format!("Observation · {elapsed}/{required}s"));
    }
    lines.extend([
        String::new(),
        "-".repeat(inner_width),
        "LAST EXCHANGE".to_owned(),
    ]);
    let updates = recent_combat_updates(state, &combat.setup.enemy_name);
    if updates.is_empty() {
        lines.push("> The rain stills. Choose your opening move.".to_owned());
    } else {
        lines.extend(updates.into_iter().map(|update| format!("> {update}")));
    }
    lines.join("\n")
}
