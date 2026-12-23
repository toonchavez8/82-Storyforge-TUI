//! Checks recipe references and their inventory requirements.

use super::super::super::{Diagnostic, LoadedCampaign, Severity};
use std::collections::BTreeSet;
use storyforge_core::RecipeDefinition;

pub(super) fn validate_deconstruction(
    campaign: &LoadedCampaign,
    recipe: &RecipeDefinition,
    deconstruction_items: &mut BTreeSet<storyforge_core::ContentId>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let recipe_path = Some(campaign.root.join("recipes.ron"));
    if let Some(profile) = &recipe.deconstruction {
        if let Some(output) = recipe.standard.first()
            && !deconstruction_items.insert(output.definition.clone())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.duplicate-deconstruction-item",
                message: format!("multiple recipes analyze item `{}`", output.definition),
                path: recipe_path.clone(),
            });
        }
        let valid_spell = campaign.ruleset.catalog.spells.iter().any(|spell| {
            spell.id == profile.spell
                && spell.level > 0
                && spell.effects.is_empty()
                && spell.upcast.is_empty()
                && spell.cantrip_scaling.is_empty()
        });
        if !valid_spell {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.invalid-deconstruction-spell",
                message: format!("recipe `{}` requires a defined leveled analysis spell without other effects: `{}`", recipe.id, profile.spell),
                path: recipe_path.clone(),
            });
        }
        let ability_id = match profile.ability {
            storyforge_core::Ability::Strength => "core.ability.strength",
            storyforge_core::Ability::Dexterity => "core.ability.dexterity",
            storyforge_core::Ability::Constitution => "core.ability.constitution",
            storyforge_core::Ability::Intelligence => "core.ability.intelligence",
            storyforge_core::Ability::Wisdom => "core.ability.wisdom",
            storyforge_core::Ability::Charisma => "core.ability.charisma",
        };
        if !campaign
            .ruleset
            .catalog
            .skills
            .iter()
            .any(|skill| skill.id == profile.skill && skill.ability.as_str() == ability_id)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.invalid-deconstruction-skill",
                message: format!(
                    "recipe `{}` requires skill `{}` using `{ability_id}`",
                    recipe.id, profile.skill
                ),
                path: recipe_path,
            });
        }
    }
}

pub(super) fn validate_checks(
    campaign: &LoadedCampaign,
    recipe: &RecipeDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let recipe_path = Some(campaign.root.join("recipes.ron"));
    if let Some(check) = &recipe.check
        && let Some(skill_id) = &check.skill
    {
        if let Some(skill) = campaign
            .ruleset
            .catalog
            .skills
            .iter()
            .find(|skill| &skill.id == skill_id)
        {
            let ability_id = match check.ability {
                storyforge_core::Ability::Strength => "core.ability.strength",
                storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                storyforge_core::Ability::Constitution => "core.ability.constitution",
                storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                storyforge_core::Ability::Charisma => "core.ability.charisma",
            };
            if skill.ability.as_str() != ability_id {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.skill-ability-mismatch",
                    message: format!(
                        "recipe `{}` check skill `{skill_id}` does not use `{ability_id}`",
                        recipe.id
                    ),
                    path: recipe_path.clone(),
                });
            }
        } else {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.missing-skill",
                message: format!(
                    "recipe `{}` uses missing check skill `{skill_id}`",
                    recipe.id
                ),
                path: recipe_path.clone(),
            });
        }
    }
    if let Some(profile) = &recipe.ingredient_quality {
        if !campaign
            .ruleset
            .catalog
            .skills
            .iter()
            .any(|skill| skill.id == profile.skill_proficiency)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.missing-quality-skill",
                message: format!(
                    "recipe `{}` uses missing quality skill `{}`",
                    recipe.id, profile.skill_proficiency
                ),
                path: recipe_path.clone(),
            });
        }
        match campaign
            .ruleset
            .catalog
            .items
            .iter()
            .find(|item| item.id == profile.tool_proficiency)
        {
            Some(tool) if tool.kind == storyforge_core::ItemKind::Tool => {}
            Some(_) => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.invalid-quality-tool-kind",
                message: format!(
                    "recipe `{}` quality proficiency `{}` is not a tool",
                    recipe.id, profile.tool_proficiency
                ),
                path: recipe_path,
            }),
            None => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.missing-quality-tool",
                message: format!(
                    "recipe `{}` uses missing quality tool `{}`",
                    recipe.id, profile.tool_proficiency
                ),
                path: recipe_path,
            }),
        }
    }
}

pub(super) fn validate_requirements(
    campaign: &LoadedCampaign,
    recipe: &RecipeDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let recipe_path = Some(campaign.root.join("recipes.ron"));
    if let Some(location) = &recipe.required_location
        && !campaign
            .world
            .locations
            .iter()
            .any(|candidate| &candidate.id == location)
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "recipe.missing-location",
            message: format!(
                "recipe `{}` requires missing location `{location}`",
                recipe.id
            ),
            path: recipe_path.clone(),
        });
    }
    if let Some(tool_id) = &recipe.required_tool {
        if let Some(tool) = campaign
            .ruleset
            .catalog
            .items
            .iter()
            .find(|item| &item.id == tool_id)
        {
            if tool.kind != storyforge_core::ItemKind::Tool {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.invalid-tool-kind",
                    message: format!("recipe `{}` tool `{tool_id}` is not a tool", recipe.id),
                    path: recipe_path.clone(),
                });
            }
            match tool.inventory.as_ref() {
                Some(profile) if profile.stack_limit.is_none() => {}
                Some(_) => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.tool-not-unique",
                    message: format!(
                        "recipe `{}` tool `{tool_id}` must be a unique item",
                        recipe.id
                    ),
                    path: recipe_path,
                }),
                None => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.tool-without-inventory-profile",
                    message: format!(
                        "recipe `{}` tool `{tool_id}` has no inventory profile",
                        recipe.id
                    ),
                    path: recipe_path,
                }),
            }
        } else {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.missing-tool",
                message: format!("recipe `{}` requires missing tool `{tool_id}`", recipe.id),
                path: recipe_path,
            });
        }
    }
}
