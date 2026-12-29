//! Validate passive trait effects and their references.

use super::{AtomicEffect, BTreeSet, Diagnostic, EffectReferences, Severity, missing_reference};

#[expect(
    clippy::too_many_lines,
    reason = "passive trait checks keep their typed diagnostics together"
)]
pub(super) fn validate(
    effect: &AtomicEffect,
    references: &EffectReferences<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let &EffectReferences {
        abilities,
        items,
        classes,
        allow_feature_passives,
        ..
    } = references;
    match effect {
        AtomicEffect::FreezeAge => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-freeze-age",
                    message: "age immunity requires an atomic feature".into(),
                    path: None,
                });
            }
        }
        AtomicEffect::AgeAtOneTenthRate => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-age-rate",
                    message: "a natural aging rate requires an atomic feature".into(),
                    path: None,
                });
            }
        }
        AtomicEffect::SubstanceAversion { substance } => {
            if !allow_feature_passives || !items.contains(substance.as_str()) {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-substance-aversion",
                        message: format!("substance aversion requires an atomic feature and a known item: {substance}"),
                        path: None,
                    });
            }
        }
        AtomicEffect::RequireResidenceInvitation => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-residence-invitation",
                    message: "the residence invitation rule requires an atomic feature".into(),
                    path: None,
                });
            }
        }
        AtomicEffect::DisadvantageInDirectSunlight => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-sunlight-disadvantage",
                    message: "sunlight disadvantage requires an atomic feature".into(),
                    path: None,
                });
            }
        }
        AtomicEffect::DamageAtTurnStartInDirectSunlight { amount } => {
            if !allow_feature_passives || *amount == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-sunlight-damage",
                    message: "sunlight damage requires an atomic feature and a positive amount"
                        .into(),
                    path: None,
                });
            }
        }
        AtomicEffect::ReplaceRestProvisions { .. } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-rest-provision-override",
                    message: "rest provision replacement requires an atomic feature".into(),
                    path: None,
                });
            }
        }
        AtomicEffect::Darkvision { range_feet } => {
            if !allow_feature_passives || *range_feet == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-darkvision",
                    message: "darkvision requires an atomic feature and a positive range".into(),
                    path: None,
                });
            }
        }
        AtomicEffect::SenseMagic { profile } => {
            if !allow_feature_passives || !profile.is_valid() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-magic-sense",
                    message: "magic sensing requires an atomic feature and positive thresholds"
                        .into(),
                    path: None,
                });
            }
        }
        AtomicEffect::SenseHuntedCreature { range_feet } => {
            if !allow_feature_passives || *range_feet == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-hunted-sense",
                    message: "Hunted sensing requires an atomic feature and a positive range"
                        .into(),
                    path: None,
                });
            }
        }
        AtomicEffect::StudyCreatureTracks => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "creature track study must be declared by an atomic feature".into(),
                    path: None,
                });
            }
        }
        AtomicEffect::ArmorClassBonusWhileEquipped { bonus, .. } => {
            if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-armor-class-bonus",
                        message: "equipped armor class bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::IgnoreArmorStrengthSpeedPenalty => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-armor-speed-exemption",
                    message: "armor speed exemptions must be granted by a feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::OffhandWeaponAbilityModifier => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-offhand-ability-modifier",
                    message: "offhand ability modifiers must be granted by a feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::WeaponDamageBonusWhileEquipped { bonus, .. }
        | AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { bonus, .. } => {
            if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-damage-bonus",
                        message: "equipped weapon damage bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::WeaponAttackBonusWhileEquipped { bonus, .. } => {
            if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-attack-bonus",
                        message: "equipped weapon attack bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { maximum, .. } => {
            if !allow_feature_passives || !(1..=10).contains(maximum) {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-damage-reroll",
                        message: "weapon damage rerolls must be declared by a feature with a positive threshold up to 10".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::MinimumWeaponDamageDieWhileEquipped { minimum, .. } => {
            if !allow_feature_passives || !(2..=10).contains(minimum) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-equipped-weapon-damage-minimum",
                    message: "weapon damage minimums require a feature and a value from 2 to 10"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::ProtectionReaction => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-protection-reaction",
                    message: "Protection must be granted by an atomic feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::LunarTransformation { alignment } => {
            if !allow_feature_passives || alignment.trim().is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-lunar-transformation",
                    message:
                        "lunar transformation requires an atomic feature and a nonempty alignment"
                            .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::LunarRecovery {
            ability,
            score_penalty,
            exhaustion_levels,
            days_after: _,
        } => {
            if !abilities.contains(ability.as_str()) {
                missing_reference("lunar recovery ability", ability, diagnostics);
            }
            if !allow_feature_passives || *score_penalty == 0 || *exhaustion_levels == 0 {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-lunar-recovery",
                        message: "lunar recovery requires a feature and positive penalty and exhaustion values".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::SetStandingMovementCost(feet) => {
            if !allow_feature_passives || *feet == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-standing-cost",
                    message: "standing costs must be positive and declared on a feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::PreventSurpriseWhileConscious => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "surprise protection must be declared on a feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::SenseIntelligentAttitudes => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "attitude sensing must be declared on a feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::SenseHitPointsAfterObservation { seconds } => {
            if !allow_feature_passives || *seconds == 0 || *seconds > 3600 || seconds % 6 != 0 {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hit-point-sensing",
                        message: "hit point sensing must be a feature with an observation time of 6 to 3600 seconds in whole rounds".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::GrantForesight {
            classes: configured_classes,
            rolls,
            improved_at_level,
            improved_rolls,
        } => {
            let mut seen = BTreeSet::new();
            for class in configured_classes {
                if !classes.contains(class.as_str()) {
                    missing_reference("foresight class", class, diagnostics);
                }
                if !seen.insert(class) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-foresight",
                        message: "foresight classes must be unique".to_owned(),
                        path: None,
                    });
                }
            }
            if !allow_feature_passives
                || configured_classes.is_empty()
                || !(1..=4).contains(rolls)
                || !(1..=20).contains(improved_at_level)
                || *improved_rolls < *rolls
                || *improved_rolls > 4
            {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-foresight",
                        message: "foresight must be a feature with a valid class, level, and one to four rolls".to_owned(),
                        path: None,
                    });
            }
        }
        _ => unreachable!("effect routed to the wrong validator"),
    }
}
