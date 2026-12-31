//! Manage the target and effect choices shown while a spell cast is staged.
//!
//! These controls update transient TUI selections; command validation and final
//! effect resolution remain in `storyforge-core`.

use super::super::super::{
    App, CombatTarget, ContentId, SpellEffect, spell_effect_allows_optional_held_object_target,
    spell_effect_contains_held_object_drop, spell_effect_requires_held_object_target,
};

impl App {
    pub(in crate::app) fn cycle_spellbook_cast_target(&mut self) {
        if self.spellbook_cast_ritual {
            return;
        }
        if self.spellbook_has_held_object_drop() {
            self.cycle_spellbook_drop_direction();
            return;
        }
        if !self.spellbook_can_cycle_cast_target() {
            return;
        }
        let targets = self.spellbook_cast_target_options();
        let current = targets
            .iter()
            .position(|target| *target == self.spellbook_cast_target)
            .unwrap_or_default();
        self.spellbook_cast_target = targets[(current + 1) % targets.len()];
        self.spellbook_cast_condition = None;
    }

    pub(in crate::app) fn initial_spellbook_area_center(
        &self,
        targets: storyforge_core::SpellTargets,
    ) -> Option<u16> {
        match targets {
            storyforge_core::SpellTargets::PointWithin { feet } => Some(
                self.engine
                    .state()
                    .combat
                    .as_ref()
                    .and_then(|combat| combat.setup.opponent)
                    .map_or(0, |opponent| opponent.distance_feet.min(feet) / 5 * 5),
            ),
            _ => None,
        }
    }
    pub(in crate::app) fn spellbook_point_range(&self) -> Option<u16> {
        self.spellbook_entries()
            .get(self.spellbook_selected)
            .and_then(|spell| match self.engine.player_spell_targets(&spell.id)? {
                storyforge_core::SpellTargets::PointWithin { feet } => Some(feet),
                _ => None,
            })
    }

    pub(in crate::app) fn cycle_spellbook_area_center(&mut self) {
        if self.spellbook_cast_ritual || !self.spellbook_can_cycle_area_center() {
            return;
        }
        let Ok(resolution) = self.spellbook_cast_preview() else {
            return;
        };
        let point_targeted = resolution
            .effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::CreateCombatArea { .. }));
        let options = if let Some(range) = self.spellbook_point_range() {
            (0..=range).step_by(5).collect::<Vec<_>>()
        } else if point_targeted {
            (0..=120).step_by(5).collect::<Vec<_>>()
        } else {
            let Some(distance_feet) = self
                .engine
                .state()
                .combat
                .as_ref()
                .and_then(|combat| combat.setup.opponent.as_ref())
                .map(|opponent| opponent.distance_feet)
            else {
                return;
            };
            (5..distance_feet).step_by(5).collect::<Vec<_>>()
        };
        if options.is_empty() {
            self.creation_message =
                Some("There is no empty 5-foot point between the combatants.".to_owned());
            return;
        }
        self.spellbook_cast_area_center_feet_from_player =
            match self.spellbook_cast_area_center_feet_from_player {
                None => Some(options[0]),
                Some(current) => options
                    .iter()
                    .position(|option| *option == current)
                    .and_then(|index| options.get(index + 1).copied()),
            };
        self.spellbook_cast_held_object = None;
        self.creation_message = None;
    }

    pub(in crate::app) fn cycle_spellbook_condition_cure(&mut self, direction: isize) {
        if !self.spellbook_cast_pending || self.spellbook_metamagic_selection_open {
            return;
        }
        if self.spellbook_has_held_object_target() {
            self.cycle_spellbook_drop_object(direction);
            return;
        }
        let choices = self.spellbook_curable_conditions();
        let choice_count = choices.len() + 1;
        if choice_count <= 1 {
            let is_spell_dispel = self
                .spellbook_cast_preview()
                .ok()
                .is_some_and(|resolution| {
                    resolution
                        .effects
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::DispelSpell { .. }))
                });
            self.creation_message = Some(if is_spell_dispel {
                "No eligible spell effect is active on this target.".to_owned()
            } else {
                "No condition can be cured at this spell level.".to_owned()
            });
            return;
        }
        let current = self
            .spellbook_cast_condition
            .as_ref()
            .and_then(|selected| choices.iter().position(|choice| choice == selected))
            .map_or(0, |index| index + 1);
        let next = if direction < 0 {
            current.checked_sub(1).unwrap_or(choice_count - 1)
        } else {
            (current + 1) % choice_count
        };
        self.spellbook_cast_condition = next
            .checked_sub(1)
            .and_then(|index| choices.get(index).cloned());
        self.creation_message = None;
    }

    pub(in crate::app) fn spellbook_has_held_object_drop(&self) -> bool {
        self.spellbook_cast_pending
            && self.spellbook_cast_preview().is_ok_and(|resolution| {
                resolution
                    .effects
                    .iter()
                    .any(spell_effect_contains_held_object_drop)
            })
    }

    pub(in crate::app) fn cycle_spellbook_drop_direction(&mut self) {
        use storyforge_core::DuelObjectDirection as Direction;
        const DIRECTIONS: [Option<Direction>; 9] = [
            None,
            Some(Direction::North),
            Some(Direction::NorthEast),
            Some(Direction::East),
            Some(Direction::SouthEast),
            Some(Direction::South),
            Some(Direction::SouthWest),
            Some(Direction::West),
            Some(Direction::NorthWest),
        ];

        if self.spellbook_cast_slot.is_none_or(|level| level <= 2) {
            self.creation_message = Some(
                "A chosen direction is available when casting Expelliarmus at 3rd level or higher."
                    .to_owned(),
            );
            return;
        }
        let current = DIRECTIONS
            .iter()
            .position(|direction| *direction == self.spellbook_cast_drop_direction)
            .unwrap_or_default();
        self.spellbook_cast_drop_direction = DIRECTIONS[(current + 1) % DIRECTIONS.len()];
        self.creation_message = None;
    }

    pub(in crate::app) fn spellbook_curable_conditions(&self) -> Vec<ContentId> {
        let Ok(resolution) = self.spellbook_cast_preview() else {
            return Vec::new();
        };
        let Some(combat) = self.engine.state().combat.as_ref() else {
            return Vec::new();
        };
        let excludes_transfiguration = resolution.effects.iter().find_map(|effect| match effect {
            SpellEffect::DispelSpell {
                excludes_transfiguration,
                ..
            } => Some(*excludes_transfiguration),
            _ => None,
        });
        let catalog = self
            .campaign
            .as_ref()
            .map(|campaign| &campaign.ruleset.catalog);
        let mut choices = Vec::new();
        for active in combat
            .conditions
            .iter()
            .filter(|active| active.target == self.spellbook_cast_target)
        {
            let condition_cure_available = resolution.can_cure_condition(
                self.spellbook_cast_target,
                &active.condition,
                &combat.conditions,
            );
            let dispel_available = excludes_transfiguration.is_some_and(|exclude| {
                active
                    .source_spell_level
                    .is_some_and(|level| (0..=9).contains(&level))
                    && active.source_spell.as_ref().is_some_and(|source_spell| {
                        catalog
                            .and_then(|catalog| {
                                catalog
                                    .spells
                                    .iter()
                                    .find(|spell| spell.id == *source_spell)
                            })
                            .is_some_and(|spell| {
                                !exclude || !spell.school.eq_ignore_ascii_case("transfiguration")
                            })
                    })
            });
            if (condition_cure_available || dispel_available)
                && !choices.contains(&active.condition)
            {
                choices.push(active.condition.clone());
            }
        }
        choices
    }

    pub(crate) fn spellbook_condition_cure_summary(&self) -> Option<String> {
        if !self.spellbook_cast_pending {
            return None;
        }
        let resolution = self.spellbook_cast_preview().ok()?;
        if resolution.effects.iter().any(|effect| {
            spell_effect_requires_held_object_target(effect)
                || spell_effect_allows_optional_held_object_target(effect)
        }) {
            return Some(self.spellbook_held_object_target_summary(&resolution));
        }
        let has_condition_cure = resolution
            .effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::RemoveOneCondition { .. }));
        let has_spell_dispel = resolution
            .effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::DispelSpell { .. }));
        if !has_condition_cure && !has_spell_dispel {
            return None;
        }
        if self.spellbook_curable_conditions().is_empty() {
            return Some(if has_spell_dispel {
                "No eligible spell effect is active on this target.".to_owned()
            } else {
                "No condition can be cured at this spell level.".to_owned()
            });
        }
        let Some(condition) = self.spellbook_cast_condition.as_ref() else {
            return Some(if has_spell_dispel {
                "No spell effect selected. Use [ or ] to choose one, or let Finite Incantatem choose randomly."
                    .to_owned()
            } else {
                "No condition selected to cure. Use [ or ] to choose one.".to_owned()
            });
        };
        let title = self
            .campaign
            .as_ref()?
            .ruleset
            .catalog
            .conditions
            .iter()
            .find(|definition| definition.id == *condition)
            .map_or_else(
                || condition.to_string(),
                |definition| definition.title.clone(),
            );
        Some(if has_spell_dispel {
            format!("End selected spell effect: {title}. Use [ or ] to change.")
        } else {
            format!("Cure selected: {title}. Use [ or ] to change.")
        })
    }

    pub(in crate::app) fn spellbook_can_target_opponent(&self, spell_id: &ContentId) -> bool {
        let level = self.spellbook_cast_preview().map_or_else(
            |_| self.spellbook_cast_slot.unwrap_or(0),
            |resolution| resolution.effective_spell_level(),
        );
        self.spellbook_can_target_opponent_at_level(spell_id, level)
    }

    pub(in crate::app) fn spellbook_can_target_opponent_at_level(
        &self,
        spell_id: &ContentId,
        effective_spell_level: u8,
    ) -> bool {
        self.engine
            .spell_target_allows_opponent_at_level(spell_id, effective_spell_level)
    }

    pub(in crate::app) fn spellbook_opponent_targets_at_level(
        &self,
        spell_id: &ContentId,
        effective_spell_level: u8,
    ) -> Vec<CombatTarget> {
        let Some(combat) = self.engine.state().combat.as_ref() else {
            return Vec::new();
        };
        std::iter::once(CombatTarget::Enemy)
            .chain(
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
            )
            .filter(|target| {
                self.engine.spell_target_allows_target_at_level(
                    spell_id,
                    *target,
                    effective_spell_level,
                )
            })
            .collect()
    }

    pub(in crate::app) fn spellbook_cast_target_options(&self) -> Vec<CombatTarget> {
        let Some((spell_id, spell_level, stabilize)) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| {
                (
                    spell.id.clone(),
                    spell.level,
                    spell
                        .effects
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::Stabilize)),
                )
            })
        else {
            return Vec::new();
        };
        let effective_spell_level = self.spellbook_cast_preview().map_or_else(
            |_| self.spellbook_cast_slot.unwrap_or(spell_level),
            |resolution| resolution.effective_spell_level(),
        );
        let mut targets = Vec::new();
        let player_is_valid = self.engine.spell_target_allows_target_at_level(
            &spell_id,
            CombatTarget::Player,
            effective_spell_level,
        );
        if player_is_valid && !stabilize {
            targets.push(CombatTarget::Player);
        }
        targets.extend(self.spellbook_opponent_targets_at_level(&spell_id, effective_spell_level));
        targets
    }

    pub(crate) fn spellbook_can_cycle_cast_target(&self) -> bool {
        !self.spellbook_cast_ritual
            && self.spellbook_cast_targets_actor()
            && self
                .spellbook_entries()
                .get(self.spellbook_selected)
                .is_some_and(|spell| {
                    !spell
                        .effects
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::Stabilize))
                        && self.spellbook_cast_target_options().len() > 1
                })
    }

    pub(crate) fn spellbook_can_cycle_area_center(&self) -> bool {
        self.spellbook_cast_pending
            && !self.spellbook_cast_ritual
            && self
                .spellbook_entries()
                .get(self.spellbook_selected)
                .is_some_and(|spell| {
                    spell.casting.targets != storyforge_core::SpellTargets::SelfOnly
                })
            && self.engine.state().combat.as_ref().is_some_and(|combat| {
                combat.setup.opponent.as_ref().is_some_and(|opponent| {
                    self.spellbook_cast_preview()
                        .ok()
                        .is_some_and(|resolution| {
                            resolution.effects.iter().any(|effect| match effect {
                                SpellEffect::CreateCombatArea { .. } => true,
                                SpellEffect::Area { .. } => {
                                    self.spellbook_point_range().is_some()
                                        || opponent.distance_feet > 5
                                }
                                _ => false,
                            })
                        })
                })
            })
    }

    pub(in crate::app) fn cycle_spellbook_cast_slot(&mut self, direction: isize) {
        if !self.spellbook_cast_pending || self.spellbook_cast_ritual {
            return;
        }
        let modes = self.spellbook_cast_modes();
        if modes.len() < 2 {
            return;
        }
        let current = modes
            .iter()
            .position(|(resource, slot)| {
                resource == &self.spellbook_cast_free_resource && slot == &self.spellbook_cast_slot
            })
            .unwrap_or_default();
        let next = current
            .saturating_add_signed(direction)
            .min(modes.len() - 1);
        if let Some((resource, slot)) = modes.get(next) {
            self.spellbook_cast_free_resource.clone_from(resource);
            self.spellbook_cast_slot = *slot;
            self.spellbook_cast_resistant_spell_level_increase = 0;
            if slot.is_none_or(|level| level <= 2) {
                self.spellbook_cast_drop_direction = None;
            }
            self.normalize_spellbook_multi_targets();
        }
    }
}
