//! Validate combat and recovery effects and their references.

use super::{
    AtomicEffect, ConditionTag, Diagnostic, EffectReferences, Severity, missing_reference,
    validate_formula,
};

#[expect(
    clippy::too_many_lines,
    reason = "combat effects validate their related grants and references together"
)]
pub(super) fn validate(
    effect: &AtomicEffect,
    references: &EffectReferences<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let &EffectReferences {
        effects,
        abilities,
        resources,
        rest_recovery_resources,
        skills,
        condition_definitions,
        conditions,
        derived,
        classes,
        magic_profiles,
        condition_tags,
        allow_feature_passives,
        ..
    } = references;
    match effect {
        AtomicEffect::BonusProficiencyToUnarmedStrikeDamage => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "unarmed strike damage bonuses must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::UnarmedStrikeDamageDie(sides) => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "unarmed damage dice must be granted by an atomic feature".to_owned(),
                    path: None,
                });
            }
            if !(2..=20).contains(sides) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-unarmed-damage-die",
                    message: "unarmed damage dice must have two through twenty sides".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantAttackAdvantageAgainstGrappled
        | AtomicEffect::GrantBonusGrappleAfterUnarmedHit
        | AtomicEffect::GrantGrapplePin
        | AtomicEffect::GrantGrappleTakedown
        | AtomicEffect::GrantGrappleDisarm => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "grapple benefits must be granted by an atomic feature".to_owned(),
                    path: None,
                });
            }
            if matches!(effect, AtomicEffect::GrantGrapplePin)
                && condition_definitions
                    .iter()
                    .filter(|condition| condition.tags.contains(&ConditionTag::GrapplePin))
                    .count()
                    != 1
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-grapple-pin-condition",
                    message: "Pin requires exactly one grapple-linked condition".to_owned(),
                    path: None,
                });
            }
            if matches!(effect, AtomicEffect::GrantGrappleTakedown)
                && !condition_tags.contains(&ConditionTag::Prone)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-takedown-prone-condition",
                    message: "Takedown requires a Prone condition".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::ClassHealing {
            class,
            resource,
            die_sides,
        } => {
            if !allow_feature_passives || !(2..=100).contains(die_sides) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-class-healing",
                    message: "class healing must be an atomic feature with a valid die".to_owned(),
                    path: None,
                });
            }
            if !classes.contains(class.as_str()) {
                missing_reference("class healing class", class, diagnostics);
            }
            if !resources.contains(resource.as_str()) || !effects.iter().any(|effect| {
                    matches!(effect, AtomicEffect::GrantResource { resource: granted, .. } if granted == resource)
                }) {
                    missing_reference("class healing granted resource", resource, diagnostics);
                }
        }
        AtomicEffect::TacticalMind { class, resource } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-tactical-mind",
                    message: "Tactical Mind must be granted by an atomic feature".to_owned(),
                    path: None,
                });
            }
            if !classes.contains(class.as_str()) {
                missing_reference("Tactical Mind class", class, diagnostics);
            }
            if !resources.contains(resource.as_str()) {
                missing_reference("Tactical Mind resource", resource, diagnostics);
            }
        }
        AtomicEffect::TacticalShift { class, resource } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-tactical-shift",
                    message: "Tactical Shift must be granted by an atomic feature".to_owned(),
                    path: None,
                });
            }
            if !classes.contains(class.as_str()) {
                missing_reference("Tactical Shift class", class, diagnostics);
            }
            if !resources.contains(resource.as_str()) {
                missing_reference("Tactical Shift resource", resource, diagnostics);
            }
        }
        AtomicEffect::ActionSurge { class, resource } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-action-surge",
                    message: "Action Surge must be granted by an atomic feature".to_owned(),
                    path: None,
                });
            }
            if !classes.contains(class.as_str()) {
                missing_reference("Action Surge class", class, diagnostics);
            }
            if !resources.contains(resource.as_str()) {
                missing_reference("Action Surge resource", resource, diagnostics);
            }
        }
        AtomicEffect::AttackActionAttackCount { attacks } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "Attack action counts must be granted by an atomic feature".to_owned(),
                    path: None,
                });
            }
            if !(2..=20).contains(attacks) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-attack-action-count",
                    message: "Attack action counts must be from two through twenty".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::RerollLowHitDice => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-hit-die-reroll",
                    message: "Hit Die rerolls must be declared by an atomic feature".into(),
                    path: None,
                });
            }
        }
        AtomicEffect::MinimumHitDieHealing {
            ability_multiplier,
            minimum,
        } => {
            if !allow_feature_passives || *ability_multiplier == 0 || *minimum == 0 {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hit-die-healing",
                        message: "a Hit Die healing floor must be an atomic feature with a positive multiplier and minimum".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::ResistOneConditionOncePerLongRest { resource } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-condition-resistance",
                    message: "condition resistance must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
            if !effects.iter().any(|candidate| {
                matches!(
                    candidate,
                    AtomicEffect::GrantResource {
                        resource: granted_resource,
                        ..
                    } if granted_resource == resource
                )
            }) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-condition-resistance-resource",
                    message: "condition resistance features must grant their tracked resource"
                        .to_owned(),
                    path: None,
                });
            }
            if !rest_recovery_resources.contains(resource.as_str()) {
                missing_reference(
                    "long-rest condition-resistance resource",
                    resource,
                    diagnostics,
                );
            }
        }
        AtomicEffect::HeroicInspiration { resource } => {
            if !allow_feature_passives
                || !effects.iter().any(|candidate| {
                    matches!(candidate,
                        AtomicEffect::GrantResource {
                            resource: granted,
                            maximum: storyforge_core::RuleFormula::Constant(1),
                        } if granted == resource)
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-heroic-inspiration",
                    message:
                        "Heroic Inspiration must be a feature that grants one unit of its resource"
                            .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::CalmBeast {
            resource,
            skill,
            dc,
            condition,
        } => {
            let valid_resource = rest_recovery_resources.contains(resource.as_str())
                    && effects.iter().any(|effect| matches!(effect,
                        AtomicEffect::GrantResource { resource: granted, maximum: storyforge_core::RuleFormula::Constant(1) }
                        if granted == resource));
            let valid_condition = condition_definitions.iter().any(|definition| {
                definition.id == *condition
                    && definition.prevents_hostile_actions
                    && definition.ends_when_harmed_by_player
                    && definition
                        .tags
                        .contains(&storyforge_core::ConditionTag::UntilHarmed)
            });
            if !allow_feature_passives
                || !valid_resource
                || !skills.contains(skill.as_str())
                || !(1..=30).contains(dc)
                || !valid_condition
            {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-calm-beast",
                        message: "Beast calming requires an atomic feature, a single recoverable use, a skill, a valid DC, and a persistent harm-ended condition".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::CharmHumanoid {
            resource,
            range_feet,
            save_ability,
            save_dc,
            condition,
            duration_rounds,
            ..
        } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-charm-action",
                    message: "humanoid charm actions must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
            if !effects.iter().any(|candidate| {
                matches!(
                    candidate,
                    AtomicEffect::GrantResource {
                        resource: granted_resource,
                        ..
                    } if granted_resource == resource
                )
            }) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-charm-resource",
                    message: "humanoid charm features must grant their tracked resource".to_owned(),
                    path: None,
                });
            }
            if !rest_recovery_resources.contains(resource.as_str()) {
                missing_reference("long-rest charm resource", resource, diagnostics);
            }
            if !abilities.contains(save_ability.as_str()) {
                missing_reference("charm saving throw ability", save_ability, diagnostics);
            }
            if !conditions.contains(condition.as_str()) {
                missing_reference("charm condition", condition, diagnostics);
            }
            if let Some(definition) = condition_definitions
                .iter()
                .find(|definition| definition.id == *condition)
                && !(definition.prevents_hostile_actions && definition.ends_when_harmed_by_player)
            {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-condition",
                        message: "humanoid charm conditions must suppress hostile responses and end when the player harms the target".to_owned(),
                        path: None,
                    });
            }
            if *range_feet == 0 || *duration_rounds == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-charm-action",
                    message: "humanoid charm actions need a positive range and duration".to_owned(),
                    path: None,
                });
            }
            validate_formula(
                save_dc,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
        }
        _ => unreachable!("effect routed to the wrong validator"),
    }
}
