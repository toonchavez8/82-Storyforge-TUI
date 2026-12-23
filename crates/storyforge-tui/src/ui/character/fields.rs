//! Map configured sheet fields to their display panels and lines.

use super::super::{
    CharacterAggregate, DerivedCharacter, GameState, ProficiencyDomain, SheetFieldDefinition,
    SheetFieldKind,
};
use super::{
    character_inventory_lines, content_title, format_rule_value, proficiency_title, resolve_source,
    wallet_amount,
};

#[derive(Clone, Copy)]
pub(in crate::ui) enum SheetPanel {
    Equipment,
    Traits,
    Languages,
    Background,
    SchoolLife,
}

pub(in crate::ui) fn field_belongs_to_panel(
    field: &SheetFieldDefinition,
    panel: SheetPanel,
) -> bool {
    if field.kind == SheetFieldKind::Languages {
        return matches!(panel, SheetPanel::Languages);
    }
    if matches!(
        field.kind,
        SheetFieldKind::Abilities
            | SheetFieldKind::SavingThrows
            | SheetFieldKind::Skills
            | SheetFieldKind::ToolProficiencies
    ) {
        return false;
    }
    let is_health = field.kind == SheetFieldKind::Resource
        && (field.source.ends_with("hit_points") || field.source.ends_with("hp"));
    if is_health {
        return false;
    }
    match panel {
        SheetPanel::Equipment => {
            matches!(field.kind, SheetFieldKind::Wand | SheetFieldKind::Inventory)
        }
        SheetPanel::Traits => field.kind == SheetFieldKind::Features,
        SheetPanel::Languages => field.kind == SheetFieldKind::Languages,
        SheetPanel::Background => {
            field.source.ends_with("background") || field.id.as_str().ends_with("background")
        }
        SheetPanel::SchoolLife => {
            !field_belongs_to_panel(field, SheetPanel::Equipment)
                && !field_belongs_to_panel(field, SheetPanel::Traits)
                && !field_belongs_to_panel(field, SheetPanel::Background)
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "generic sheet field rendering keeps field-kind behavior auditable"
)]
pub(in crate::ui) fn dynamic_field_lines(
    field: &SheetFieldDefinition,
    character: &CharacterAggregate,
    derived: &DerivedCharacter,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> Vec<String> {
    if field.source == "knowledge.north_and_daylight" && derived.direction_knowledge.is_none() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    match field.kind {
        SheetFieldKind::Abilities => {
            lines.push(format!("{}:", field.label));
            for ability in &catalog.abilities {
                let score = derived
                    .ability_scores
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                let modifier = derived
                    .ability_modifiers
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                lines.push(format!(
                    "  {} {:>2} ({modifier:+})",
                    ability.abbreviation, score
                ));
            }
        }
        SheetFieldKind::SavingThrows => {
            lines.push(format!("{}:", field.label));
            for ability in &catalog.abilities {
                let modifier = derived
                    .saving_throw_modifiers
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                let checked = character
                    .proficiencies
                    .get(&ProficiencyDomain::SavingThrow)
                    .is_some_and(|values| values.contains(&ability.id));
                lines.push(format!(
                    "  [{}] {} {modifier:+}",
                    if checked { "x" } else { " " },
                    ability.title
                ));
            }
        }
        SheetFieldKind::Skills => {
            lines.push(format!("{}:", field.label));
            for skill in &catalog.skills {
                let modifier = derived.skill_modifiers.get(&skill.id).copied().unwrap_or(0);
                let checked = character
                    .proficiencies
                    .get(&ProficiencyDomain::Skill)
                    .is_some_and(|values| values.contains(&skill.id));
                lines.push(format!(
                    "  [{}] {} {modifier:+}",
                    if checked { "x" } else { " " },
                    skill.title
                ));
            }
        }
        SheetFieldKind::ToolProficiencies => {
            lines.push(format!("{}:", field.label));
            let tools = character
                .proficiencies
                .get(&ProficiencyDomain::Tool)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if tools.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(tools.into_iter().map(|tool| {
                    format!(
                        "  - {}",
                        proficiency_title(ProficiencyDomain::Tool, tool, catalog)
                    )
                }));
            }
        }
        SheetFieldKind::Languages => {
            lines.push(format!("{}:", field.label));
            let languages = character
                .proficiencies
                .get(&ProficiencyDomain::Language)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if languages.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(languages.into_iter().map(|language| {
                    format!(
                        "  - {}",
                        proficiency_title(ProficiencyDomain::Language, language, catalog)
                    )
                }));
            }
        }
        SheetFieldKind::Resource => {
            let value = field.source.strip_prefix("resources.").and_then(|value| {
                character
                    .resources
                    .iter()
                    .find(|(id, _)| id.as_str() == value || id.as_str().ends_with(value))
                    .map(|(id, _)| id)
                    .and_then(|id| {
                        character
                            .resources
                            .get(id)
                            .or_else(|| derived.resources.get(id))
                    })
                    .or_else(|| {
                        derived
                            .resources
                            .iter()
                            .find(|(id, _)| id.as_str() == value || id.as_str().ends_with(value))
                            .map(|(_, resource)| resource)
                    })
            });
            lines.push(format!(
                "{}: {}",
                field.label,
                value.map_or_else(
                    || "-".to_owned(),
                    |resource| { format!("{}/{}", resource.current, resource.maximum) }
                )
            ));
        }
        SheetFieldKind::Features => {
            let values = if field.source == "progression.classes" {
                character
                    .classes
                    .iter()
                    .map(|class| {
                        format!(
                            "{} {}",
                            content_title(&class.class_id, catalog),
                            class.level
                        )
                    })
                    .collect::<Vec<_>>()
            } else {
                character
                    .features
                    .iter()
                    .map(|feature| {
                        catalog
                            .features
                            .iter()
                            .find(|definition| &definition.id == feature)
                            .map_or_else(
                                || content_title(feature, catalog),
                                |definition| {
                                    format!("{} - {}", definition.title, definition.description)
                                },
                            )
                    })
                    .collect::<Vec<_>>()
            };
            lines.push(format!("{}:", field.label));
            if values.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(values.into_iter().map(|value| format!("  - {value}")));
            }
        }
        SheetFieldKind::Wand => {
            let value = resolve_source(&field.source, character, derived, catalog, state);
            let details = character
                .selections
                .iter()
                .flat_map(|(category, options)| {
                    options.iter().filter_map(|option_id| {
                        catalog.options.iter().find(|option| {
                            &option.id == option_id && category.as_str().ends_with("wand")
                        })
                    })
                })
                .flat_map(|option| {
                    option
                        .values
                        .iter()
                        .map(|(key, value)| format!("{key}: {}", format_rule_value(value)))
                })
                .collect::<Vec<_>>();
            lines.push(format!(
                "{}: {}{}",
                field.label,
                value,
                if details.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", details.join(", "))
                }
            ));
        }
        SheetFieldKind::Text
        | SheetFieldKind::Number
        | SheetFieldKind::Familiar
        | SheetFieldKind::Schedule => {
            let value = resolve_source(&field.source, character, derived, catalog, state);
            lines.push(format!("{}: {}", field.label, value));
        }
        SheetFieldKind::Inventory => {
            lines.push(format!("{}:", field.label));
            lines.push(format!("  Wallet: {}", wallet_amount(state.money)));
            lines.extend(character_inventory_lines(character, state, catalog));
        }
        SheetFieldKind::Spellcasting => {
            let ability = character
                .spellcasting
                .casting_ability
                .as_ref()
                .map_or_else(|| "-".to_owned(), ToString::to_string);
            lines.push(format!("{}: {}", field.label, ability));
        }
    }
    lines
}
