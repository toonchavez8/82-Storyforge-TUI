//! Player-facing cast results and spellbook summaries.

use super::super::{
    App, CombatTarget, ContentId, GameCommand, GameEvent, MagicCommand, MagicEvent,
    SpellCastResolution, SpellEffect, SpellEffectApplication, spell_effect_drop_distance,
    spell_effect_preview, spell_effect_preview_with_catalog,
    spell_effect_requires_held_object_target,
};

impl App {
    pub(in crate::app) fn spell_cast_success_message(
        &self,
        events: &[GameEvent],
        resolving_reaction: bool,
    ) -> String {
        if events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CombatSpellCastingChecked {
                    delayed: Some(_),
                    ..
                }
            )
        }) {
            "Spell delayed. Complete it with your next action.".to_owned()
        } else if let Some(message) = self.spell_cast_prior_incantato_message(events) {
            message
        } else if Self::spell_cast_points_north(events) {
            "Your wand points north.".to_owned()
        } else if Self::spell_cast_has_immune_damage(events) {
            "Spell cast resolved; the target's immunity prevented damage.".to_owned()
        } else if Self::spell_cast_has_resisted_damage(events) {
            "Spell cast resolved; the target's resistance halved damage.".to_owned()
        } else if resolving_reaction {
            "Reaction spell resolved.".to_owned()
        } else {
            "Spell cast resolved.".to_owned()
        }
    }

    pub(in crate::app) fn spell_cast_points_north(events: &[GameEvent]) -> bool {
        events.iter().any(|event| match event {
            GameEvent::Magic(magic_events) => magic_events.iter().any(|event| {
                matches!(
                    event,
                    MagicEvent::SpellCastResolved { resolution }
                        if resolution.effects.contains(&SpellEffect::PointWandNorth)
                )
            }),
            _ => false,
        })
    }

    pub(in crate::app) fn spell_cast_prior_incantato_message(
        &self,
        events: &[GameEvent],
    ) -> Option<String> {
        let reveal = events.iter().find_map(|event| match event {
            GameEvent::Magic(magic_events) => magic_events.iter().find_map(|event| match event {
                MagicEvent::SpellCastResolved { resolution }
                    if resolution.effects.contains(&SpellEffect::PriorIncantato) =>
                {
                    Some(resolution.prior_incantato_reveal.clone())
                }
                _ => None,
            }),
            GameEvent::TargetedSpellCast(cast) => {
                cast.magic_events.iter().find_map(|event| match event {
                    MagicEvent::SpellCastResolved { resolution }
                        if resolution.effects.contains(&SpellEffect::PriorIncantato) =>
                    {
                        Some(resolution.prior_incantato_reveal.clone())
                    }
                    _ => None,
                })
            }
            _ => None,
        })?;

        Some(match reveal {
            Some(spell_id) => {
                let title = self
                    .campaign
                    .as_ref()
                    .and_then(|campaign| {
                        campaign
                            .ruleset
                            .catalog
                            .spells
                            .iter()
                            .find(|spell| spell.id == spell_id)
                    })
                    .map_or_else(|| spell_id.to_string(), |spell| spell.title.clone());
                format!("A ghostly echo reveals {title}.")
            }
            None => "The wand has no prior spell to reveal.".to_owned(),
        })
    }

    pub(in crate::app) fn spell_cast_has_resisted_damage(events: &[GameEvent]) -> bool {
        fn applications_have_resisted_damage(applications: &[SpellEffectApplication]) -> bool {
            applications.iter().any(|application| match application {
                SpellEffectApplication::Damage {
                    damage_resisted, ..
                } => *damage_resisted,
                SpellEffectApplication::RangedSpellAttack { on_hit, .. }
                | SpellEffectApplication::SavingThrow {
                    effects: on_hit, ..
                }
                | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                    effects: on_hit,
                    ..
                } => applications_have_resisted_damage(on_hit),
                SpellEffectApplication::Area { targets, .. } => targets
                    .iter()
                    .any(|target| applications_have_resisted_damage(&target.effects)),
                _ => false,
            })
        }

        events.iter().any(|event| match event {
            GameEvent::TargetedSpellCast(cast) => {
                applications_have_resisted_damage(&cast.applications)
            }
            GameEvent::CombatHostileSpellCast(cast) => {
                applications_have_resisted_damage(&cast.applications)
            }
            GameEvent::CombatHostileSpellDeflected(deflection) => {
                applications_have_resisted_damage(&deflection.applications)
            }
            _ => false,
        })
    }

    pub(in crate::app) fn spell_cast_has_immune_damage(events: &[GameEvent]) -> bool {
        fn applications_have_immune_damage(applications: &[SpellEffectApplication]) -> bool {
            applications.iter().any(|application| match application {
                SpellEffectApplication::Damage { damage_immune, .. } => *damage_immune,
                SpellEffectApplication::RangedSpellAttack { on_hit, .. }
                | SpellEffectApplication::SavingThrow {
                    effects: on_hit, ..
                }
                | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                    effects: on_hit,
                    ..
                } => applications_have_immune_damage(on_hit),
                SpellEffectApplication::Area { targets, .. } => targets
                    .iter()
                    .any(|target| applications_have_immune_damage(&target.effects)),
                _ => false,
            })
        }

        events.iter().any(|event| match event {
            GameEvent::TargetedSpellCast(cast) => {
                applications_have_immune_damage(&cast.applications)
            }
            GameEvent::CombatHostileSpellCast(cast) => {
                applications_have_immune_damage(&cast.applications)
            }
            _ => false,
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the command routes keep free casts, targets, Metamagic, and both level adjustments consistent"
    )]
    pub(in crate::app) fn spellbook_cast_command(
        &self,
        spell: ContentId,
        resolution: &SpellCastResolution,
    ) -> GameCommand {
        if self.spellbook_cast_ritual {
            return GameCommand::CastRitualSpellAtTarget {
                spell,
                character_level: self.spellbook_character_level(),
            };
        }
        let metamagic_options = self.spellbook_cast_metamagic_options.clone();
        let has_metamagic = !metamagic_options.is_empty();
        let fierce_spell_level_increase = resolution.fierce_spell_level_increase;
        let resistant_spell_level_increase = resolution.resistant_spell_level_increase;
        let has_condition_selection = resolution.effects.iter().any(|effect| {
            matches!(
                effect,
                SpellEffect::RemoveOneCondition { .. } | SpellEffect::DispelSpell { .. }
            )
        });
        let has_held_object_target = resolution
            .effects
            .iter()
            .any(spell_effect_requires_held_object_target);
        if self.spellbook_can_select_multiple_targets() {
            return GameCommand::CastSpellAtTargets {
                spell,
                slot_level: resolution.slot_level.unwrap_or_default(),
                character_level: self.spellbook_character_level(),
                targets: self.spellbook_selected_cast_targets(),
            };
        }
        if resolution.effects.iter().any(SpellEffect::requires_target) {
            if let Some(center_feet_from_player) = self.spellbook_cast_area_center_feet_from_player
            {
                return GameCommand::CastSpellAtAreaPoint {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    free_cast_resource: self.spellbook_cast_free_resource.clone(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    center_feet_from_player,
                    metamagic_options,
                    fierce_spell_level_increase,
                    resistant_spell_level_increase,
                    condition_to_remove: self.spellbook_cast_condition.clone(),
                    held_object_target: self.spellbook_cast_held_object.clone(),
                    object_drop_direction: self.spellbook_cast_drop_direction,
                };
            }
            if fierce_spell_level_increase > 0
                || resistant_spell_level_increase > 0
                || has_condition_selection
                || has_held_object_target
            {
                return GameCommand::CastSpellAtTargetWithAdjustments {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    free_cast_resource: self.spellbook_cast_free_resource.clone(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    metamagic_options,
                    fierce_spell_level_increase,
                    resistant_spell_level_increase,
                    condition_to_remove: self.spellbook_cast_condition.clone(),
                    held_object_target: self.spellbook_cast_held_object.clone(),
                    object_drop_direction: self.spellbook_cast_drop_direction,
                };
            }
            match (self.spellbook_cast_free_resource.as_ref(), has_metamagic) {
                (Some(resource), true) => GameCommand::CastFreeSpellAtTargetWithMetamagic {
                    spell,
                    resource: resource.clone(),
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    metamagic_options,
                },
                (Some(resource), false) => GameCommand::CastFreeSpellAtTarget {
                    spell,
                    resource: resource.clone(),
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                },
                (None, true) => GameCommand::CastSpellAtTargetWithMetamagic {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    metamagic_options,
                },
                (None, false) => GameCommand::CastSpellAtTarget {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                },
            }
        } else if fierce_spell_level_increase > 0 || resistant_spell_level_increase > 0 {
            GameCommand::Magic(Box::new(MagicCommand::CastSpellWithAdjustments {
                spell,
                slot_level: self.spellbook_cast_slot,
                free_cast_resource: self.spellbook_cast_free_resource.clone(),
                character_level: self.spellbook_character_level(),
                metamagic_options,
                fierce_spell_level_increase,
                resistant_spell_level_increase,
            }))
        } else if let Some(resource) = self.spellbook_cast_free_resource.clone() {
            let command = if has_metamagic {
                MagicCommand::CastFreeSpellWithMetamagic {
                    spell,
                    resource,
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                    metamagic_options,
                }
            } else {
                MagicCommand::CastFreeSpell {
                    spell,
                    resource,
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                }
            };
            GameCommand::Magic(Box::new(command))
        } else {
            let command = if has_metamagic {
                MagicCommand::CastSpellWithMetamagic {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                    metamagic_options,
                }
            } else {
                MagicCommand::CastSpell {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                }
            };
            GameCommand::Magic(Box::new(command))
        }
    }

    pub(crate) fn spellbook_casting(&self) -> bool {
        self.spellbook_cast_pending
    }

    pub(crate) fn spellbook_casting_ritual(&self) -> bool {
        self.spellbook_cast_pending && self.spellbook_cast_ritual
    }

    pub(crate) fn spellbook_cast_target_name(&self) -> String {
        self.spellbook_target_name(self.spellbook_cast_target)
    }

    pub(crate) fn spellbook_target_name(&self, target: CombatTarget) -> String {
        match target {
            CombatTarget::Player => self
                .engine
                .state()
                .player_character
                .as_ref()
                .map_or_else(|| "You".to_owned(), |character| character.name.clone()),
            CombatTarget::Enemy => self.engine.state().combat.as_ref().map_or_else(
                || "Opponent".to_owned(),
                |combat| combat.setup.enemy_name.clone(),
            ),
            CombatTarget::AdditionalOpponent(id) => self
                .engine
                .state()
                .combat
                .as_ref()
                .and_then(|combat| {
                    combat
                        .setup
                        .additional_opponents
                        .iter()
                        .find(|opponent| opponent.id == id)
                })
                .map_or_else(
                    || format!("Opponent {}", id.0),
                    |opponent| opponent.name.clone(),
                ),
            CombatTarget::Ally(id) => self
                .engine
                .state()
                .combat
                .as_ref()
                .and_then(|combat| {
                    combat
                        .setup
                        .battlefield
                        .as_ref()?
                        .allies
                        .iter()
                        .find(|ally| ally.id == id)
                })
                .map_or_else(|| format!("Ally {}", id.0), |ally| ally.name.clone()),
        }
    }

    pub(crate) fn spellbook_cast_targets_actor(&self) -> bool {
        self.spellbook_cast_pending
            && !self.spellbook_cast_ritual
            && self
                .spellbook_cast_preview()
                .is_ok_and(|resolution| resolution.effects.iter().any(SpellEffect::requires_target))
    }

    pub(crate) fn spellbook_cast_preview_text(&self) -> Option<String> {
        if !self.spellbook_cast_pending {
            return None;
        }
        let resolution = match self.spellbook_cast_preview() {
            Ok(resolution) => resolution,
            Err(reason) => return Some(reason),
        };
        let mut preview = Vec::new();
        if resolution.quickened_spell {
            if resolution.quickened_spell_action_cantrip_only {
                preview.push("Casting time: 1 Bonus Action (Quickened Spell).".to_owned());
            } else {
                preview.push(
                    "Casting time: 1 Bonus Action (Quickened Spell; any action spell may follow)."
                        .to_owned(),
                );
            }
        }
        if let Some(target_summary) = self.spellbook_target_size_preview() {
            preview.push(target_summary);
        }
        if self.spellbook_can_select_multiple_targets() {
            let selected = self
                .spellbook_selected_cast_targets()
                .iter()
                .map(|target| self.spellbook_target_name(*target))
                .collect::<Vec<_>>()
                .join(", ");
            preview.push(format!(
                "Targets {}/{}: {selected}. Tab changes target; Space adds or removes it.",
                self.spellbook_selected_cast_targets().len(),
                self.spellbook_cast_target_limit()
            ));
        }
        let ruleset_catalog = self
            .campaign
            .as_ref()
            .map(|campaign| &campaign.ruleset.catalog);
        preview.extend(resolution.effects.iter().map(|effect| {
            ruleset_catalog.map_or_else(
                || spell_effect_preview(effect),
                |catalog| spell_effect_preview_with_catalog(effect, catalog),
            )
        }));
        if let Some(distance_feet) = self.spellbook_drop_distance_preview(&resolution) {
            preview.push(format!("Drop distance at this slot: {distance_feet} feet."));
        }
        if self.spellbook_foresight_available(self.spellbook_cast_target, &resolution)
            && self
                .spellbook_cast_command(resolution.spell.clone(), &resolution)
                .foresight_cast_target()
                == Some(self.spellbook_cast_target)
        {
            let rolls = self
                .engine
                .state()
                .foresight_rolls
                .iter()
                .enumerate()
                .map(|(index, value)| format!("{}={value}", index + 1))
                .collect::<Vec<_>>()
                .join(", ");
            preview.push(format!(
                "Foresight {rolls}. Press a roll number for an eligible spell roll or casting check."
            ));
        }
        Some(preview.join("\n"))
    }

    pub(in crate::app) fn spellbook_drop_distance_preview(
        &self,
        resolution: &storyforge_core::SpellCastResolution,
    ) -> Option<u16> {
        let spell_level = self
            .spellbook_entries()
            .iter()
            .find(|spell| spell.id == resolution.spell)?
            .level;
        let slot_level = resolution.slot_level?;
        let (base_distance_feet, distance_feet_per_slot_above_base) = resolution
            .effects
            .iter()
            .find_map(spell_effect_drop_distance)?;
        let levels_above_base = slot_level.saturating_sub(spell_level);
        base_distance_feet.checked_add(
            distance_feet_per_slot_above_base.checked_mul(u16::from(levels_above_base))?,
        )
    }

    pub(in crate::app) fn spellbook_target_size_preview(&self) -> Option<String> {
        if self.spellbook_cast_target != CombatTarget::Enemy {
            return None;
        }
        let entries = self.spellbook_entries();
        let spell = entries.get(self.spellbook_selected)?;
        let targets = self.engine.player_spell_targets(&spell.id)?;
        let storyforge_core::SpellTargets::VisibleCreatureWithinSizeBySlot { feet, .. } = targets
        else {
            return None;
        };
        let maximum_size =
            targets.maximum_size_at_level(self.spellbook_cast_slot.unwrap_or_default())?;
        Some(format!(
            "Target: visible creature with known size up to {maximum_size:?} within {feet} feet."
        ))
    }
}
