//! Checks hostile spell actions and their configured saving throws.

use super::super::{
    BTreeMap, BTreeSet, CombatTarget, Diagnostic, DuelHostileSpellAction, Severity,
    SpellDefinition, SpellEffect,
};

#[derive(Clone, Copy)]
pub(in crate::validation) struct HostileSpellActionValidation<'a> {
    pub(in crate::validation) enemy_saving_throw_modifiers:
        &'a BTreeMap<storyforge_core::ContentId, i8>,
    pub(in crate::validation) opponent_distance_feet: Option<u16>,
    pub(in crate::validation) features: &'a [storyforge_core::FeatureDefinition],
    pub(in crate::validation) spells: &'a [SpellDefinition],
    pub(in crate::validation) scene_id: &'a storyforge_core::ContentId,
    pub(in crate::validation) choice_id: &'a str,
}

pub(in crate::validation) fn validate_hostile_spell_action(
    action: &DuelHostileSpellAction,
    context: HostileSpellActionValidation<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(spell) = context.spells.iter().find(|spell| spell.id == action.spell) else {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.missing-hostile-spell",
            message: format!(
                "choice `{}` in scene `{}` references missing hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
        return;
    };

    if !action.has_valid_setup() || action.cast_level < spell.level {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.invalid-hostile-spell-action",
            message: format!(
                "choice `{}` in scene `{}` has invalid level, save DC, or target membership for hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }

    let mut contains_area = false;
    let mut save_abilities = BTreeSet::new();
    if !collect_hostile_spell_definition_rules(
        spell,
        action.cast_level,
        action.caster_level,
        &mut contains_area,
        &mut save_abilities,
    ) {
        // The invalid cast level has already produced a diagnostic above.
        return;
    }

    if contains_area == action.area_targets.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.invalid-hostile-spell-area-membership",
            message: format!(
                "choice `{}` in scene `{}` must record area members only for area spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }

    let target_plan_is_supported = if contains_area {
        action.directly_targeted.is_empty()
    } else {
        action.directly_targeted == [CombatTarget::Player] && action.area_targets.is_empty()
    };
    if !target_plan_is_supported {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.invalid-hostile-spell-target-plan",
            message: format!(
                "choice `{}` in scene `{}` must target only the player directly, or use one area centered on the player, for hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }

    if let Ok(effects) =
        storyforge_core::spell_effects_for_cast_level(spell, action.cast_level, action.caster_level)
    {
        validate_hostile_spell_cast_statistics(action, &effects, &context, diagnostics);
    }

    validate_hostile_spell_enemy_saves(action, save_abilities, &context, diagnostics);
}

fn validate_hostile_spell_cast_statistics(
    action: &DuelHostileSpellAction,
    effects: &[storyforge_core::SpellEffect],
    context: &HostileSpellActionValidation<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let missing_attack_bonus = storyforge_core::hostile_spell_effects_need_attack_bonus(effects)
        && action.spell_attack_bonus.is_none();
    let missing_casting_modifier =
        storyforge_core::hostile_spell_effects_need_casting_ability_modifier(effects)
            && action.spellcasting_ability_modifier.is_none();
    if missing_attack_bonus {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.missing-hostile-spell-attack-bonus",
            message: format!(
                "choice `{}` in scene `{}` needs a spell attack bonus for hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }
    if missing_casting_modifier {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.missing-hostile-spell-casting-ability-modifier",
            message: format!(
                "choice `{}` in scene `{}` needs a spellcasting ability modifier for hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }
    if !missing_attack_bonus
        && !missing_casting_modifier
        && !storyforge_core::hostile_spell_effects_supported_with_caster_stats(
            effects,
            action.spell_attack_bonus,
            action.spellcasting_ability_modifier,
        )
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.unsupported-hostile-spell-effect",
            message: format!(
                "choice `{}` in scene `{}` uses hostile spell `{}` effects that need casting-ability data or unsupported duel mechanics",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }
}

fn validate_hostile_spell_enemy_saves(
    action: &DuelHostileSpellAction,
    save_abilities: BTreeSet<storyforge_core::ContentId>,
    context: &HostileSpellActionValidation<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let enemy_was_affected = action.directly_targeted.contains(&CombatTarget::Enemy)
        || action.area_targets.contains(&CombatTarget::Enemy);
    let enemy_can_be_redirected_to = !enemy_was_affected
        && context.opponent_distance_feet.is_some_and(|distance| {
            context
                .features
                .iter()
                .flat_map(|feature| &feature.effects)
                .any(|effect| {
                    matches!(
                        effect,
                        storyforge_core::AtomicEffect::DeflectIncomingSpell {
                            redirection_range_feet,
                            ..
                        } if distance <= *redirection_range_feet
                    )
                })
        });
    if !enemy_was_affected && !enemy_can_be_redirected_to {
        return;
    }
    for ability in save_abilities {
        if !context.enemy_saving_throw_modifiers.contains_key(&ability) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "combat.missing-hostile-spell-enemy-save",
                message: format!(
                    "choice `{}` in scene `{}` needs an enemy saving throw modifier for `{ability}` when hostile spell `{}` affects the opponent",
                    context.choice_id, context.scene_id, action.spell
                ),
                path: None,
            });
        }
    }
}

pub(in crate::validation) fn collect_hostile_spell_definition_rules(
    spell: &SpellDefinition,
    cast_level: u8,
    caster_level: u8,
    contains_area: &mut bool,
    save_abilities: &mut BTreeSet<storyforge_core::ContentId>,
) -> bool {
    let Ok(effects) =
        storyforge_core::spell_effects_for_cast_level(spell, cast_level, caster_level)
    else {
        return false;
    };
    collect_hostile_spell_rules(&effects, contains_area, save_abilities);
    true
}

fn collect_hostile_spell_rules(
    effects: &[SpellEffect],
    contains_area: &mut bool,
    save_abilities: &mut BTreeSet<storyforge_core::ContentId>,
) {
    for effect in effects {
        match effect {
            SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                save_abilities.insert(ability.clone());
                collect_hostile_spell_rules(on_success, contains_area, save_abilities);
                collect_hostile_spell_rules(on_failure, contains_area, save_abilities);
                for step in upcast {
                    collect_hostile_spell_rules(
                        &step.additional_effects,
                        contains_area,
                        save_abilities,
                    );
                }
            }
            SpellEffect::Area { effects, .. } => {
                *contains_area = true;
                collect_hostile_spell_rules(effects, contains_area, save_abilities);
            }
            SpellEffect::CreateCombatArea { .. } => *contains_area = true,
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                collect_hostile_spell_rules(on_hit, contains_area, save_abilities);
                for step in on_hit_cantrip_scaling {
                    collect_hostile_spell_rules(
                        &step.additional_effects,
                        contains_area,
                        save_abilities,
                    );
                }
                for step in on_hit_upcast {
                    collect_hostile_spell_rules(
                        &step.additional_effects,
                        contains_area,
                        save_abilities,
                    );
                }
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                collect_hostile_spell_rules(
                    std::slice::from_ref(effect.as_ref()),
                    contains_area,
                    save_abilities,
                );
            }
            _ => {}
        }
    }
}
