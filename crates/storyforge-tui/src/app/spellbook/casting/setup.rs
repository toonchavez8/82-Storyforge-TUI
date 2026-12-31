//! Initialize ordinary and ritual casts as transient application workflows.
//!
//! The core engine remains authoritative for target legality and spell preview;
//! this module only stages the player's current choices.

use super::super::super::{
    App, CombatTarget, ContentId, SpellEffect, spell_effect_allows_optional_held_object_target,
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
        let player_is_valid = self.engine.spell_target_allows_target_at_level(
            &spell_id,
            CombatTarget::Player,
            spell_level,
        );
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
        self.spellbook_cast_target = if !player_is_valid {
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
        let player_is_valid = self.engine.spell_target_allows_target_at_level(
            spell_id,
            CombatTarget::Player,
            spell_level,
        );
        if !player_is_valid && opponents.is_empty() {
            if targets.allows_player() {
                return Err("No valid target is available for this spell right now.".to_owned());
            }
            let range = match targets {
                storyforge_core::SpellTargets::VisibleLivingWithin { feet }
                | storyforge_core::SpellTargets::VisibleBeingWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureWithin { feet }
                | storyforge_core::SpellTargets::VisibleOpponentWithin { feet }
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
}
