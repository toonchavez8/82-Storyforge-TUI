//! Render spell conditions and held-object effects.

use super::{CombatTarget, SpellEffectApplication, is_persistent_form};

pub(in crate::ui) fn spell_condition_event_line(
    applications: &[SpellEffectApplication],
    condition_definitions: &[storyforge_core::ConditionDefinition],
) -> Option<String> {
    for application in applications {
        match application {
            SpellEffectApplication::ConditionsChanged {
                target,
                condition,
                previous,
                current,
                temporary_exhaustion,
                ..
            } => {
                let Some(active) = current
                    .iter()
                    .find(|active| active.target == *target && active.condition == *condition)
                else {
                    continue;
                };
                let previous_rounds = previous
                    .iter()
                    .find(|active| active.target == *target && active.condition == *condition)
                    .map(|active| active.rounds_remaining);
                if active.rounds_remaining == 0 || previous_rounds == Some(active.rounds_remaining)
                {
                    continue;
                }
                let definition = condition_definitions
                    .iter()
                    .find(|definition| definition.id == *condition);
                let title =
                    definition.map_or(condition.as_str(), |definition| definition.title.as_str());
                let target = match target {
                    CombatTarget::Player => "You".to_owned(),
                    CombatTarget::Enemy => "Opponent".to_owned(),
                    CombatTarget::AdditionalOpponent(id) => format!("Opponent {}", id.0),
                    CombatTarget::Ally(id) => format!("Ally {}", id.0),
                };
                if is_persistent_form(definition) {
                    return Some(format!("{target} gained {title} (until restored)"));
                }
                let unit = if active.rounds_remaining == 1 {
                    "round"
                } else {
                    "rounds"
                };
                let exhaustion = temporary_exhaustion
                    .as_ref()
                    .map_or_else(String::new, |temporary| {
                        format!("; exhaustion at least {}", temporary.imposed_levels)
                    });
                return Some(format!(
                    "{target} gained {title} ({} {unit}{exhaustion})",
                    active.rounds_remaining,
                ));
            }
            SpellEffectApplication::RangedSpellAttack { on_hit, .. }
            | SpellEffectApplication::SavingThrow {
                effects: on_hit, ..
            }
            | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                effects: on_hit, ..
            } => {
                if let Some(line) = spell_condition_event_line(on_hit, condition_definitions) {
                    return Some(line);
                }
            }
            SpellEffectApplication::Area { targets, .. } => {
                for target in targets {
                    if let Some(line) =
                        spell_condition_event_line(&target.effects, condition_definitions)
                    {
                        return Some(line);
                    }
                }
            }
            SpellEffectApplication::HitPointBudgetArea { targets, .. } => {
                for target in targets {
                    if let Some(application) = target.condition_application.as_deref()
                        && let Some(line) = spell_condition_event_line(
                            std::slice::from_ref(application),
                            condition_definitions,
                        )
                    {
                        return Some(line);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

pub(in crate::ui) fn spell_held_object_knockback_event_line(
    applications: &[SpellEffectApplication],
) -> Option<String> {
    for application in applications {
        match application {
            SpellEffectApplication::PullResolved { pulled_feet, .. } => {
                return Some(format!(
                    "Carpe Retractum pulled the caster and target {pulled_feet} ft closer."
                ));
            }
            SpellEffectApplication::ContestedKnockbackResolved {
                caster_check,
                target_check,
                success,
                pushed_feet,
                ..
            } => {
                return Some(if *success {
                    format!(
                        "Depulso pushed the opponent {pushed_feet} ft ({} vs. {}).",
                        caster_check.total, target_check.total
                    )
                } else {
                    format!(
                        "Depulso failed; the opponent stayed in place ({} vs. {}).",
                        caster_check.total, target_check.total
                    )
                });
            }
            SpellEffectApplication::HeldObjectKnockbackResolved {
                object,
                caster_check,
                holder_check,
                success,
                distance_feet,
                ..
            } => {
                return Some(if *success {
                    format!(
                        "Depulso threw {} {distance_feet} ft away ({} vs. {}).",
                        object.title, caster_check.total, holder_check.total
                    )
                } else {
                    format!(
                        "Depulso failed; {} remained held ({} vs. {}).",
                        object.title, caster_check.total, holder_check.total
                    )
                });
            }
            SpellEffectApplication::RangedSpellAttack { on_hit, .. }
            | SpellEffectApplication::SavingThrow {
                effects: on_hit, ..
            }
            | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                effects: on_hit, ..
            } => {
                if let Some(line) = spell_held_object_knockback_event_line(on_hit) {
                    return Some(line);
                }
            }
            SpellEffectApplication::Area { targets, .. } => {
                for target in targets {
                    if let Some(line) = spell_held_object_knockback_event_line(&target.effects) {
                        return Some(line);
                    }
                }
            }
            _ => {}
        }
    }
    None
}
