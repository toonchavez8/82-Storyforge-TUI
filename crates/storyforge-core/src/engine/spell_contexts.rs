//! Borrowed context types shared by spell planning and effect resolution.
//!
//! Keeping these request and resolution facts together makes the spell pipeline
//! explicit: each context carries the catalog, cast, target, and optional
//! feature overrides needed by one deterministic resolution step.

use std::cell::Cell;

use super::{
    CombatCondition, CombatState, CombatTarget, DiceRoll, GameEvent, GameState, MagicRules,
    RulesetCatalog, SpellCastResolution, SpellEffect, SpellEffectApplication,
    condition_action_escape_ability, condition_concentration_slot_level, condition_has_tag,
    is_concentration_spell, saving_throw_halves_effect, spell_save_dc, sustained_action_rule,
};

pub(super) struct TargetedSpellCastRequest {
    pub(super) spell: crate::ContentId,
    pub(super) slot_level: Option<u8>,
    pub(super) ritual: bool,
    pub(super) free_cast_resource: Option<crate::ContentId>,
    pub(super) character_level: u8,
    pub(super) target: CombatTarget,
    pub(super) additional_targets: Vec<CombatTarget>,
    pub(super) area_center_feet_from_player: Option<u16>,
    pub(super) metamagic_options: Vec<crate::ContentId>,
    pub(super) fierce_spell_level_increase: u8,
    pub(super) resistant_spell_level_increase: u8,
    pub(super) condition_to_remove: Option<crate::ContentId>,
    pub(super) held_object_target: Option<crate::ContentId>,
    pub(super) object_drop_direction: Option<crate::DuelObjectDirection>,
}

pub(super) struct SpellEffectResolutionContext<'a> {
    pub(super) ruleset_catalog: &'a RulesetCatalog,
    pub(super) resolution: &'a SpellCastResolution,
    /// Combatant who cast the spell, used for directional barrier rules.
    pub(super) caster: CombatTarget,
    pub(super) target: CombatTarget,
    /// Explicit caster DC for effects resolved on behalf of another combatant.
    pub(super) save_dc_override: Option<u8>,
    /// Explicit spell attack bonus for an enemy hostile cast.
    pub(super) spell_attack_bonus_override: Option<i16>,
    /// Explicit casting ability modifier for an enemy hostile cast.
    pub(super) casting_ability_modifier_override: Option<i16>,
    /// Target whose save succeeds automatically due to a reaction feature.
    pub(super) automatic_success_target: Option<CombatTarget>,
    /// Whether casting features belong to the character casting the spell.
    pub(super) use_player_casting_features: bool,
    pub(super) heightened_target: CombatTarget,
    pub(super) heightened_save_pending: &'a Cell<bool>,
    pub(super) forceful_magic_bonus_dice: &'a [crate::DiceGroup],
    pub(super) forceful_magic_bonus_pending: &'a Cell<bool>,
    pub(super) foresight_roll: Option<&'a Cell<Option<(usize, u8)>>>,
    pub(super) condition_to_remove: Option<&'a crate::ContentId>,
    pub(super) held_object_target: Option<&'a crate::ContentId>,
    pub(super) object_drop_direction: Option<crate::DuelObjectDirection>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct SpellCastSource<'a> {
    pub(super) spell: &'a crate::ContentId,
    /// Combatant whose cast determines which side of a barrier is protected.
    pub(super) caster: CombatTarget,
    pub(super) level: u8,
    pub(super) slot_level: Option<u8>,
    pub(super) resistant_level: u8,
    pub(super) save_dc_override: Option<u8>,
    pub(super) spell_attack_bonus_override: Option<i16>,
    pub(super) casting_ability_modifier_override: Option<i16>,
    pub(super) automatic_success_target: Option<CombatTarget>,
    pub(super) use_player_casting_features: bool,
    pub(super) foresight_roll_used: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct CastingCheckContext {
    pub(super) use_player_casting_features: bool,
    pub(super) foresight_roll_used: bool,
}

impl From<SpellCastSource<'_>> for CastingCheckContext {
    fn from(source: SpellCastSource<'_>) -> Self {
        Self {
            use_player_casting_features: source.use_player_casting_features,
            foresight_roll_used: source.foresight_roll_used,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct KnockbackParameters {
    pub(super) base_feet: u16,
    pub(super) casting_modifier_multiplier: u8,
    pub(super) feet_per_spell_level_above_base: u16,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ConditionSpellSource<'a> {
    pub(super) spell: &'a crate::ContentId,
    pub(super) level: u8,
    pub(super) concentration_slot_level: Option<u8>,
    pub(super) sustained_cast: Option<crate::SustainedCast>,
}

#[derive(Clone, Copy)]
pub(super) struct SpellSavingThrow<'a> {
    pub(super) ability: &'a crate::ContentId,
    pub(super) on_success: &'a [SpellEffect],
    pub(super) on_failure: &'a [SpellEffect],
    pub(super) half_damage_on_success: bool,
    pub(super) shared_damage_rolls: Option<&'a [DiceRoll]>,
    pub(super) shared_damage_bonus_dice: Option<&'a [crate::DiceGroup]>,
}

pub(super) struct ResolvedSpellSavingThrow {
    pub(super) roll: Option<DiceRoll>,
    pub(super) dc: u8,
    pub(super) auto_failed: bool,
    pub(super) automatically_succeeded: bool,
    pub(super) roll_mode: crate::RollMode,
    pub(super) penalty_condition: Option<(crate::ContentId, u8)>,
    pub(super) penalty_roll: Option<Box<DiceRoll>>,
    pub(super) success: bool,
    pub(super) damage_outcome: crate::SaveDamageOutcome,
}

#[derive(Clone)]
pub(super) struct SpellDamageParameters<'a> {
    pub(super) dice: &'a [crate::DiceGroup],
    pub(super) bonus_dice: Vec<crate::DiceGroup>,
    pub(super) damage_type: &'a crate::ContentId,
    pub(super) double_damage_to_magic_resistance: bool,
    pub(super) modifier: i16,
    pub(super) half_damage: bool,
    pub(super) damage_multiplier_override: Option<u8>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct SpellDamageApplication {
    pub(super) half_damage: bool,
    pub(super) damage_multiplier_override: Option<u8>,
}

impl SpellDamageApplication {
    pub(super) fn for_effect(self, effect: &SpellEffect) -> Self {
        Self {
            half_damage: saving_throw_halves_effect(effect, self.half_damage),
            ..self
        }
    }

    pub(super) fn delayed_damage(
        self,
        damage: Option<&crate::SpellDelayedDamage>,
    ) -> Option<&crate::SpellDelayedDamage> {
        if self.damage_multiplier_override == Some(0) {
            None
        } else {
            damage
        }
    }
}

pub(super) struct TargetedSpellEffectsContext<'a> {
    pub(super) ruleset_catalog: &'a RulesetCatalog,
    pub(super) magic_rules: Option<&'a MagicRules>,
    pub(super) magic_events: &'a [crate::MagicEvent],
    pub(super) resolution: &'a SpellCastResolution,
    pub(super) target: CombatTarget,
    pub(super) area_center_feet_from_player: Option<u16>,
    pub(super) condition_to_remove: Option<&'a crate::ContentId>,
    pub(super) held_object_target: Option<&'a crate::ContentId>,
    pub(super) object_drop_direction: Option<crate::DuelObjectDirection>,
    pub(super) foresight_roll: Option<&'a Cell<Option<(usize, u8)>>>,
}

pub(super) struct ActiveSustainedAction<'a> {
    pub(super) condition: &'a CombatCondition,
    pub(super) spell: &'a crate::SpellDefinition,
    pub(super) rule: &'a crate::SustainedAction,
}

impl ActiveSustainedAction<'_> {
    pub(super) fn original_cast(
        &self,
        state: &GameState,
        ruleset: &RulesetCatalog,
    ) -> Result<crate::SustainedCast, String> {
        if let Some(cast) = self.condition.sustained_cast {
            return Ok(cast);
        }
        if let Some(cast) = self.cast_from_history(&state.event_log) {
            return Ok(cast);
        }
        // Older saves recorded the defensive dispel level, which cannot
        // establish the damage level of this cast.
        Ok(crate::SustainedCast {
            level: self.spell.level,
            dc: spell_save_dc(state, ruleset)?,
        })
    }

    fn cast_from_history(&self, events: &[GameEvent]) -> Option<crate::SustainedCast> {
        events.iter().rev().take_while(|event| !matches!(
            event, GameEvent::CombatStarted { .. } | GameEvent::CombatEnded { .. }
        )).find_map(|event| {
            let GameEvent::TargetedSpellCast(cast) = event else {
                return None;
            };
            let resolution = cast.magic_events.iter().find_map(|event| match event {
                crate::MagicEvent::SpellCastResolved { resolution }
                    if resolution.spell == self.spell.id => Some(resolution),
                _ => None,
            })?;
            // Legacy Orbis casts stored the original DC on the Dexterity save.
            // Recover it only when that save applied the active condition.
            let dc = cast.applications.iter().find_map(|application| match application {
                SpellEffectApplication::SavingThrow { dc, success: false, effects, .. }
                    if effects.iter().any(|effect| matches!(
                        effect,
                        SpellEffectApplication::ConditionsChanged { target, condition, current, .. }
                            if *target == self.condition.target
                                && *condition == self.condition.condition
                                && current.iter().any(|snapshot|
                                    snapshot.target == self.condition.target
                                        && snapshot.condition == self.condition.condition
                                        && snapshot.source_spell == self.condition.source_spell
                                        && snapshot.source_spell_level == self.condition.source_spell_level
                                        && snapshot.rounds_remaining >= self.condition.rounds_remaining)
                    )) => Some(*dc),
                _ => None,
            })?;
            Some(crate::SustainedCast { level: resolution.effective_spell_level(), dc })
        })
    }
}

pub(super) fn active_sustained_action<'a>(
    combat: &'a CombatState,
    ruleset: &'a RulesetCatalog,
) -> Option<ActiveSustainedAction<'a>> {
    if combat.outcome.is_some() {
        return None;
    }
    combat
        .conditions
        .iter()
        .filter(|active| active.target == CombatTarget::Enemy && active.rounds_remaining > 0)
        .find_map(|condition| {
            let source = condition.source_spell.as_ref()?;
            let spell = ruleset.spells.iter().find(|spell| {
                spell.id == *source
                    && is_concentration_spell(
                        ruleset,
                        source,
                        condition_concentration_slot_level(condition),
                    )
            })?;
            let rule = sustained_action_rule(ruleset, &condition.condition)?;
            Some(ActiveSustainedAction {
                condition,
                spell,
                rule,
            })
        })
}

pub(super) struct ActiveConditionActionEscape<'a> {
    pub(super) condition: &'a CombatCondition,
    pub(super) title: &'a str,
    pub(super) ability: &'a crate::ContentId,
}

pub(super) fn active_condition_action_escape<'a>(
    combat: &'a CombatState,
    ruleset: &'a RulesetCatalog,
) -> Option<ActiveConditionActionEscape<'a>> {
    if combat.outcome.is_some() {
        return None;
    }
    combat
        .conditions
        .iter()
        .filter(|condition| {
            condition.target == CombatTarget::Enemy
                && condition.rounds_remaining > 0
                && (condition.save_dc.is_some()
                    || condition.source_spell.is_some()
                    || condition_has_tag(
                        ruleset,
                        &condition.condition,
                        crate::ConditionTag::GrappleContest,
                    ))
        })
        .find_map(|condition| {
            let definition = ruleset
                .conditions
                .iter()
                .find(|definition| definition.id == condition.condition)?;
            let ability = condition_action_escape_ability(ruleset, &condition.condition)?;
            let title = if let Some(source) = condition.source_spell.as_ref() {
                ruleset
                    .spells
                    .iter()
                    .find(|spell| {
                        spell.id == *source
                            && is_concentration_spell(
                                ruleset,
                                source,
                                condition_concentration_slot_level(condition),
                            )
                    })?
                    .title
                    .as_str()
            } else {
                definition.title.as_str()
            };
            Some(ActiveConditionActionEscape {
                condition,
                title,
                ability,
            })
        })
}

pub(super) struct ConcentrationSaveRule<'a> {
    pub(super) spell: &'a crate::ContentId,
    pub(super) modifier: i16,
    pub(super) auto_failed: bool,
    pub(super) mode: crate::RollMode,
    pub(super) dc: i32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ConditionDuration {
    pub(super) rounds: u16,
    pub(super) replace_existing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DispelCandidate {
    pub(super) source_spell: crate::ContentId,
    pub(super) source_spell_level: u8,
    pub(super) condition: crate::ContentId,
}
