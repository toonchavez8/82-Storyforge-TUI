//! Stage and resolve player choices for low weapon damage dice.

use super::{App, CombatAction, DiceRoll, GameCommand, GameEvent, UiAction};

const MAX_SELECTABLE_DAMAGE_DICE: usize = 256;

/// A die the player may choose to reroll in a staged weapon strike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WeaponDamageDieChoice {
    /// Position among all weapon damage dice in the strike.
    pub(crate) global_index: usize,
    /// One-based successful attack number shown to the player.
    pub(crate) attack_number: usize,
    /// One-based die number within that attack's damage roll.
    pub(crate) die_number: usize,
    /// Initial die face shown before the player makes a choice.
    pub(crate) value: u8,
    /// Number of sides on this damage die.
    pub(crate) sides: u8,
}

/// UI-only staged damage rolls. The authoritative engine and RNG stay untouched
/// until the player confirms the selected rerolls.
#[derive(Debug, Clone)]
pub(crate) struct PendingWeaponDamageRerolls {
    /// Initial damage rolls, retained for the story panel preview.
    pub(crate) rolls: Vec<DiceRoll>,
    /// Player attack numbers associated with the initial damage rolls.
    pub(crate) roll_attack_numbers: Vec<usize>,
    /// Eligible dice listed in order across all successful attacks.
    pub(crate) eligible: Vec<WeaponDamageDieChoice>,
    /// Selected die bitset, aligned with the core combat action.
    pub(crate) selected: [u64; 4],
    /// Cursor over eligible dice, followed by the resolve row.
    pub(crate) cursor: usize,
    /// Stored Foresight die selected before damage became known.
    pub(crate) foresight_roll_index: Option<usize>,
}

impl PendingWeaponDamageRerolls {
    fn toggle_selected(&mut self, index: usize) {
        let Some(choice) = self.eligible.get(index) else {
            return;
        };
        if choice.global_index >= MAX_SELECTABLE_DAMAGE_DICE {
            return;
        }
        let word = choice.global_index / 64;
        let bit = 1_u64 << (choice.global_index % 64);
        self.selected[word] ^= bit;
    }

    pub(crate) fn text(&self) -> String {
        let mut lines = vec!["Choose which low damage dice to reroll.".to_owned()];
        for (attack_number, roll) in self.roll_attack_numbers.iter().zip(&self.rolls) {
            let faces = roll
                .dice
                .iter()
                .map(|die| format!("{}", die.value))
                .collect::<Vec<_>>()
                .join(", ");
            let modifier = match roll.request.modifier.cmp(&0) {
                std::cmp::Ordering::Greater => format!(" +{}", roll.request.modifier),
                std::cmp::Ordering::Less => format!(" {}", roll.request.modifier),
                std::cmp::Ordering::Equal => String::new(),
            };
            lines.push(format!(
                "Attack {attack_number} initial damage: [{faces}]{modifier} = {}",
                roll.total
            ));
        }
        lines.push("Enter toggles a die; choose Resolve to use the selected rerolls.".into());
        lines.join("\n")
    }

    pub(crate) fn actions(&self) -> Vec<String> {
        let mut actions = self
            .eligible
            .iter()
            .map(|choice| {
                let selected = self.selected[choice.global_index / 64]
                    & (1_u64 << (choice.global_index % 64))
                    != 0;
                let marker = if selected { "[x]" } else { "[ ]" };
                format!(
                    "{marker} Attack {} damage die {} · {} on d{}",
                    choice.attack_number, choice.die_number, choice.value, choice.sides
                )
            })
            .collect::<Vec<_>>();
        actions.push("Resolve selected rerolls".into());
        actions
    }
}

impl App {
    /// Previews the normal strike and opens a chooser for eligible low dice.
    pub(crate) fn begin_weapon_damage_reroll_choice(
        &mut self,
        foresight_roll_index: Option<usize>,
    ) {
        let events = self.engine.preview_weapon_strike(foresight_roll_index);
        let mut rolls = Vec::new();
        let mut roll_attack_numbers = Vec::new();
        let mut eligible = Vec::new();
        let mut global_index = 0_usize;
        let mut attack_number = 0_usize;
        for event in events {
            if matches!(
                event,
                GameEvent::CombatAttackResolved {
                    attacker: storyforge_core::CombatActor::Player,
                    ..
                }
            ) {
                attack_number = attack_number.saturating_add(1);
                continue;
            }
            let GameEvent::DiceRolled { roll } = event else {
                continue;
            };
            if roll.request.label != "Weapon strike damage" {
                continue;
            }
            for (die_index, die) in roll.dice.iter().enumerate() {
                if die.kept && die.value <= 2 && global_index < MAX_SELECTABLE_DAMAGE_DICE {
                    eligible.push(WeaponDamageDieChoice {
                        global_index,
                        attack_number,
                        die_number: die_index + 1,
                        value: die.value,
                        sides: die.sides,
                    });
                }
                global_index = global_index.saturating_add(1);
            }
            roll_attack_numbers.push(attack_number);
            rolls.push(*roll);
        }
        if eligible.is_empty() {
            self.finish_weapon_damage_rerolls([0; 4], foresight_roll_index);
            return;
        }
        self.pending_weapon_damage_rerolls = Some(PendingWeaponDamageRerolls {
            rolls,
            roll_attack_numbers,
            eligible,
            selected: [0; 4],
            cursor: 0,
            foresight_roll_index,
        });
        self.creation_message = None;
    }

    /// Handles the staged chooser without changing gameplay state.
    pub(crate) fn resolve_weapon_damage_reroll_action(&mut self, action: UiAction) {
        let Some(pending) = self.pending_weapon_damage_rerolls.as_mut() else {
            return;
        };
        match action {
            UiAction::Back => {
                self.pending_weapon_damage_rerolls = None;
                self.creation_message = None;
            }
            UiAction::MoveUp | UiAction::MoveLeft => {
                pending.cursor = pending.cursor.saturating_sub(1);
            }
            UiAction::MoveDown | UiAction::MoveRight => {
                pending.cursor = pending.cursor.saturating_add(1).min(pending.eligible.len());
            }
            UiAction::Confirm if pending.cursor < pending.eligible.len() => {
                pending.toggle_selected(pending.cursor);
            }
            UiAction::Confirm => {
                let pending = self.pending_weapon_damage_rerolls.take().unwrap();
                self.finish_weapon_damage_rerolls(pending.selected, pending.foresight_roll_index);
            }
            _ => {}
        }
    }

    /// Submits one recorded action containing the complete die selection.
    fn finish_weapon_damage_rerolls(
        &mut self,
        die_mask: [u64; 4],
        foresight_roll_index: Option<usize>,
    ) {
        self.pending_weapon_damage_rerolls = None;
        self.creation_message = None;
        let action = CombatAction::WeaponStrikeRerollSelectedLowDamage { die_mask };
        let command = foresight_roll_index
            .map_or(GameCommand::CombatAction { action }, |roll_index| {
                GameCommand::CombatActionWithForesight { action, roll_index }
            });
        let events = self.engine.dispatch_interactive(command);
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            let _ = self.persist_save();
        }
    }

    /// Applies a numbered transcript selection to the pending chooser.
    pub(crate) fn transcript_select_weapon_damage_reroll(&mut self, index: usize) -> bool {
        let Some(pending) = self.pending_weapon_damage_rerolls.as_mut() else {
            return false;
        };
        if index > pending.eligible.len() {
            return false;
        }
        pending.cursor = index;
        self.resolve_weapon_damage_reroll_action(UiAction::Confirm);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{App, PendingWeaponDamageRerolls, WeaponDamageDieChoice};
    use crate::action::UiAction;

    #[test]
    fn chooser_toggles_one_die_and_cancel_leaves_gameplay_untouched() {
        let mut app = App::default();
        let before = app.engine.state().clone();
        app.pending_weapon_damage_rerolls = Some(PendingWeaponDamageRerolls {
            rolls: Vec::new(),
            roll_attack_numbers: Vec::new(),
            eligible: vec![WeaponDamageDieChoice {
                global_index: 65,
                attack_number: 2,
                die_number: 2,
                value: 1,
                sides: 6,
            }],
            selected: [0; 4],
            cursor: 0,
            foresight_roll_index: None,
        });

        app.resolve_weapon_damage_reroll_action(UiAction::Confirm);

        assert_eq!(
            app.pending_weapon_damage_rerolls.as_ref().unwrap().selected[1],
            2
        );
        assert!(
            app.pending_weapon_damage_rerolls
                .as_ref()
                .unwrap()
                .actions()[0]
                .starts_with("[x]")
        );

        app.resolve_weapon_damage_reroll_action(UiAction::Back);

        assert!(app.pending_weapon_damage_rerolls.is_none());
        assert_eq!(app.engine.state(), &before);
    }
}
