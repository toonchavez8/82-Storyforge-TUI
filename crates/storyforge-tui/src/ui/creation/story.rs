//! Stage-specific creation guidance and the player-facing character review summary.
//!
//! The summary reads the draft and authored catalogs without changing selection or gameplay state.

use super::super::{App, CreationStage, CreationStepKind, creation_summary};
use super::actions::casting_style_title;

/// Renders the current creation step and the player-facing state that will be saved.
#[expect(
    clippy::too_many_lines,
    reason = "creation copy is kept in one ordered story panel"
)]
pub(in crate::ui) fn render_creation_story(app: &App) -> String {
    let draft = &app.creation.draft;
    let heading = app.configured_creation_step().map_or_else(
        || format!("{:?}", app.creation.stage),
        |step| step.title.clone(),
    );
    let mut lines = vec![format!("Character creation: {heading}"), String::new()];
    match app.creation.stage {
        CreationStage::Configured => {
            let Some(step) = app.configured_creation_step() else {
                lines.push("The active ruleset step is missing.".to_owned());
                return lines.join("\n");
            };
            if !step.description.is_empty() {
                lines.push(step.description.clone());
                lines.push(String::new());
            }
            match &step.kind {
                CreationStepKind::Identity => {
                    let name_marker = if app.identity_field == crate::app::IdentityField::Name {
                        ">"
                    } else {
                        " "
                    };
                    let pronouns_marker =
                        if app.identity_field == crate::app::IdentityField::Pronouns {
                            ">"
                        } else {
                            " "
                        };
                    lines.push(format!("{name_marker} Name: {}", draft.name));
                    lines.push(format!(
                        "{pronouns_marker} Pronouns: {}",
                        ["he/him", "she/her", "they/them"][app.pronoun_selected]
                    ));
                    let age_marker = if app.identity_field == crate::app::IdentityField::Age {
                        ">"
                    } else {
                        " "
                    };
                    lines.push(format!(
                        "{age_marker} Age: {}",
                        draft
                            .age_years
                            .map_or_else(|| "optional".into(), |age| age.to_string())
                    ));
                    lines.push(
                        "Type directly. Tab switches fields. F2 edits age. Enter continues."
                            .to_owned(),
                    );
                }
                CreationStepKind::AbilityScores => lines.extend([
                    "Choose how your abilities are made.".to_owned(),
                    "Digital Roll uses six runtime-random 4d6-drop-lowest rolls.".to_owned(),
                    "Point Buy gives you 27 points across scores from 8 to 15.".to_owned(),
                    "Use Up/Down to choose a row and Left/Right to edit.".to_owned(),
                ]),
                CreationStepKind::AbilityAdjustments => {
                    let grants = app.ability_adjustment_grants();
                    if grants.is_empty() {
                        lines.push("No flexible ability increases are active.".to_owned());
                    } else {
                        lines.push("Assign each earned increase to an ability.".to_owned());
                        for grant in grants {
                            let assigned = draft
                                .ability_adjustments
                                .get(&grant.source)
                                .map_or(0, Vec::len);
                            lines.push(format!(
                                "{}: {}/{} assigned (+{} each)",
                                app.creation_title(&grant.source),
                                assigned,
                                grant.count,
                                grant.amount
                            ));
                        }
                    }
                    lines.push("Enter assigns the highlighted ability.".to_owned());
                }
                CreationStepKind::Review => {
                    lines.push(format!("Name: {} ({})", draft.name, draft.pronouns));
                    for (category, selected) in &draft.selections {
                        let title = app
                            .campaign
                            .as_ref()
                            .and_then(|campaign| {
                                campaign
                                    .ruleset
                                    .catalog
                                    .creation_categories
                                    .iter()
                                    .find(|candidate| candidate.id == *category)
                            })
                            .map_or_else(
                                || category.to_string(),
                                |category| category.title.clone(),
                            );
                        lines.push(format!(
                            "{title}: {}",
                            selected
                                .iter()
                                .map(|id| app.creation_title(id))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    lines.extend([
                        String::new(),
                        "Press Enter to confirm this character.".to_owned(),
                    ]);
                }
                CreationStepKind::Category(_) => {
                    lines.push("Use Up/Down to choose. Enter selects. i opens details.".to_owned());
                }
            }
        }
        CreationStage::Identity => {
            let name_marker = if app.identity_field == crate::app::IdentityField::Name {
                ">"
            } else {
                " "
            };
            let pronouns_marker = if app.identity_field == crate::app::IdentityField::Pronouns {
                ">"
            } else {
                " "
            };
            lines.push(format!("{name_marker} Name: {}", draft.name));
            let pronouns = ["he/him", "her/she", "they/them"][app.pronoun_selected];
            lines.push(format!("{pronouns_marker} Pronouns: {pronouns}"));
            for (index, choice) in ["he/him", "her/she", "they/them"].iter().enumerate() {
                let marker = if index == app.pronoun_selected {
                    ">"
                } else {
                    " "
                };
                lines.push(format!("  {marker} {choice}"));
            }
            lines.push("[Up/Down] choose pronouns".to_owned());
            lines.push(String::new());
            let age_marker = if app.identity_field == crate::app::IdentityField::Age {
                ">"
            } else {
                " "
            };
            lines.push(format!(
                "{age_marker} Age: {}",
                draft
                    .age_years
                    .map_or_else(|| "optional".into(), |age| age.to_string())
            ));
            lines.push(
                "Type directly. Tab switches fields. F2 edits age. Enter continues.".to_owned(),
            );
        }
        CreationStage::Review => {
            lines.extend([
                format!("Name: {} ({})", draft.name, draft.pronouns),
                format!(
                    "Background: {}",
                    draft
                        .background
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Traits: {}",
                    draft
                        .traits
                        .iter()
                        .map(|id| creation_summary(app, id))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                format!(
                    "Casting: {}; study: {}",
                    draft.casting_style.map_or("missing", casting_style_title),
                    draft
                        .study_interest
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Affiliation: {}",
                    draft
                        .affiliation
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Equipment: {}; companion: {}",
                    draft
                        .equipment_package
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id)),
                    draft
                        .companion
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Wand: {}",
                    draft
                        .wand
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                String::new(),
                "Press Enter to confirm this character.".to_owned(),
            ]);
        }
        CreationStage::AbilityScores => {
            lines.extend([
                "Final step: choose how your abilities are made.".to_owned(),
                "Digital Roll uses six runtime-random 4d6-drop-lowest rolls.".to_owned(),
                "Point Buy gives you 27 points across scores from 8 to 15.".to_owned(),
                "Use Up/Down to choose a row and Left/Right to edit.".to_owned(),
            ]);
        }
        _ => {
            lines.push("Use up/down to choose. Enter selects. i opens details.".to_owned());
            if app.creation.stage == CreationStage::CompanionShop {
                lines.push(
                    "Inspect a companion with Enter; press Enter again to adopt it.".to_owned(),
                );
            }
            if app.creation.stage == CreationStage::WandShop {
                lines.push(
                    "The trial candidates are recorded the first time this shop opens.".to_owned(),
                );
            }
        }
    }
    if let Some(message) = &app.creation_message {
        lines.extend([String::new(), message.to_owned()]);
    }
    lines.join("\n")
}
