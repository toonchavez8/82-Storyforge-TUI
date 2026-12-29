//! Transient target selection for spells that grant extra targets when upcast.

use super::super::{App, CombatTarget, SpellEffect};

impl App {
    pub(crate) fn spellbook_cast_target_limit(&self) -> usize {
        let spells = self.spellbook_entries();
        let Some(spell) = spells.get(self.spellbook_selected) else {
            return 1;
        };
        let slot_level = self.spellbook_cast_slot.unwrap_or(spell.level);
        usize::from(
            spell
                .casting
                .maximum_targets_at_slot_level(spell.level, slot_level),
        )
    }

    pub(crate) fn spellbook_can_select_multiple_targets(&self) -> bool {
        self.spellbook_cast_pending
            && !self.spellbook_cast_ritual
            && self.spellbook_cast_target_limit() > 1
            && self.spellbook_cast_metamagic_options.is_empty()
            && self.spellbook_cast_fierce_spell_level_increase == 0
            && self.spellbook_cast_resistant_spell_level_increase == 0
            && self
                .spellbook_entries()
                .get(self.spellbook_selected)
                .is_some_and(|spell| {
                    !spell.effects.is_empty()
                        && spell
                            .effects
                            .iter()
                            .all(|effect| matches!(effect, SpellEffect::ApplyCondition { .. }))
                })
    }

    pub(crate) fn spellbook_selected_cast_targets(&self) -> Vec<CombatTarget> {
        if self.spellbook_can_select_multiple_targets() {
            self.spellbook_multi_targets.clone()
        } else {
            vec![self.spellbook_cast_target]
        }
    }

    pub(in crate::app) fn toggle_spellbook_cast_target(&mut self) {
        if !self.spellbook_can_select_multiple_targets() {
            return;
        }
        let target = self.spellbook_cast_target;
        if let Some(index) = self
            .spellbook_multi_targets
            .iter()
            .position(|selected| *selected == target)
        {
            if self.spellbook_multi_targets.len() == 1 {
                self.creation_message = Some("Select at least one creature for this spell.".into());
                return;
            }
            self.spellbook_multi_targets.remove(index);
        } else if self.spellbook_multi_targets.len() >= self.spellbook_cast_target_limit() {
            self.creation_message = Some(format!(
                "This slot can target at most {} creatures.",
                self.spellbook_cast_target_limit()
            ));
            return;
        } else {
            self.spellbook_multi_targets.push(target);
        }
        self.creation_message = None;
    }

    pub(in crate::app) fn normalize_spellbook_multi_targets(&mut self) {
        let limit = self.spellbook_cast_target_limit();
        self.spellbook_multi_targets.truncate(limit);
        if self.spellbook_multi_targets.is_empty() {
            self.spellbook_multi_targets
                .push(self.spellbook_cast_target);
        }
    }
}
