//! Validate spell effects and their references.

use super::{AtomicEffect, BTreeSet, Diagnostic, EffectReferences, Severity};

#[expect(
    clippy::too_many_lines,
    reason = "spell effect checks keep their typed diagnostics together"
)]
pub(super) fn validate(
    effect: &AtomicEffect,
    references: &EffectReferences<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let &EffectReferences {
        spells,
        allow_feature_passives,
        ..
    } = references;
    match effect {
        AtomicEffect::BonusSpellHealing {
            minimum_spell_level,
            base_bonus,
            bonus_per_spell_level,
        } => {
            if !(1..=9).contains(minimum_spell_level)
                || u32::from(*base_bonus) + u32::from(*bonus_per_spell_level) * 9 > i16::MAX as u32
            {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-spell-healing-bonus",
                        message: "spell-healing bonuses need a minimum level from 1 through 9 and a maximum bonus within the supported range".to_owned(),
                        path: None,
                    });
            }
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "spell-healing bonuses must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::BonusSpellDamageDice { dice } => {
            if dice.is_empty()
                || dice
                    .iter()
                    .any(|group| group.count == 0 || group.sides == 0)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-spell-damage-bonus-dice",
                    message: "spell damage bonuses must contain positive dice groups".to_owned(),
                    path: None,
                });
            }
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "spell damage bonuses must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::ResistDamageType { .. } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "damage resistance must be declared by an atomic feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::VulnerableToDamageType { .. } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "damage vulnerability must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::ImmuneToDamageType { .. } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "damage immunity must be declared by an atomic feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::DoubleCharmAreaSize => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "Charm area size bonuses must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::BonusHalfDexterityToSpellAttack
        | AtomicEffect::ReduceCoverForRangedSpellAttacks => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "spell attack bonuses must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::AllowWandlessCasting { spells: allowed } => {
            let unique: BTreeSet<_> = allowed.iter().collect();
            if !allow_feature_passives
                || allowed.is_empty()
                || unique.len() != allowed.len()
                || allowed.iter().any(|spell| !spells.contains(spell.as_str()))
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-wandless-casting",
                    message: "wandless casting requires a feature with unique, defined spells"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::IgnoreBroomstickFlightAttackDisadvantage => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "broomstick flight benefits must be granted by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::IncreaseTaggedSpellLevel { levels, .. } => {
            if !allow_feature_passives || !(1..=9).contains(levels) {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Tagged spell level increases must be granted by an atomic feature and range from one through nine".to_owned(),
                        path: None,
                    });
            }
        }
        AtomicEffect::ExtendHealingSpellRange => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "Healing spell range bonuses must be granted by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::AllowHealingSpellsOnBeasts => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "Healing spells targeting beasts must be granted by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::RitualCasting => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "ritual casting must be granted by an atomic feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::DeflectIncomingSpell {
            sorcery_points_per_spell_level,
            redirection_range_feet,
        } => {
            if *sorcery_points_per_spell_level == 0 || *redirection_range_feet == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-spell-deflection",
                    message:
                        "spell deflection needs a positive Sorcery Point cost and redirection range"
                            .to_owned(),
                    path: None,
                });
            }
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "spell deflection must be declared by an atomic feature".to_owned(),
                    path: None,
                });
            }
        }
        _ => unreachable!("effect routed to the wrong validator"),
    }
}
