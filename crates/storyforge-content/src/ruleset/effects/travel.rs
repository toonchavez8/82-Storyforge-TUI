//! Validate travel and exploration effects and their references.

use super::{AtomicEffect, Diagnostic, EffectReferences, Severity, missing_reference};

pub(super) fn validate(
    effect: &AtomicEffect,
    references: &EffectReferences<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let &EffectReferences {
        abilities,
        derived,
        allow_feature_passives,
        ..
    } = references;
    match effect {
        AtomicEffect::GrantWrittenCiphers {
            ability,
            proficiency,
        } => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-cipher-feature",
                    message: "written cipher creation must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
            if !abilities.contains(ability.as_str()) {
                missing_reference("cipher ability", ability, diagnostics);
            }
            if !derived.contains(proficiency.as_str()) {
                missing_reference("cipher proficiency bonus", proficiency, diagnostics);
            }
        }
        AtomicEffect::RecallSeenScenes { days } => {
            if !allow_feature_passives || *days == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-scene-recall",
                    message: "scene recall must be an atomic feature with a positive day count"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::KnowNorthAndDaylight => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "direction knowledge must be declared by an atomic feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::ProtectRestingGroupWhileWatching => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-rest-watch-feature",
                    message: "resting group protection must be declared by an atomic feature"
                        .into(),
                    path: None,
                });
            }
        }
        AtomicEffect::IgnoreDifficultTerrainWhileTraveling => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-terrain-travel-feature",
                        message: "Ignoring difficult terrain while traveling must be declared by an atomic feature".into(),
                        path: None,
                    });
            }
        }
        AtomicEffect::IgnoreFastTravelPassivePenalty => {}
        _ => unreachable!("effect routed to the wrong validator"),
    }
}
