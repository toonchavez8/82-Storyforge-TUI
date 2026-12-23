//! Checks classes, training, exams, and puzzle definitions.

use super::{BTreeSet, Diagnostic, LoadedCampaign, SceneEffect, Severity};

use super::social::valid_cipher_effect;

pub(super) fn validate_exams(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
    let path = Some(campaign.root.join("exams.ron"));
    let mut report = |code, message: String| {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code,
            message,
            path: path.clone(),
        });
    };
    if !campaign.exams.exams.is_empty()
        && let Err(error) = campaign.quest_rules()
    {
        report("exam.invalid", error.to_string());
    }
    for exam in &campaign.exams.exams {
        if exam.check.stealth.is_some() {
            report(
                "exam.invalid-check",
                format!("exam `{}` cannot use a scene stealth opening", exam.id),
            );
        }
        if !campaign
            .world
            .locations
            .iter()
            .any(|location| location.id == exam.location)
        {
            report(
                "exam.missing-location",
                format!(
                    "exam `{}` references unknown location `{}`",
                    exam.id, exam.location
                ),
            );
        }
        if let Some(skill) = &exam.check.skill
            && !campaign
                .ruleset
                .catalog
                .skills
                .iter()
                .any(|definition| &definition.id == skill)
        {
            report(
                "exam.missing-skill",
                format!("exam `{}` references unknown skill `{skill}`", exam.id),
            );
        }
    }
}

pub(super) fn validate_puzzles(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
    let path = Some(campaign.root.join("puzzles.ron"));
    let mut report = |code, message: String| {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code,
            message,
            path: path.clone(),
        });
    };
    if let Err(error) =
        storyforge_core::QuestRules::default().with_puzzles(campaign.puzzles.puzzles.clone())
    {
        report("puzzle.invalid", error.to_string());
    }
    if !campaign.puzzles.puzzles.is_empty() && campaign.world.starting_location.is_none() {
        report(
            "puzzle.missing-world",
            "puzzles require a world starting location".to_owned(),
        );
    }
    let catalog = &campaign.ruleset.catalog;
    for puzzle in &campaign.puzzles.puzzles {
        if !campaign
            .world
            .locations
            .iter()
            .any(|location| location.id == puzzle.location)
        {
            report(
                "puzzle.missing-location",
                format!(
                    "puzzle `{}` references unknown location `{}`",
                    puzzle.id, puzzle.location
                ),
            );
        }
        for skill in puzzle
            .hints
            .iter()
            .filter_map(|hint| hint.required_skill.as_ref())
        {
            if !catalog
                .skills
                .iter()
                .any(|definition| &definition.id == skill)
            {
                report(
                    "puzzle.missing-skill",
                    format!("puzzle `{}` references unknown skill `{skill}`", puzzle.id),
                );
            }
        }
        for cost in puzzle
            .hints
            .iter()
            .filter_map(|hint| hint.cost.as_ref())
            .chain(puzzle.bypass_cost.iter())
            .chain(puzzle.reset_cost.iter())
        {
            if !catalog.items.iter().any(|item| {
                item.id == cost.item
                    && item
                        .inventory
                        .as_ref()
                        .is_some_and(|profile| profile.stack_limit.is_some() && !profile.quest_item)
            }) {
                report(
                    "puzzle.invalid-cost-item",
                    format!(
                        "puzzle `{}` requires a removable stackable item `{}`",
                        puzzle.id, cost.item
                    ),
                );
            }
        }
    }
}

fn validate_school_training(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
    for subject in &campaign.school.training {
        if !campaign
            .ruleset
            .catalog
            .features
            .iter()
            .any(|feature| feature.id == subject.feature)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "school.missing-feature",
                message: format!(
                    "training `{}` grants unknown feature `{}`",
                    subject.id, subject.feature
                ),
                path: Some(campaign.root.join("school.ron")),
            });
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "school references and effects are validated together"
)]
pub(super) fn validate_school(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_school_training(campaign, diagnostics);
    let path = Some(campaign.root.join("school.ron"));
    let mut report = |code, message: String| {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code,
            message,
            path: path.clone(),
        });
    };
    if let Err(error) = storyforge_core::SchoolRules::with_catalog(
        campaign.school.classes.clone(),
        campaign.school.cohorts.clone(),
        campaign.school.training.clone(),
    ) {
        report("school.invalid", error);
    }
    if !campaign.school.classes.is_empty() && campaign.world.starting_location.is_none() {
        report(
            "school.missing-clock",
            "school sessions require a world starting location".to_owned(),
        );
    }
    for session in &campaign.school.classes {
        if !scene_ids.contains(session.scene.as_str()) {
            report(
                "school.missing-scene",
                format!(
                    "class `{}` references unknown scene `{}`",
                    session.id, session.scene
                ),
            );
        }
        if !campaign
            .world
            .locations
            .iter()
            .any(|location| location.id == session.location)
        {
            report(
                "school.missing-location",
                format!(
                    "class `{}` references unknown location `{}`",
                    session.id, session.location
                ),
            );
        }
        for effect in session
            .attendance_effects
            .iter()
            .chain(&session.absence_effects)
        {
            match effect {
                SceneEffect::MagicalAging { .. }
                | SceneEffect::InteractWithSubstance { .. }
                | SceneEffect::InviteToResidence { .. }
                | SceneEffect::StudyCreatureTracks { .. }
                | SceneEffect::TrackHuntedCreature { .. }
                | SceneEffect::ObserveInLight { .. }
                | SceneEffect::InspectDrasticDisguise { .. }
                | SceneEffect::SenseMagic { .. }
                | SceneEffect::InspectMagic { .. }
                | SceneEffect::EndMagicSense => {
                    report(
                        "school.invalid-effect",
                        "creature tracking and study must be scene choices".into(),
                    );
                }
                _ if !valid_cipher_effect(effect, &campaign.ruleset.catalog) => {
                    report(
                        "school.invalid-cipher",
                        format!("class `{}` has an invalid cipher effect", session.id),
                    );
                }
                SceneEffect::SetFlag { key, .. } | SceneEffect::AddFlag { key, .. }
                    if key.trim().is_empty() =>
                {
                    report(
                        "school.invalid-effect",
                        format!("class `{}` has an empty flag key", session.id),
                    );
                }
                SceneEffect::LearnRecipe { recipe }
                    if !campaign
                        .recipes
                        .recipes
                        .iter()
                        .any(|entry| entry.id == *recipe) =>
                {
                    report(
                        "school.missing-recipe",
                        format!("class `{}` teaches unknown recipe `{recipe}`", session.id),
                    );
                }
                SceneEffect::AwardExperience { reward }
                    if !campaign
                        .ruleset
                        .catalog
                        .experience
                        .awards
                        .contains_key(reward) =>
                {
                    report(
                        "school.missing-experience-award",
                        format!("class `{}` grants unknown XP award `{reward}`", session.id),
                    );
                }
                _ => {}
            }
        }
    }
}
