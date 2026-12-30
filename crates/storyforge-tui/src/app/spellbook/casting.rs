//! Spell targeting, slot selection, and cast confirmation.

use super::super::{
    App, CombatTarget, ContentId, Focus, GameCommand, GameEvent, MagicEvent, Screen,
    SpellCastResolution, SpellEffect, SpellPreparation,
    spell_effect_allows_optional_held_object_target, spell_effect_contains_held_object_drop,
    spell_effect_requires_held_object_target,
};

impl App {
    pub(in crate::app) fn begin_spellbook_cast(&mut self) {
        if self.flexible_casting_draft.is_some() {
            self.creation_message =
                Some("Finish or cancel the Flexible Casting choice first.".to_owned());
            return;
        }
        if self.spellbook_cast_pending {
            self.creation_message =
                Some("Finish or cancel the staged spell cast first.".to_owned());
            return;
        }
        let Some((spell_id, spell_level, targets, requires_stabilization)) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .and_then(|spell| {
                Some((
                    spell.id.clone(),
                    spell.level,
                    self.engine.player_spell_targets(&spell.id)?,
                    spell
                        .effects
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::Stabilize)),
                ))
            })
        else {
            self.creation_message = Some("Select a known spell first.".to_owned());
            return;
        };
        let opponent_targets = match self.spellbook_initial_opponent_targets(
            &spell_id,
            spell_level,
            targets,
            requires_stabilization,
        ) {
            Ok(targets) => targets,
            Err(reason) => {
                self.creation_message = Some(reason);
                return;
            }
        };
        let Some((resource, slot_level)) = self.spellbook_cast_modes().first().cloned() else {
            self.creation_message =
                Some("No available spell slot or free cast can cast this spell.".to_owned());
            return;
        };
        self.spellbook_cast_free_resource = resource;
        self.spellbook_cast_slot = slot_level;
        if spell_level == 0 {
            self.spellbook_cast_slot = None;
        }
        self.spellbook_cast_target = if !targets.allows_player() {
            opponent_targets[0]
        } else if self.spellbook_can_target_opponent(&spell_id) {
            CombatTarget::Enemy
        } else {
            opponent_targets
                .first()
                .copied()
                .unwrap_or(CombatTarget::Player)
        };
        self.spellbook_multi_targets = vec![self.spellbook_cast_target];
        self.spellbook_cast_area_center_feet_from_player =
            self.initial_spellbook_area_center(targets);
        self.spellbook_cast_pending = true;
        self.spellbook_cast_ritual = false;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        self.spellbook_metamagic_selection_open = false;
        self.spellbook_metamagic_cursor = 0;
        self.creation_message = None;
        self.finish_spellbook_cast_setup();
    }

    fn spellbook_initial_opponent_targets(
        &self,
        spell_id: &ContentId,
        spell_level: u8,
        targets: storyforge_core::SpellTargets,
        requires_stabilization: bool,
    ) -> Result<Vec<CombatTarget>, String> {
        if requires_stabilization
            && self
                .spellbook_opponent_targets_at_level(spell_id, spell_level)
                .is_empty()
        {
            return Err("Anapneo requires a downed living opponent within range.".to_owned());
        }
        let opponents = self.spellbook_opponent_targets_at_level(spell_id, 9);
        if !targets.allows_player() && opponents.is_empty() {
            let range = match targets {
                storyforge_core::SpellTargets::VisibleLivingWithin { feet }
                | storyforge_core::SpellTargets::VisibleBeingWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureWithin { feet }
                | storyforge_core::SpellTargets::CreatureWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureKindWithin { feet, .. }
                | storyforge_core::SpellTargets::VisibleCreatureExceptUndeadWithin { feet }
                | storyforge_core::SpellTargets::VisibleHumanoidWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureWearingShoesWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureWithinSizeBySlot { feet, .. }
                | storyforge_core::SpellTargets::PointWithin { feet }
                | storyforge_core::SpellTargets::OpponentWithin { feet }
                | storyforge_core::SpellTargets::VisibleGroundedOpponentAtMostSizeWithin {
                    feet,
                    ..
                }
                | storyforge_core::SpellTargets::BeingOrBeastWithin { feet, .. } => feet,
                storyforge_core::SpellTargets::VisibleCreatureWithinRangeBySlot {
                    base_feet,
                    base_slot_level,
                    feet_per_slot_above_base,
                } => base_feet.saturating_add(
                    feet_per_slot_above_base
                        .saturating_mul(9_u16.saturating_sub(u16::from(base_slot_level))),
                ),
                storyforge_core::SpellTargets::AnyActor
                | storyforge_core::SpellTargets::SelfOnly => 0,
            };
            return Err(format!(
                "This spell requires a compatible duel opponent within {range} feet."
            ));
        }
        Ok(opponents)
    }

    pub(in crate::app) fn begin_spellbook_ritual_cast(&mut self) {
        if self.flexible_casting_draft.is_some() {
            self.creation_message =
                Some("Finish or cancel the Flexible Casting choice first.".to_owned());
            return;
        }
        if self.spellbook_cast_pending {
            self.creation_message =
                Some("Finish or cancel the staged spell cast first.".to_owned());
            return;
        }
        let Some(spell) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| spell.id.clone())
        else {
            self.creation_message = Some("Select a known spell first.".to_owned());
            return;
        };
        if !self.engine.can_cast_ritual_spell(&spell) {
            self.creation_message =
                Some("This character cannot cast the selected spell as a ritual here.".to_owned());
            return;
        }
        self.spellbook_cast_pending = true;
        self.spellbook_cast_ritual = true;
        self.spellbook_cast_target = CombatTarget::Player;
        self.spellbook_multi_targets.clear();
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_cast_free_resource = None;
        self.spellbook_cast_slot = None;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        self.spellbook_metamagic_selection_open = false;
        self.spellbook_metamagic_cursor = 0;
        self.creation_message = None;
        self.finish_spellbook_cast_setup();
    }

    pub(in crate::app) fn finish_spellbook_cast_setup(&mut self) {
        if self.spellbook_has_held_object_target() {
            let object_target_is_optional = self.spellbook_cast_preview().is_ok_and(|resolution| {
                resolution
                    .effects
                    .iter()
                    .any(spell_effect_allows_optional_held_object_target)
            });
            self.spellbook_cast_held_object = if object_target_is_optional {
                None
            } else {
                self.engine
                    .state()
                    .combat
                    .as_ref()
                    .filter(|combat| combat.enemy_held_objects.len() == 1)
                    .and_then(|combat| combat.enemy_held_objects.first())
                    .map(|object| object.id.clone())
            };
        }
        match self.spellbook_cast_preview() {
            Ok(resolution) if resolution.effects.is_empty() => {
                self.spellbook_cast_pending = false;
                self.spellbook_cast_ritual = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.creation_message =
                    Some("This spell has no implemented effect to resolve yet.".to_owned());
            }
            Ok(resolution)
                if !resolution.effects.iter().any(SpellEffect::requires_target)
                    && self.engine.state().combat.is_some() =>
            {
                self.spellbook_cast_pending = false;
                self.spellbook_cast_ritual = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.creation_message =
                    Some("Targetless exploration spells are unavailable during a duel.".to_owned());
            }
            Ok(_) => {}
            Err(reason) => {
                self.spellbook_cast_pending = false;
                self.spellbook_cast_ritual = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.creation_message = Some(reason);
            }
        }
    }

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

    pub(in crate::app) fn spellbook_has_held_object_target(&self) -> bool {
        self.spellbook_cast_pending
            && self.spellbook_cast_preview().is_ok_and(|resolution| {
                resolution
                    .effects
                    .iter()
                    .any(spell_effect_requires_held_object_target)
            })
    }

    pub(in crate::app) fn cycle_spellbook_drop_object(&mut self, direction: isize) {
        let objects = self
            .engine
            .state()
            .combat
            .as_ref()
            .map_or(&[][..], |combat| combat.enemy_held_objects.as_slice());
        if objects.is_empty() {
            self.creation_message = Some(
                if self.spellbook_cast_preview().is_ok_and(|resolution| {
                    resolution
                        .effects
                        .iter()
                        .any(spell_effect_allows_optional_held_object_target)
                }) {
                    "The opponent holds no object to target; Depulso can still target the creature."
                        .to_owned()
                } else {
                    "The opponent is not holding an object to drop.".to_owned()
                },
            );
            return;
        }
        let mut choices = vec![None];
        choices.extend(objects.iter().map(|object| Some(object.id.clone())));
        let current = self
            .spellbook_cast_held_object
            .as_ref()
            .and_then(|selected| {
                choices
                    .iter()
                    .position(|choice| choice.as_ref() == Some(selected))
            })
            .unwrap_or_default();
        let next = if direction < 0 {
            current.checked_sub(1).unwrap_or(choices.len() - 1)
        } else {
            (current + 1) % choices.len()
        };
        self.spellbook_cast_held_object = choices[next].clone();
        self.creation_message = None;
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
        if resolution
            .effects
            .iter()
            .any(spell_effect_requires_held_object_target)
        {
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

    pub(in crate::app) fn spellbook_held_object_target_summary(
        &self,
        resolution: &SpellCastResolution,
    ) -> String {
        let objects = self
            .engine
            .state()
            .combat
            .as_ref()
            .map_or(&[][..], |combat| combat.enemy_held_objects.as_slice());
        let is_drop = resolution
            .effects
            .iter()
            .any(spell_effect_contains_held_object_drop);
        let is_optional_knockback = resolution
            .effects
            .iter()
            .any(spell_effect_allows_optional_held_object_target);
        if objects.is_empty() {
            return if is_drop {
                "The opponent is not holding an object to drop.".to_owned()
            } else if is_optional_knockback {
                "Depulso target: creature (no held object is available).".to_owned()
            } else {
                "The opponent is not holding an object to protect.".to_owned()
            };
        }
        let selected = self
            .spellbook_cast_held_object
            .as_ref()
            .and_then(|id| objects.iter().find(|object| object.id == *id));
        let object_text = selected.map_or_else(
            || {
                if is_optional_knockback {
                    "creature (default); use [ / ] to choose an object".to_owned()
                } else if objects.len() == 1 {
                    objects[0].title.clone()
                } else {
                    "Choose a held object with [ or ]".to_owned()
                }
            },
            |object| object.title.clone(),
        );
        if !is_drop {
            if is_optional_knockback {
                return if selected.is_some() {
                    format!(
                        "Depulso target: {object_text}; Strength +8 vs. holder Strength (Athletics), with Advantage if Medium or smaller. Use [ / ] to choose creature or held object."
                    )
                } else {
                    format!("Depulso target: {object_text}.")
                };
            }
            return format!(
                "Protect: {object_text}; Advantage against nonmagical Disarm for 100 duel rounds. Use [ / ] to choose the object."
            );
        }
        let direction_text = self.spellbook_cast_drop_direction.map_or_else(
            || "random direction (d8)".to_owned(),
            |direction| format!("{direction:?}"),
        );
        if self.spellbook_cast_slot.is_some_and(|level| level >= 3) {
            format!(
                "Drop: {object_text}; {direction_text}. Use [ / ] to choose the object and Tab to change direction."
            )
        } else {
            format!("Drop: {object_text}; {direction_text}.")
        }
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
        let Some((spell_id, spell_level, player_is_valid, stabilize)) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| {
                (
                    spell.id.clone(),
                    spell.level,
                    spell.casting.targets.allows_player(),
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

    pub(in crate::app) fn confirm_spellbook_cast(&mut self) {
        self.confirm_spellbook_cast_with_foresight(None);
    }

    pub(in crate::app) fn spellbook_foresight_available(
        &self,
        target: CombatTarget,
        resolution: &SpellCastResolution,
    ) -> bool {
        self.engine.can_use_spell_foresight_for_target(target)
            && resolution.effects.iter().any(|effect| match effect {
                SpellEffect::DispelSpell { .. }
                | SpellEffect::DispelAllSpells
                | SpellEffect::InterruptHostileSpell { .. } => true,
                SpellEffect::RangedSpellAttack { .. } | SpellEffect::SavingThrow { .. } => {
                    target != CombatTarget::Player
                }
                _ => false,
            })
    }

    pub(in crate::app) fn spellbook_foresight_command(
        &self,
        command: GameCommand,
        resolution: &SpellCastResolution,
        roll_index: usize,
    ) -> Option<GameCommand> {
        let target = command.foresight_cast_target()?;
        if !self.spellbook_foresight_available(target, resolution) {
            return None;
        }
        Some(match command {
            GameCommand::CastSpellAtTarget {
                spell,
                slot_level,
                character_level,
                target,
            } => GameCommand::CastSpellAtTargetWithForesight {
                spell,
                slot_level,
                character_level,
                target,
                roll_index,
            },
            cast => GameCommand::CastAdjustedSpellWithForesight {
                cast: Box::new(cast),
                roll_index,
            },
        })
    }

    pub(in crate::app) fn confirm_spellbook_cast_with_foresight(
        &mut self,
        foresight: Option<usize>,
    ) {
        if !self.spellbook_cast_pending {
            return;
        }
        let resolving_reaction = self.engine.state().combat.as_ref().is_some_and(|combat| {
            combat.pending_enemy_attack.is_some() || combat.pending_enemy_spell.is_some()
        });
        let Some(spell) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| spell.id.clone())
        else {
            self.spellbook_cast_pending = false;
            self.spellbook_cast_ritual = false;
            self.spellbook_cast_area_center_feet_from_player = None;
            return;
        };
        let resolution = match self.spellbook_cast_preview() {
            Ok(resolution) if !resolution.effects.is_empty() => resolution,
            Ok(_) => {
                self.creation_message =
                    Some("This spell has no implemented effect to resolve yet.".to_owned());
                return;
            }
            Err(reason) => {
                self.creation_message = Some(reason);
                return;
            }
        };
        let command = self.spellbook_cast_command(spell, &resolution);
        let command = if let Some(roll_index) = foresight {
            let Some(command) = self.spellbook_foresight_command(command, &resolution, roll_index)
            else {
                return;
            };
            command
        } else {
            command
        };
        let events = self.dispatch_spellbook_command(command);
        let rejection = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            GameEvent::Magic(magic_events) => magic_events.iter().find_map(|magic_event| {
                if let MagicEvent::MagicCommandRejected { reason } = magic_event {
                    Some(reason.clone())
                } else {
                    None
                }
            }),
            _ => None,
        });
        if let Some(reason) = rejection {
            self.creation_message = Some(reason);
            return;
        }
        let cast_resolved = events.iter().any(|event| match event {
            GameEvent::TargetedSpellCast(_)
            | GameEvent::CombatSpellCastingChecked {
                delayed: Some(_), ..
            } => true,
            GameEvent::Magic(magic_events) => magic_events
                .iter()
                .any(|magic_event| matches!(magic_event, MagicEvent::SpellCastResolved { .. })),
            _ => false,
        });
        if !cast_resolved {
            self.creation_message = Some("The spell did not resolve.".to_owned());
            return;
        }
        self.spellbook_cast_pending = false;
        self.spellbook_cast_ritual = false;
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_metamagic_selection_open = false;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        self.spellbook_multi_targets.clear();
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if resolving_reaction
            && self
                .engine
                .state()
                .combat
                .as_ref()
                .is_none_or(|combat| combat.pending_enemy_attack.is_none())
        {
            self.screen = Screen::Story;
            self.select_focus(Focus::Actions);
        }
        self.creation_message = match self.persist_save() {
            Ok(()) => Some(self.spell_cast_success_message(&events, resolving_reaction)),
            Err(error) => Some(format!("Spell cast succeeded, but save failed: {error}")),
        };
    }
}

impl App {
    /// Moves the highlighted spell within the known-spell list.
    pub(in crate::app) fn move_spellbook_selection(&mut self, direction: isize) {
        self.flexible_casting_draft = None;
        self.spellbook_cast_pending = false;
        self.spellbook_cast_ritual = false;
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_cast_free_resource = None;
        self.spellbook_cast_slot = None;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        self.spellbook_multi_targets.clear();
        let count = self.spellbook_entries().len();
        if count == 0 {
            self.spellbook_selected = 0;
            return;
        }
        self.spellbook_selected = self
            .spellbook_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    pub(in crate::app) fn explain_spell_preparation(&mut self) {
        self.creation_message = match self.spellbook_preparation_policy() {
            Ok(Some(SpellPreparation::Prepared { .. })) => {
                Some("Press r to prepare spells during a long rest.".to_owned())
            }
            Ok(Some(SpellPreparation::KnownSpells)) => Some(
                "This profile uses spells known; it does not prepare spells at rest.".to_owned(),
            ),
            Ok(None) => None,
            Err(reason) => Some(format!("Spell preparation is unavailable: {reason}")),
        };
    }
}
