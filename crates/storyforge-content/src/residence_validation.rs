use std::collections::BTreeMap;

use storyforge_core::{ContentId, ResidenceDefinition, SceneCondition, SceneEffect};

use crate::{Diagnostic, LoadedCampaign, Severity};

pub(crate) fn validate(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
    let entrances = validate_definitions(campaign, diagnostics);
    validate_routes(campaign, &entrances, diagnostics);
}

fn validate_definitions<'a>(
    campaign: &'a LoadedCampaign,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<&'a ContentId, &'a ContentId> {
    let mut definitions: BTreeMap<&ContentId, &ResidenceDefinition> = BTreeMap::new();
    let mut entrances: BTreeMap<&ContentId, &ContentId> = BTreeMap::new();
    for scene in &campaign.scenes {
        for choice in &scene.choices {
            let gate = match &choice.condition {
                Some(SceneCondition::ResidenceEntryAllowed(residence)) => Some(residence.as_ref()),
                _ => None,
            };
            let invitations = choice.effects.iter().filter_map(|effect| match effect {
                SceneEffect::InviteToResidence {
                    residence,
                    occupant,
                } => Some((residence.as_ref(), Some(occupant))),
                _ => None,
            });
            for (residence, occupant) in gate
                .map(|residence| (residence, None))
                .into_iter()
                .chain(invitations)
            {
                let conflict = definitions
                    .insert(&residence.id, residence)
                    .is_some_and(|previous| previous != residence);
                let valid_occupants = residence.occupants.iter().all(|id| {
                    campaign
                        .relationships
                        .actors
                        .iter()
                        .any(|actor| &actor.id == id)
                });
                let valid_invitation = occupant.is_none_or(|id| {
                    residence.occupants.contains(id)
                        && matches!(
                            choice.effects.as_slice(),
                            [SceneEffect::InviteToResidence { .. }]
                        )
                        && choice.target.is_none()
                        && choice.check.is_none()
                        && choice.combat.is_none()
                });
                if conflict
                    || !residence.is_valid_for(&campaign.ruleset.catalog)
                    || !valid_occupants
                    || !valid_invitation
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "residence.invalid-definition",
                        message: format!(
                            "choice `{}` in `{}` has an invalid or conflicting residence `{}`",
                            choice.id, scene.id, residence.id
                        ),
                        path: None,
                    });
                }
            }
            if let Some(residence) = gate {
                if let Some(target) = &choice.target
                    && choice.check.is_none()
                    && choice.combat.is_none()
                {
                    if entrances
                        .insert(target, &residence.id)
                        .is_some_and(|id| id != &residence.id)
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "residence.conflicting-entrance",
                            message: format!("scene `{target}` has conflicting residence gates"),
                            path: None,
                        });
                    }
                } else {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "residence.invalid-entrance",
                        message: format!(
                            "choice `{}` must lead directly into the residence",
                            choice.id
                        ),
                        path: None,
                    });
                }
            }
        }
    }
    entrances
}

fn validate_routes(
    campaign: &LoadedCampaign,
    entrances: &BTreeMap<&ContentId, &ContentId>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if entrances.contains_key(&campaign.manifest.entry_scene) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "residence.unguarded-entrance",
            message: "the starting scene cannot be a gated residence interior".into(),
            path: None,
        });
    }
    for scene in &campaign.scenes {
        for choice in &scene.choices {
            let direct_gate = match (&choice.condition, &choice.target) {
                (Some(SceneCondition::ResidenceEntryAllowed(residence)), Some(target))
                    if choice.check.is_none() && choice.combat.is_none() =>
                {
                    Some((target, &residence.id))
                }
                _ => None,
            };
            let targets = choice
                .target
                .iter()
                .chain(
                    choice
                        .check
                        .iter()
                        .flat_map(|check| check.success_target.iter().chain(&check.failure_target)),
                )
                .chain(choice.combat.iter().flat_map(|combat| {
                    combat
                        .victory_target
                        .iter()
                        .chain(&combat.escape_target)
                        .chain(&combat.defeat_target)
                }));
            for target in targets {
                if let Some(residence) = entrances.get(target)
                    && direct_gate != Some((target, *residence))
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "residence.unguarded-entrance",
                        message: format!(
                            "choice `{}` in `{}` enters `{target}` without its residence gate",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
            }
        }
    }
}
