use std::collections::{BTreeMap, BTreeSet};

use storyforge_core::{
    AtomicEffect, CombatTarget, DuelHostileSpellAction, ProficiencyDomain, QuestCondition,
    SceneCondition, SceneEffect, SpellDefinition, SpellEffect,
};

use crate::{
    CreationShopKind, Diagnostic, LoadedCampaign, Severity, schema_version, validate_ruleset,
};

fn campaign_condition_error(
    campaign: &LoadedCampaign,
    condition: &storyforge_core::CampaignCondition,
) -> Option<String> {
    use storyforge_core::CampaignCondition;
    match condition {
        CampaignCondition::QuestState { quest, .. }
            if !campaign
                .quests
                .quests
                .iter()
                .any(|entry| entry.id == *quest) =>
        {
            Some(format!("unknown quest `{quest}`"))
        }
        CampaignCondition::CompanionStatus { actor, .. }
            if !campaign
                .companions
                .definitions
                .iter()
                .any(|entry| entry.actor == *actor) =>
        {
            Some(format!("unknown companion `{actor}`"))
        }
        CampaignCondition::ConversationStarted(id)
            if !campaign
                .companions
                .conversations
                .iter()
                .any(|entry| entry.id == *id) =>
        {
            Some(format!("unknown companion conversation `{id}`"))
        }
        _ => None,
    }
}

fn validate_campaign_progression(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    let Some(definition) = &campaign.progression else {
        return Vec::new();
    };
    let path = Some(campaign.root.join("arcs.ron"));
    let mut diagnostics = Vec::new();
    let mut report = |message: String| {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "campaign.invalid-progression",
            message,
            path: path.clone(),
        });
    };
    if let Err(reason) = storyforge_core::CampaignRules::new(definition.clone()) {
        report(reason);
    }
    if definition
        .arcs
        .first()
        .is_none_or(|arc| arc.id.as_str() != campaign.manifest.starting_arc)
    {
        report("the first arc must match the manifest's starting arc".into());
    }
    let mut unlocked = BTreeSet::new();
    for arc in &definition.arcs {
        unlocked.extend(arc.location_packs.iter());
        for scene in std::iter::once(&arc.entry_scene).chain(&arc.safe_scenes) {
            if campaign.scene(scene).is_none() {
                report(format!(
                    "arc `{}` references unknown scene `{scene}`",
                    arc.id
                ));
            }
            if let Some(pack) = definition
                .location_packs
                .iter()
                .find(|pack| pack.scenes.contains(scene))
                && !unlocked.contains(&pack.id)
            {
                report(format!("arc `{}` requires locked scene `{scene}`", arc.id));
            }
        }
        for condition in arc.enter_when.iter().chain(&arc.complete_when).chain(
            arc.faction_variants
                .iter()
                .flat_map(|variant| &variant.when),
        ) {
            if let Some(error) = campaign_condition_error(campaign, condition) {
                report(format!("arc `{}`: {error}", arc.id));
            }
        }
        for error in arc_faction_errors(campaign, arc) {
            report(error);
        }
    }
    for pack in &definition.location_packs {
        for scene in &pack.scenes {
            if campaign.scene(scene).is_none() {
                report(format!(
                    "pack `{}` references unknown scene `{scene}`",
                    pack.id
                ));
            }
        }
        for location in &pack.locations {
            if !campaign
                .world
                .locations
                .iter()
                .any(|entry| entry.id == *location)
            {
                report(format!(
                    "pack `{}` references unknown location `{location}`",
                    pack.id
                ));
            }
        }
    }
    for decision in &definition.decisions {
        if campaign.scene(&decision.scene).is_none() {
            report(format!(
                "decision `{}` references unknown scene `{}`",
                decision.id, decision.scene
            ));
        }
    }
    for ending in &definition.endings {
        for error in ending_reference_errors(campaign, ending) {
            report(error);
        }
    }
    diagnostics
}

fn arc_faction_errors(
    campaign: &LoadedCampaign,
    arc: &storyforge_core::CampaignArc,
) -> Vec<String> {
    arc.faction_variants
        .iter()
        .filter(|variant| {
            !campaign.factions.factions.iter().any(|faction| {
                faction.id == variant.faction
                    && faction
                        .groups
                        .iter()
                        .any(|group| group.id == variant.leader)
            })
        })
        .map(|variant| {
            format!(
                "arc `{}` references unknown faction leadership `{} / {}`",
                arc.id, variant.faction, variant.leader
            )
        })
        .collect()
}

fn ending_reference_errors(
    campaign: &LoadedCampaign,
    ending: &storyforge_core::EndingDefinition,
) -> Vec<String> {
    let mut errors = Vec::new();
    for scene in [&ending.scene, &ending.final_scene] {
        if campaign.scene(scene).is_none() {
            errors.push(format!(
                "ending `{}` references unknown scene `{scene}`",
                ending.id
            ));
        }
    }
    for entry in &ending.companion_epilogues {
        if !campaign
            .companions
            .definitions
            .iter()
            .any(|companion| companion.actor == entry.actor)
        {
            errors.push(format!(
                "ending `{}` references unknown companion `{}`",
                ending.id, entry.actor
            ));
        }
    }
    for entry in &ending.faction_epilogues {
        if !campaign
            .factions
            .factions
            .iter()
            .any(|faction| faction.id == entry.faction)
        {
            errors.push(format!(
                "ending `{}` references unknown faction `{}`",
                ending.id, entry.faction
            ));
        }
    }
    for condition in &ending.eligible_when {
        if let Some(error) = campaign_condition_error(campaign, condition) {
            errors.push(format!("ending `{}`: {error}", ending.id));
        }
    }
    errors
}

fn validate_tactical_retrievals(
    campaign: &LoadedCampaign,
    duel: &storyforge_core::DuelSetup,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(tactics) = duel
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref())
    else {
        return;
    };
    for objective in &tactics.objectives {
        if let storyforge_core::CombatObjectiveKind::RetrieveItem { item, .. } = &objective.kind
            && !campaign.ruleset.catalog.items.iter().any(|definition| {
                definition.id == *item
                    && definition
                        .inventory
                        .as_ref()
                        .is_some_and(|rules| rules.stack_limit.is_some())
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-retrieval-item",
                message: format!(
                    "objective `{}` in encounter `{}` requires a stackable inventory item `{item}`",
                    objective.id, duel.encounter_id
                ),
                path: None,
            });
        }
    }
}

/// Validates a fully loaded campaign and returns every issue that was found.
///
/// Validation intentionally collects all problems instead of stopping at the
/// first one. This gives campaign authors a complete report so they can fix
/// multiple issues in a single iteration.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "campaign validation keeps related content diagnostics together"
)]
pub fn validate_campaign(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    diagnostics.extend(validate_ruleset(&campaign.ruleset));
    diagnostics.extend(crate::living_validation::validate(campaign));
    diagnostics.extend(validate_campaign_progression(campaign));
    crate::residence_validation::validate(campaign, &mut diagnostics);
    if campaign.manifest.rules_profile != campaign.ruleset.manifest.id {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.ruleset-id-mismatch",
            message: format!(
                "campaign selects ruleset `{}` but loaded `{}`",
                campaign.manifest.rules_profile, campaign.ruleset.manifest.id
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    // Ensure the campaign was authored against a schema version
    // that this engine understands.
    if campaign.manifest.schema_version != schema_version() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.unsupported-schema",
            message: format!(
                "schema version {} is not supported",
                campaign.manifest.schema_version
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    // Count how many times each scene ID appears so duplicate
    // identifiers can be reported later.
    let mut scene_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut content_tags = BTreeSet::new();
    for tag in &campaign.manifest.content_tags {
        if !content_tags.insert(&tag.id)
            || tag.title.trim().is_empty()
            || tag.description.trim().is_empty()
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "content.invalid-tag",
                message: format!(
                    "content tag `{}` must have a unique ID, title, and description",
                    tag.id
                ),
                path: Some(campaign.root.join("campaign.toml")),
            });
        }
    }
    for scene in &campaign.scenes {
        *scene_counts.entry(scene.id.as_str()).or_default() += 1;
        if let Some(art) = &scene.art
            && !campaign.art.contains_key(art)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.unknown-art",
                message: format!("scene `{}` references unknown art `{art}`", scene.id),
                path: None,
            });
        }
        for tag in &scene.content_tags {
            if !content_tags.contains(tag) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.unknown-content-tag",
                    message: format!(
                        "scene `{}` references unknown content tag `{tag}`",
                        scene.id
                    ),
                    path: None,
                });
            }
        }
        if scene
            .reduced_body
            .as_ref()
            .is_some_and(|body| body.iter().all(|line| line.trim().is_empty()))
            || scene.skip_choice.as_ref().is_some_and(|id| {
                !scene.choices.iter().any(|choice| {
                    choice.id == *id
                        && !choice.hidden
                        && !choice.disabled
                        && choice.condition.is_none()
                        && choice.target.is_some()
                })
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-content-alternate",
                message: format!(
                    "scene `{}` needs nonempty reduced prose and an unconditional skip destination",
                    scene.id
                ),
                path: None,
            });
        }
    }

    // Every scene ID should be unique.
    for (id, count) in &scene_counts {
        if *count > 1 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.duplicate-id",
                message: format!("scene ID `{id}` appears {count} times"),
                path: None,
            });
        }
    }

    // Build a lookup set to make existence checks inexpensive.
    let scene_ids = scene_counts.keys().copied().collect::<BTreeSet<_>>();
    validate_quests(campaign, &scene_ids, &mut diagnostics);
    validate_school(campaign, &scene_ids, &mut diagnostics);
    validate_puzzles(campaign, &mut diagnostics);
    validate_exams(campaign, &mut diagnostics);
    validate_relationships(campaign, &scene_ids, &mut diagnostics);
    validate_factions(campaign, &scene_ids, &mut diagnostics);
    diagnostics.extend(crate::region_validation::validate(campaign));
    validate_companions(campaign, &scene_ids, &mut diagnostics);
    validate_companion_world(campaign, &scene_ids, &mut diagnostics);
    validate_secrets(campaign, &scene_ids, &mut diagnostics);

    // Loot definitions are optional, but every declared source must resolve
    // to real scenes, tables, and inventory-configured item definitions.
    let loot_path = Some(campaign.root.join("loot.ron"));
    let mut loot_table_ids = BTreeSet::new();
    for table in &campaign.loot.tables {
        if !loot_table_ids.insert(table.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.duplicate-table-id",
                message: format!("loot table ID `{}` appears more than once", table.id),
                path: loot_path.clone(),
            });
        }
        if let Err(error) = table.validate() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.invalid-table",
                message: error.to_string(),
                path: loot_path.clone(),
            });
        }
        for entry in &table.entries {
            for reward in &entry.rewards {
                let (item, expects_stack) = match reward {
                    storyforge_core::LootReward::Stack { item, .. } => (item, true),
                    storyforge_core::LootReward::Unique { item, .. } => (item, false),
                    storyforge_core::LootReward::Currency { .. } => continue,
                };
                let Some(definition) = campaign
                    .ruleset
                    .catalog
                    .items
                    .iter()
                    .find(|definition| &definition.id == item)
                else {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.missing-item",
                        message: format!(
                            "loot entry `{}` references missing item `{item}`",
                            entry.id
                        ),
                        path: loot_path.clone(),
                    });
                    continue;
                };
                let Some(inventory) = &definition.inventory else {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.item-without-inventory-profile",
                        message: format!("loot reward item `{item}` has no inventory profile"),
                        path: loot_path.clone(),
                    });
                    continue;
                };
                let configured_as_stack = inventory.stack_limit.is_some();
                if expects_stack != configured_as_stack {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.reward-kind-mismatch",
                        message: format!(
                            "loot entry `{}` uses the wrong reward kind for item `{item}`",
                            entry.id
                        ),
                        path: loot_path.clone(),
                    });
                }
            }
        }
    }

    let mut loot_container_ids = BTreeSet::new();
    for container in &campaign.loot.containers {
        if !loot_container_ids.insert(container.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.duplicate-container-id",
                message: format!(
                    "loot container ID `{}` appears more than once",
                    container.id
                ),
                path: loot_path.clone(),
            });
        }
        if !scene_ids.contains(container.scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.missing-scene",
                message: format!(
                    "loot container `{}` targets missing scene `{}`",
                    container.id, container.scene
                ),
                path: loot_path.clone(),
            });
        }
        if !loot_table_ids.contains(container.table.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.missing-table",
                message: format!(
                    "loot container `{}` references missing table `{}`",
                    container.id, container.table
                ),
                path: loot_path.clone(),
            });
        }
    }

    // Runtime shop records reference world locations and inventory-backed
    // ruleset items. Creation markets above remain a separate choice flow.
    let shop_path = Some(campaign.root.join("shops.ron"));
    let mut runtime_shop_ids = BTreeSet::new();
    for shop in &campaign.shops.shops {
        if !runtime_shop_ids.insert(shop.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.duplicate-id",
                message: format!("runtime shop ID `{}` appears more than once", shop.id),
                path: shop_path.clone(),
            });
        }
        if shop.title.trim().is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.empty-title",
                message: format!("runtime shop `{}` has an empty title", shop.id),
                path: shop_path.clone(),
            });
        }
        if !campaign
            .world
            .locations
            .iter()
            .any(|location| location.id == shop.location)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.missing-location",
                message: format!(
                    "runtime shop `{}` references missing location `{}`",
                    shop.id, shop.location
                ),
                path: shop_path.clone(),
            });
        }

        let mut products = BTreeSet::new();
        for product in &shop.products {
            if let Some(option) = &product.required_option
                && !campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .any(|entry| &entry.id == option)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.missing-required-option",
                    message: format!(
                        "runtime shop `{}` product `{}` references missing option `{option}`",
                        shop.id, product.item
                    ),
                    path: shop_path.clone(),
                });
            }
            if !products.insert(product.item.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.duplicate-product",
                    message: format!(
                        "runtime shop `{}` repeats product `{}`",
                        shop.id, product.item
                    ),
                    path: shop_path.clone(),
                });
            }
            let Some(item) = campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == product.item)
            else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.missing-item",
                    message: format!(
                        "runtime shop `{}` sells missing item `{}`",
                        shop.id, product.item
                    ),
                    path: shop_path.clone(),
                });
                continue;
            };
            if item.inventory.is_none() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.item-without-inventory-profile",
                    message: format!(
                        "runtime shop product `{}` has no inventory profile",
                        product.item
                    ),
                    path: shop_path.clone(),
                });
            }
            if product.modifiers.apply(product.base_unit_price).is_err()
                || product.buyback.is_some_and(|buyback| {
                    buyback.modifiers.apply(buyback.base_unit_price).is_err()
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.invalid-price",
                    message: format!(
                        "runtime shop `{}` has a price that overflows for `{}`",
                        shop.id, product.item
                    ),
                    path: shop_path.clone(),
                });
            }
        }
    }
    // Recipes consume stackable items and create unique item instances. The
    // core owns structural recipe rules; the content crate owns references.
    let recipe_path = Some(campaign.root.join("recipes.ron"));
    let mut recipe_ids = BTreeSet::new();
    let mut deconstruction_items = BTreeSet::new();
    for recipe in &campaign.recipes.recipes {
        if !recipe_ids.insert(recipe.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.duplicate-id",
                message: format!("recipe ID `{}` appears more than once", recipe.id),
                path: recipe_path.clone(),
            });
        }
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
                    path: recipe_path.clone(),
                });
            }
        }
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
                    path: recipe_path.clone(),
                }),
                None => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.missing-quality-tool",
                    message: format!(
                        "recipe `{}` uses missing quality tool `{}`",
                        recipe.id, profile.tool_proficiency
                    ),
                    path: recipe_path.clone(),
                }),
            }
        }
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
                        path: recipe_path.clone(),
                    }),
                    None => diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "recipe.tool-without-inventory-profile",
                        message: format!(
                            "recipe `{}` tool `{tool_id}` has no inventory profile",
                            recipe.id
                        ),
                        path: recipe_path.clone(),
                    }),
                }
            } else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.missing-tool",
                    message: format!("recipe `{}` requires missing tool `{tool_id}`", recipe.id),
                    path: recipe_path.clone(),
                });
            }
        }
        let mut one_recipe = storyforge_core::CraftingRules::new();
        if let Err(error) = one_recipe.add_recipe(recipe.clone()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.invalid",
                message: error.to_string(),
                path: recipe_path.clone(),
            });
        }

        for ingredient in &recipe.ingredients {
            let Some(item) = campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == ingredient.item)
            else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.missing-item",
                    message: format!(
                        "recipe `{}` references missing ingredient `{}`",
                        recipe.id, ingredient.item
                    ),
                    path: recipe_path.clone(),
                });
                continue;
            };
            match item.inventory.as_ref() {
                Some(profile) if profile.stack_limit.is_some() => {}
                Some(_) => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.ingredient-not-stackable",
                    message: format!(
                        "recipe `{}` ingredient `{}` must be stackable",
                        recipe.id, ingredient.item
                    ),
                    path: recipe_path.clone(),
                }),
                None => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.item-without-inventory-profile",
                    message: format!(
                        "recipe `{}` ingredient `{}` has no inventory profile",
                        recipe.id, ingredient.item
                    ),
                    path: recipe_path.clone(),
                }),
            }
        }
        for output in recipe
            .flawed
            .iter()
            .chain(&recipe.standard)
            .chain(&recipe.exceptional)
        {
            let Some(item) = campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == output.definition)
            else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.missing-item",
                    message: format!(
                        "recipe `{}` references missing output `{}`",
                        recipe.id, output.definition
                    ),
                    path: recipe_path.clone(),
                });
                continue;
            };
            match item.inventory.as_ref() {
                Some(profile) if profile.stack_limit.is_none() => {}
                Some(_) => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.output-not-unique",
                    message: format!(
                        "recipe `{}` output `{}` must use unique item instances",
                        recipe.id, output.definition
                    ),
                    path: recipe_path.clone(),
                }),
                None => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.item-without-inventory-profile",
                    message: format!(
                        "recipe `{}` output `{}` has no inventory profile",
                        recipe.id, output.definition
                    ),
                    path: recipe_path.clone(),
                }),
            }
        }
    }

    // Creation markets must point at real arrival scenes and only sell IDs
    // from the catalog section that matches the shop kind.
    let creation_ids = [
        (
            CreationShopKind::Equipment,
            campaign
                .creation
                .equipment_packages
                .iter()
                .map(|option| option.id.as_str())
                .collect::<BTreeSet<_>>(),
        ),
        (
            CreationShopKind::Companion,
            campaign
                .creation
                .companions
                .iter()
                .map(|option| option.id.as_str())
                .chain(
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .filter(|category| {
                            category.kind == storyforge_core::CharacterChoiceKind::Familiar
                        })
                        .flat_map(|category| {
                            category
                                .options
                                .iter()
                                .map(storyforge_core::ContentId::as_str)
                        }),
                )
                .collect::<BTreeSet<_>>(),
        ),
        (
            CreationShopKind::Wand,
            campaign
                .creation
                .wands
                .iter()
                .map(|option| option.id.as_str())
                .chain(
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .filter(|category| {
                            category.kind == storyforge_core::CharacterChoiceKind::Wand
                        })
                        .flat_map(|category| {
                            category
                                .options
                                .iter()
                                .map(storyforge_core::ContentId::as_str)
                        }),
                )
                .collect::<BTreeSet<_>>(),
        ),
    ];

    for market in &campaign.markets {
        if !scene_ids.contains(market.arrival_scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "market.missing-arrival-scene",
                message: format!(
                    "market `{}` targets missing arrival scene `{}`",
                    market.id, market.arrival_scene
                ),
                path: None,
            });
        }

        let mut shop_ids = BTreeSet::new();
        for shop in &market.shops {
            if !shop_ids.insert(shop.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "market.duplicate-shop-id",
                    message: format!("market `{}` repeats shop ID `{}`", market.id, shop.id),
                    path: None,
                });
            }

            if let Some((_, valid_ids)) = creation_ids.iter().find(|(kind, _)| *kind == shop.kind) {
                for item in &shop.inventory {
                    if !valid_ids.contains(item.as_str()) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "market.unknown-inventory-id",
                            message: format!(
                                "shop `{}` sells `{}` outside its catalog section",
                                shop.id, item
                            ),
                            path: None,
                        });
                    }
                }
            }
        }
    }

    // The manifest's entry scene must point to a real scene.
    if !scene_ids.contains(campaign.manifest.entry_scene.as_str()) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.missing-entry-scene",
            message: format!(
                "entry scene `{}` does not exist",
                campaign.manifest.entry_scene
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    let location_ids = campaign
        .world
        .locations
        .iter()
        .map(|location| location.id.as_str())
        .collect::<BTreeSet<_>>();
    if let Some(starting_location) = &campaign.world.starting_location
        && !location_ids.contains(starting_location.as_str())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "world.missing-starting-location",
            message: format!("world starting location `{starting_location}` does not exist"),
            path: None,
        });
    }
    if let Some(cycle) = campaign.world.lunar_cycle
        && (!cycle.is_valid() || campaign.world.starting_location.is_none())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "world.invalid-lunar-cycle",
            message: "a lunar cycle requires a world clock, a positive cycle, a valid full-moon day, and sunrise before sunset".to_owned(),
            path: None,
        });
    }
    for route in &campaign.world.routes {
        if route.distance == 0 || route.event_slots.len() > route.distance as usize {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "world.invalid-route-distance",
                message: format!("route `{}` has invalid distance or event slots", route.id),
                path: None,
            });
        }
        for (label, location) in [("origin", &route.from), ("destination", &route.to)] {
            if !location_ids.contains(location.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "world.missing-route-location",
                    message: format!(
                        "route `{}` has missing {label} location `{location}`",
                        route.id
                    ),
                    path: None,
                });
            }
        }
        for events in &route.event_slots {
            for event in events {
                if let Some(target) = &event.target_scene
                    && !scene_ids.contains(target.as_str())
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "world.missing-event-scene",
                        message: format!(
                            "travel event `{}` targets missing scene `{target}`",
                            event.id
                        ),
                        path: None,
                    });
                }
            }
        }
    }
    for hook in &campaign.world.schedules {
        if let Some(target) = &hook.target_scene
            && !scene_ids.contains(target.as_str())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "world.missing-schedule-scene",
                message: format!(
                    "schedule hook `{}` targets missing scene `{target}`",
                    hook.id
                ),
                path: None,
            });
        }
    }

    let mut track_definitions = BTreeMap::new();
    for effect in campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .flat_map(|choice| &choice.effects)
    {
        if let SceneEffect::StudyCreatureTracks { tracks, .. } = effect
            && (!tracks.is_valid()
                || track_definitions
                    .insert(tracks.creature.as_str(), tracks.as_ref())
                    .is_some_and(|previous| previous != tracks.as_ref()))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-creature-tracks",
                message: format!("invalid or conflicting tracks for `{}`", tracks.creature),
                path: None,
            });
        }
    }

    // Validate every scene independently.
    for scene in &campaign.scenes {
        validate_magic_sense_scene(campaign, scene, &mut diagnostics);
        validate_visual_observations(campaign, scene, &mut diagnostics);
        for choice in &scene.choices {
            if let [
                SceneEffect::InspectDrasticDisguise {
                    condition, name, ..
                },
            ] = choice.effects.as_slice()
            {
                let valid = !name.is_empty()
                    && name.trim() == name
                    && name.chars().count() <= 80
                    && !name.chars().any(char::is_control)
                    && campaign
                        .ruleset
                        .catalog
                        .conditions
                        .iter()
                        .any(|definition| {
                            definition.id == *condition
                                && definition
                                    .tags
                                    .contains(&storyforge_core::ConditionTag::InspectableDisguise)
                        });
                if !valid
                    || choice.check.is_some()
                    || choice.combat.is_some()
                    || choice.target.is_some()
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.invalid-disguise-inspection",
                        message: format!(
                            "choice `{}` must inspect a valid disguise with a named observer",
                            choice.id
                        ),
                        path: None,
                    });
                }
            } else if choice
                .effects
                .iter()
                .any(|effect| matches!(effect, SceneEffect::InspectDrasticDisguise { .. }))
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.invalid-disguise-inspection",
                    message: format!("choice `{}` must inspect a disguise on its own", choice.id),
                    path: None,
                });
            }
        }
        validate_magical_aging(campaign, scene, &mut diagnostics);
        validate_substance_interactions(campaign, scene, &mut diagnostics);
        // Choice IDs only need to be unique within their own scene.
        let mut choice_ids = BTreeSet::new();

        for choice in &scene.choices {
            if choice.check.as_ref().is_some_and(|check| {
                check.tags.iter().any(|tag| {
                    matches!(
                        tag,
                        storyforge_core::AbilityCheckTag::TrackHuntedCreature
                            | storyforge_core::AbilityCheckTag::RecallHuntedCreature
                    )
                })
            }) && !matches!(choice.condition, Some(SceneCondition::HuntedCreature(_)))
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.unbound-hunted-check",
                    message: format!(
                        "choice `{}` must identify the Hunted creature for its check",
                        choice.id
                    ),
                    path: None,
                });
            }
            if let Some(SceneCondition::HuntedCreature(creature)) = &choice.condition
                && !track_definitions.contains_key(creature.as_str())
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.missing-creature-tracks",
                    message: format!(
                        "choice `{}` references unknown creature tracks `{creature}`",
                        choice.id
                    ),
                    path: None,
                });
            }
            if choice
                .effects
                .iter()
                .any(|effect| matches!(effect, SceneEffect::TrackHuntedCreature { .. }))
            {
                let valid = match choice.effects.as_slice() {
                    [SceneEffect::TrackHuntedCreature { creature, location }] => {
                        location.is_valid()
                            && matches!(&choice.condition, Some(SceneCondition::HuntedCreature(id)) if id == creature)
                            && choice.check.as_ref().is_some_and(|check| {
                                check.ability == storyforge_core::Ability::Wisdom
                                    && check.tags.contains(
                                        &storyforge_core::AbilityCheckTag::TrackHuntedCreature,
                                    )
                            })
                            && choice.combat.is_none()
                    }
                    _ => false,
                };
                if !valid {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.invalid-hunted-tracking",
                        message: format!("choice `{}` must track the same Hunted creature with a valid location and Wisdom tracking check", choice.id),
                        path: None,
                    });
                }
            }
            if choice
                .effects
                .iter()
                .any(|effect| matches!(effect, SceneEffect::StudyCreatureTracks { .. }))
            {
                let has_feature = match &choice.condition {
                    Some(SceneCondition::HasFeature(id)) => {
                        campaign.ruleset.catalog.features.iter().any(|feature| {
                            feature.id == *id
                                && feature.effects.iter().any(|effect| {
                                    matches!(effect, AtomicEffect::StudyCreatureTracks)
                                })
                        })
                    }
                    _ => false,
                };
                if choice.effects.len() != 1
                    || choice.check.is_some()
                    || choice.combat.is_some()
                    || !has_feature
                    || campaign.world.starting_location.is_none()
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.invalid-track-study",
                        message: format!("choice `{}` must offer standalone track study to a feature holder in a world with a clock", choice.id),
                        path: None,
                    });
                }
            }
            if let Some(SceneCondition::ConditionActive(condition)) = &choice.condition
                && !campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .any(|entry| entry.id == *condition)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.missing-condition",
                    message: format!(
                        "choice `{}` in scene `{}` references unknown condition `{condition}`",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
            if let Some(SceneCondition::SpeaksLanguage(language)) = &choice.condition
                && !campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .flat_map(|option| &option.effects)
                    .chain(
                        campaign
                            .ruleset
                            .catalog
                            .features
                            .iter()
                            .flat_map(|feature| &feature.effects),
                    )
                    .any(|effect| {
                        matches!(effect, AtomicEffect::GrantProficiency {
                        domain: ProficiencyDomain::Language, id
                    } if id == language)
                    })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.unknown-language",
                    message: format!(
                        "choice `{}` in scene `{}` requires language `{language}` which no ruleset option or feature grants",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
            if let Some(duel) = &choice.combat
                && !duel.has_valid_movement()
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.invalid-duel-movement",
                    message: format!(
                        "choice `{}` in scene `{}` defines invalid duel movement or separation",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
            if let Some(rest) = choice
                .combat
                .as_ref()
                .and_then(|duel| duel.rest_interruption)
                && (!rest.is_valid()
                    || choice.check.is_some()
                    || !choice.effects.is_empty()
                    || choice.target.is_some())
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.invalid-rest-interruption",
                    message: format!("choice `{}` in scene `{}` must contain only an interrupted rest with 1 to 479 minutes", choice.id, scene.id),
                    path: None,
                });
            }
            if let Some(duel) = &choice.combat {
                validate_tactical_retrievals(campaign, duel, &mut diagnostics);
            }
            if let Some(duel) = &choice.combat
                && !duel.has_valid_battlefield(&campaign.ruleset.catalog)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.invalid-battlefield",
                    message: format!("choice `{}` in scene `{}` has invalid battlefield areas, tactics, or ruleset references", choice.id, scene.id),
                    path: None,
                });
            }
            if let Some(duel) = &choice.combat
                && !duel.has_unique_enemy_damage_resistances()
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.duplicate-duel-damage-resistance",
                    message: format!(
                        "choice `{}` in scene `{}` repeats an enemy damage resistance",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
            if let Some(duel) = &choice.combat
                && !duel.has_unique_enemy_damage_immunities()
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.duplicate-duel-damage-immunity",
                    message: format!(
                        "choice `{}` in scene `{}` repeats an enemy damage immunity",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
            if let Some(duel) = &choice.combat
                && !duel.has_unique_enemy_damage_vulnerabilities()
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.duplicate-duel-damage-vulnerability",
                    message: format!(
                        "choice `{}` in scene `{}` repeats an enemy damage vulnerability",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
            if let Some(duel) = &choice.combat
                && let Some(action) = &duel.enemy_spell_action
            {
                validate_hostile_spell_action(
                    action,
                    HostileSpellActionValidation {
                        enemy_saving_throw_modifiers: &duel.enemy_saving_throw_modifiers,
                        opponent_distance_feet: duel
                            .opponent
                            .map(|opponent| opponent.distance_feet),
                        features: &campaign.ruleset.catalog.features,
                        spells: &campaign.ruleset.catalog.spells,
                        scene_id: &scene.id,
                        choice_id: &choice.id,
                    },
                    &mut diagnostics,
                );
            }
            // Detect duplicate choice IDs.
            if !choice_ids.insert(choice.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.duplicate-choice-id",
                    message: format!("scene `{}` repeats choice ID `{}`", scene.id, choice.id),
                    path: None,
                });
            }

            for effect in &choice.effects {
                if !valid_cipher_effect(effect, &campaign.ruleset.catalog) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.invalid-cipher",
                        message: format!(
                            "choice `{}` in scene `{}` has an invalid cipher effect",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
                if let storyforge_core::SceneEffect::LearnRecipe { recipe } = effect
                    && !recipe_ids.contains(recipe.as_str())
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.missing-recipe",
                        message: format!(
                            "choice `{}` in scene `{}` teaches missing recipe `{recipe}`",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
                if let storyforge_core::SceneEffect::AwardExperience { reward } = effect
                    && !campaign
                        .ruleset
                        .catalog
                        .experience
                        .awards
                        .contains_key(reward)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.missing-experience-award",
                        message: format!(
                            "choice `{}` in scene `{}` grants unknown XP reward `{reward}`",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
            }

            // Every choice in a non-terminal scene should lead somewhere.
            let has_check_target = choice.check.as_ref().is_some_and(|check| {
                check.success_target.is_some() || check.failure_target.is_some()
            });
            let scene_action = choice
                .combat
                .as_ref()
                .is_some_and(|duel| duel.rest_interruption.is_some())
                || matches!(
                    choice.effects.as_slice(),
                    [SceneEffect::ObserveInLight { .. }
                        | SceneEffect::InspectDrasticDisguise { .. }
                        | SceneEffect::MagicalAging { .. }
                        | SceneEffect::InteractWithSubstance { .. }
                        | SceneEffect::InviteToResidence { .. }
                        | SceneEffect::SenseMagic { .. }
                        | SceneEffect::InspectMagic { .. }
                        | SceneEffect::EndMagicSense]
                );
            if !scene.terminal && choice.target.is_none() && !has_check_target && !scene_action {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.choice-missing-target",
                    message: format!(
                        "choice `{}` in scene `{}` has no target",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }

            // If a target is specified, make sure the destination exists.
            if let Some(target) = &choice.target
                && !scene_ids.contains(target.as_str())
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.missing-target",
                    message: format!(
                        "choice `{}` in scene `{}` targets missing scene `{}`",
                        choice.id, scene.id, target
                    ),
                    path: None,
                });
            }

            if let Some(check) = &choice.check {
                if let Some(skill) = &check.skill
                    && !campaign
                        .ruleset
                        .catalog
                        .skills
                        .iter()
                        .any(|definition| &definition.id == skill)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.missing-check-skill",
                        message: format!(
                            "choice `{}` in scene `{}` names unknown check skill `{skill}`",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
                for (branch, target) in [
                    ("success", check.success_target.as_ref()),
                    ("failure", check.failure_target.as_ref()),
                    (
                        "partial stealth",
                        check
                            .stealth
                            .as_ref()
                            .map(|opening| &opening.partial_target),
                    ),
                ] {
                    if let Some(target) = target
                        && !scene_ids.contains(target.as_str())
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "scene.missing-check-target",
                            message: format!(
                                "choice `{}` in scene `{}` has missing {branch} target `{target}`",
                                choice.id, scene.id
                            ),
                            path: None,
                        });
                    }
                }
                if let Some(stealth) = &check.stealth
                    && (!(1..=30).contains(&check.dc)
                        || check
                            .tags
                            .contains(&storyforge_core::AbilityCheckTag::Passive)
                        || check.success_target.is_none()
                        || check.failure_target.is_none()
                        || check.success_target == check.failure_target
                        || check.success_target.as_ref() == Some(&stealth.partial_target)
                        || check.failure_target.as_ref() == Some(&stealth.partial_target))
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.invalid-stealth-opening",
                        message: format!(
                            "choice `{}` in scene `{}` needs an active approach, a detection score from 1 to 30, and three distinct destinations",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
            }

            // Duel routes must point at real scenes so an encounter can never
            // resolve into an unplayable save state.
            if let Some(combat) = &choice.combat {
                let mut held_object_ids = BTreeSet::new();
                let invalid_held_object = combat.enemy_held_objects.iter().any(|object| {
                    object.title.trim().is_empty() || !held_object_ids.insert(&object.id)
                });
                for object in &combat.enemy_held_objects {
                    if let Some(item) = &object.inventory_item
                        && !campaign.ruleset.catalog.items.iter().any(|definition| {
                            definition.id == *item && definition.inventory.is_some()
                        })
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "combat.invalid-held-object-item",
                            message: format!(
                                "held object `{}` references item `{item}` without an inventory profile",
                                object.id
                            ),
                            path: None,
                        });
                    }
                }
                if combat.enemy_hp <= 0
                    || combat.enemy_ac == 0
                    || combat.item_heal <= 0
                    || combat.item_name.trim().is_empty()
                    || !combat.enemy_damage.is_valid()
                    || invalid_held_object
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "combat.invalid-setup",
                        message: format!(
                            "choice `{}` in scene `{}` has an invalid duel setup",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
                for (outcome, target) in [
                    ("victory", combat.victory_target.as_ref()),
                    ("escape", combat.escape_target.as_ref()),
                    ("defeat", combat.defeat_target.as_ref()),
                    (
                        "opponent escape",
                        combat
                            .battlefield
                            .as_ref()
                            .and_then(|field| field.tactics.as_ref())
                            .and_then(|tactics| tactics.opponent_escape_target.as_ref()),
                    ),
                ] {
                    if let Some(target) = target
                        && !scene_ids.contains(target.as_str())
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "combat.missing-route",
                            message: format!(
                                "choice `{}` in scene `{}` has missing {outcome} route `{target}`",
                                choice.id, scene.id
                            ),
                            path: None,
                        });
                    }
                }
            }
        }

        // Non-terminal scenes should always provide at least one
        // path forward for the player.
        if !scene.terminal && scene.choices.is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.no-choices",
                message: format!("nonterminal scene `{}` has no choices", scene.id),
                path: None,
            });
        }
    }

    // Keep the output deterministic so validation results are
    // stable across runs and easier to compare in tests or CI.
    diagnostics.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.code.cmp(right.code))
            .then(left.message.cmp(&right.message))
    });

    diagnostics
}

fn validate_magical_aging(
    campaign: &LoadedCampaign,
    scene: &crate::SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for choice in &scene.choices {
        if !choice
            .effects
            .iter()
            .any(|effect| matches!(effect, SceneEffect::MagicalAging { .. }))
        {
            continue;
        }
        let valid = matches!(
            choice.effects.as_slice(),
            [SceneEffect::MagicalAging { effect }] if effect.is_valid_for(&campaign.ruleset.catalog)
        );
        if !valid || choice.check.is_some() || choice.combat.is_some() || choice.target.is_some() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-magical-aging",
                message: format!("choice `{}` in `{}` requires one valid magical aging effect without a check, duel, or target", choice.id, scene.id),
                path: None,
            });
        }
    }
}

fn validate_substance_interactions(
    campaign: &LoadedCampaign,
    scene: &crate::SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for choice in &scene.choices {
        if !choice
            .effects
            .iter()
            .any(|effect| matches!(effect, SceneEffect::InteractWithSubstance { .. }))
        {
            continue;
        }
        let valid = matches!(
            choice.effects.as_slice(),
            [SceneEffect::InteractWithSubstance { substance, .. }]
                if campaign.ruleset.catalog.items.iter().any(|item| &item.id == substance)
        );
        if !valid || choice.check.is_some() || choice.combat.is_some() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-substance-interaction",
                message: format!("choice `{}` in `{}` must interact with one known substance without a check or duel", choice.id, scene.id),
                path: None,
            });
        }
    }
}

fn validate_visual_observations(
    campaign: &LoadedCampaign,
    scene: &crate::SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for choice in &scene.choices {
        if let Some(check) = &choice.check {
            let sight_count = check
                .tags
                .iter()
                .filter(|tag| matches!(tag, storyforge_core::AbilityCheckTag::SightInLight { .. }))
                .count();
            let observer_sunlight_count = check
                .tags
                .iter()
                .filter(|tag| {
                    matches!(
                        tag,
                        storyforge_core::AbilityCheckTag::ObserverInDirectSunlight
                    )
                })
                .count();
            if (observer_sunlight_count > 0 && (sight_count != 1 || observer_sunlight_count != 1))
                || (sight_count > 0
                    && (sight_count != 1
                        || check.ability != storyforge_core::Ability::Wisdom
                        || check.skill.is_none()))
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.invalid-sight-check",
                    message: format!(
                        "choice `{}` needs one light condition and a Wisdom skill",
                        choice.id
                    ),
                    path: None,
                });
            }
        }
        if !choice
            .effects
            .iter()
            .any(|effect| matches!(effect, SceneEffect::ObserveInLight { .. }))
        {
            continue;
        }
        let valid = matches!(choice.effects.as_slice(),
            [SceneEffect::ObserveInLight { subject, .. }] if subject.is_valid());
        if !valid
            || choice.check.is_some()
            || choice.combat.is_some()
            || choice.target.is_some()
            || campaign.world.starting_location.is_none()
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-visual-observation",
                message: format!(
                    "choice `{}` must be a standalone observation with complete descriptions",
                    choice.id
                ),
                path: None,
            });
        }
    }
}

fn validate_magic_sense_scene(
    campaign: &LoadedCampaign,
    scene: &crate::SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut sources = BTreeMap::new();
    for choice in &scene.choices {
        for effect in &choice.effects {
            if let SceneEffect::SenseMagic { sources: entries } = effect {
                let mut ids = BTreeSet::new();
                for source in entries {
                    if !source.is_valid()
                        || !ids.insert(&source.id)
                        || sources
                            .insert(&source.id, source)
                            .is_some_and(|old| old != source)
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "scene.invalid-magic-source",
                            message: format!(
                                "scene `{}` has invalid or conflicting magic sources",
                                scene.id
                            ),
                            path: None,
                        });
                    }
                }
            }
        }
    }
    for choice in &scene.choices {
        let valid = match choice.effects.as_slice() {
            [SceneEffect::SenseMagic { .. }] => {
                matches!(&choice.condition, Some(SceneCondition::HasFeature(id)) if
                    campaign.ruleset.catalog.features.iter().any(|feature| &feature.id == id
                        && feature.effects.iter().any(|effect| matches!(effect, AtomicEffect::SenseMagic { .. }))))
            }
            [SceneEffect::InspectMagic { source }] => {
                matches!(&choice.condition, Some(SceneCondition::MagicSensed(id)) if id == source)
                    && sources.get(source).is_some_and(|entry| entry.visible)
            }
            [SceneEffect::EndMagicSense] => {
                matches!(choice.condition, Some(SceneCondition::MagicSenseActive))
            }
            _ if choice.effects.iter().any(|effect| {
                matches!(
                    effect,
                    SceneEffect::SenseMagic { .. }
                        | SceneEffect::InspectMagic { .. }
                        | SceneEffect::EndMagicSense
                )
            }) =>
            {
                false
            }
            _ => continue,
        };
        if !valid || choice.check.is_some() || choice.combat.is_some() || choice.target.is_some() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-magic-sense",
                message: format!(
                    "choice `{}` must use a standalone, feature-gated magic sense action",
                    choice.id
                ),
                path: None,
            });
        }
    }
}

#[derive(Clone, Copy)]
struct HostileSpellActionValidation<'a> {
    enemy_saving_throw_modifiers: &'a BTreeMap<storyforge_core::ContentId, i8>,
    opponent_distance_feet: Option<u16>,
    features: &'a [storyforge_core::FeatureDefinition],
    spells: &'a [SpellDefinition],
    scene_id: &'a storyforge_core::ContentId,
    choice_id: &'a str,
}

fn validate_hostile_spell_action(
    action: &DuelHostileSpellAction,
    context: HostileSpellActionValidation<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(spell) = context.spells.iter().find(|spell| spell.id == action.spell) else {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.missing-hostile-spell",
            message: format!(
                "choice `{}` in scene `{}` references missing hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
        return;
    };

    if !action.has_valid_setup() || action.cast_level < spell.level {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.invalid-hostile-spell-action",
            message: format!(
                "choice `{}` in scene `{}` has invalid level, save DC, or target membership for hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }

    let mut contains_area = false;
    let mut save_abilities = BTreeSet::new();
    if !collect_hostile_spell_definition_rules(
        spell,
        action.cast_level,
        action.caster_level,
        &mut contains_area,
        &mut save_abilities,
    ) {
        // The invalid cast level has already produced a diagnostic above.
        return;
    }

    if contains_area == action.area_targets.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.invalid-hostile-spell-area-membership",
            message: format!(
                "choice `{}` in scene `{}` must record area members only for area spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }

    let target_plan_is_supported = if contains_area {
        action.directly_targeted.is_empty()
    } else {
        action.directly_targeted == [CombatTarget::Player] && action.area_targets.is_empty()
    };
    if !target_plan_is_supported {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.invalid-hostile-spell-target-plan",
            message: format!(
                "choice `{}` in scene `{}` must target only the player directly, or use one area centered on the player, for hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }

    if let Ok(effects) =
        storyforge_core::spell_effects_for_cast_level(spell, action.cast_level, action.caster_level)
    {
        validate_hostile_spell_cast_statistics(action, &effects, &context, diagnostics);
    }

    validate_hostile_spell_enemy_saves(action, save_abilities, &context, diagnostics);
}

fn validate_hostile_spell_cast_statistics(
    action: &DuelHostileSpellAction,
    effects: &[storyforge_core::SpellEffect],
    context: &HostileSpellActionValidation<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let missing_attack_bonus = storyforge_core::hostile_spell_effects_need_attack_bonus(effects)
        && action.spell_attack_bonus.is_none();
    let missing_casting_modifier =
        storyforge_core::hostile_spell_effects_need_casting_ability_modifier(effects)
            && action.spellcasting_ability_modifier.is_none();
    if missing_attack_bonus {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.missing-hostile-spell-attack-bonus",
            message: format!(
                "choice `{}` in scene `{}` needs a spell attack bonus for hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }
    if missing_casting_modifier {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.missing-hostile-spell-casting-ability-modifier",
            message: format!(
                "choice `{}` in scene `{}` needs a spellcasting ability modifier for hostile spell `{}`",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }
    if !missing_attack_bonus
        && !missing_casting_modifier
        && !storyforge_core::hostile_spell_effects_supported_with_caster_stats(
            effects,
            action.spell_attack_bonus,
            action.spellcasting_ability_modifier,
        )
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "combat.unsupported-hostile-spell-effect",
            message: format!(
                "choice `{}` in scene `{}` uses hostile spell `{}` effects that need casting-ability data or unsupported duel mechanics",
                context.choice_id, context.scene_id, action.spell
            ),
            path: None,
        });
    }
}

fn validate_hostile_spell_enemy_saves(
    action: &DuelHostileSpellAction,
    save_abilities: BTreeSet<storyforge_core::ContentId>,
    context: &HostileSpellActionValidation<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let enemy_was_affected = action.directly_targeted.contains(&CombatTarget::Enemy)
        || action.area_targets.contains(&CombatTarget::Enemy);
    let enemy_can_be_redirected_to = !enemy_was_affected
        && context.opponent_distance_feet.is_some_and(|distance| {
            context
                .features
                .iter()
                .flat_map(|feature| &feature.effects)
                .any(|effect| {
                    matches!(
                        effect,
                        storyforge_core::AtomicEffect::DeflectIncomingSpell {
                            redirection_range_feet,
                            ..
                        } if distance <= *redirection_range_feet
                    )
                })
        });
    if !enemy_was_affected && !enemy_can_be_redirected_to {
        return;
    }
    for ability in save_abilities {
        if !context.enemy_saving_throw_modifiers.contains_key(&ability) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "combat.missing-hostile-spell-enemy-save",
                message: format!(
                    "choice `{}` in scene `{}` needs an enemy saving throw modifier for `{ability}` when hostile spell `{}` affects the opponent",
                    context.choice_id, context.scene_id, action.spell
                ),
                path: None,
            });
        }
    }
}

fn collect_hostile_spell_definition_rules(
    spell: &SpellDefinition,
    cast_level: u8,
    caster_level: u8,
    contains_area: &mut bool,
    save_abilities: &mut BTreeSet<storyforge_core::ContentId>,
) -> bool {
    let Ok(effects) =
        storyforge_core::spell_effects_for_cast_level(spell, cast_level, caster_level)
    else {
        return false;
    };
    collect_hostile_spell_rules(&effects, contains_area, save_abilities);
    true
}

fn collect_hostile_spell_rules(
    effects: &[SpellEffect],
    contains_area: &mut bool,
    save_abilities: &mut BTreeSet<storyforge_core::ContentId>,
) {
    for effect in effects {
        match effect {
            SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                save_abilities.insert(ability.clone());
                collect_hostile_spell_rules(on_success, contains_area, save_abilities);
                collect_hostile_spell_rules(on_failure, contains_area, save_abilities);
                for step in upcast {
                    collect_hostile_spell_rules(
                        &step.additional_effects,
                        contains_area,
                        save_abilities,
                    );
                }
            }
            SpellEffect::Area { effects, .. } => {
                *contains_area = true;
                collect_hostile_spell_rules(effects, contains_area, save_abilities);
            }
            SpellEffect::CreateCombatArea { .. } => *contains_area = true,
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                collect_hostile_spell_rules(on_hit, contains_area, save_abilities);
                for step in on_hit_cantrip_scaling {
                    collect_hostile_spell_rules(
                        &step.additional_effects,
                        contains_area,
                        save_abilities,
                    );
                }
                for step in on_hit_upcast {
                    collect_hostile_spell_rules(
                        &step.additional_effects,
                        contains_area,
                        save_abilities,
                    );
                }
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                collect_hostile_spell_rules(
                    std::slice::from_ref(effect.as_ref()),
                    contains_area,
                    save_abilities,
                );
            }
            _ => {}
        }
    }
}

fn validate_quest_social_conditions(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
    for quest in &campaign.quests.quests {
        for condition in quest.conditions() {
            let invalid_faction = match condition {
                QuestCondition::FactionReputationAtLeast { faction, .. } => !campaign
                    .factions
                    .factions
                    .iter()
                    .any(|entry| &entry.id == faction),
                QuestCondition::FactionLeader { faction, group } => {
                    !campaign.factions.factions.iter().any(|entry| {
                        &entry.id == faction
                            && entry.groups.iter().any(|member| &member.id == group)
                    })
                }
                _ => false,
            };
            if invalid_faction {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "quest.unknown-faction",
                    message: format!(
                        "quest `{}` references an invalid faction or subgroup",
                        quest.id
                    ),
                    path: Some(campaign.root.join("quests.ron")),
                });
            }
            if let QuestCondition::CompanionStatus { actor, .. } = condition
                && !campaign
                    .companions
                    .definitions
                    .iter()
                    .any(|entry| &entry.actor == actor)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "quest.unknown-companion",
                    message: format!("quest `{}` references an unknown companion", quest.id),
                    path: Some(campaign.root.join("quests.ron")),
                });
            }
            if let QuestCondition::HasMemory { actor, memory, .. } = condition
                && !campaign
                    .relationships
                    .actions
                    .iter()
                    .any(|action| &action.actor == actor && &action.memory == memory)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "quest.unknown-memory",
                    message: format!(
                        "quest `{}` references an unavailable actor memory",
                        quest.id
                    ),
                    path: Some(campaign.root.join("quests.ron")),
                });
            }
        }
    }
}

fn validate_factions(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_quest_social_conditions(campaign, diagnostics);
    let path = Some(campaign.root.join("factions.ron"));
    if let Err(message) = storyforge_core::FactionRules::new(
        campaign.factions.factions.clone(),
        campaign.factions.actions.clone(),
    ) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "faction.invalid",
            message,
            path: path.clone(),
        });
    }
    for action in &campaign.factions.actions {
        if !scene_ids.contains(action.scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "faction.missing-scene",
                message: format!(
                    "faction action `{}` references unknown scene `{}`",
                    action.id, action.scene
                ),
                path: path.clone(),
            });
        }
    }
    for faction in &campaign.factions.factions {
        if faction.quests.iter().any(|id| {
            !campaign.quests.quests.iter().any(|quest| {
                &quest.id == id && quest.category == storyforge_core::QuestCategory::Faction
            })
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "faction.invalid-quest",
                message: format!(
                    "faction `{}` references an unknown or non-faction quest",
                    faction.id
                ),
                path: path.clone(),
            });
        }
    }
    for scene in &campaign.scenes {
        for choice in &scene.choices {
            let valid = choice.condition.as_ref().is_none_or(|condition| {
                matches!(condition, SceneCondition::ResidenceEntryAllowed(_))
                    || valid_social_condition(campaign, condition)
            });
            if !valid {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "social.invalid-condition",
                    message: format!(
                        "choice `{}` in scene `{}` references an invalid social condition",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
        }
    }
}

fn valid_social_condition(campaign: &LoadedCampaign, condition: &SceneCondition) -> bool {
    match condition {
        SceneCondition::ResidenceEntryAllowed(_) => false,
        SceneCondition::HasFeature(feature) => campaign
            .ruleset
            .catalog
            .features
            .iter()
            .any(|entry| &entry.id == feature),
        SceneCondition::HasMemory { actor, memory, .. }
        | SceneCondition::MemoryCountAtLeast { actor, memory, .. } => {
            campaign
                .relationships
                .actions
                .iter()
                .any(|action| &action.actor == actor && &action.memory == memory)
                && !matches!(
                    condition,
                    SceneCondition::MemoryCountAtLeast { minimum: 0, .. }
                )
        }
        SceneCondition::MemoryEmotion { actor, emotion } => {
            campaign.relationships.actions.iter().any(|action| {
                &action.actor == actor
                    && campaign
                        .relationships
                        .memories
                        .iter()
                        .any(|memory| memory.id == action.memory && memory.emotion == *emotion)
            })
        }
        SceneCondition::AttitudeAtLeast { actor, band } => {
            campaign.relationships.actors.iter().any(|entry| {
                &entry.id == actor
                    && entry
                        .attitude
                        .thresholds
                        .iter()
                        .any(|threshold| threshold.band == *band)
            })
        }
        SceneCondition::FactionReputationAtLeast { faction, minimum } => {
            (-100..=100).contains(minimum)
                && campaign
                    .factions
                    .factions
                    .iter()
                    .any(|entry| &entry.id == faction)
        }
        SceneCondition::FactionLeader { faction, group } => {
            campaign.factions.factions.iter().any(|entry| {
                &entry.id == faction && entry.groups.iter().any(|member| &member.id == group)
            })
        }
        _ => true,
    }
}

fn validate_secrets(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let path = Some(campaign.root.join("secrets.ron"));
    for source in &campaign.secrets.sources {
        if !scene_ids.contains(source.scene.as_str())
            || source
                .check
                .as_ref()
                .is_some_and(|check| check.stealth.is_some())
            || !source
                .when
                .iter()
                .all(|condition| valid_social_condition(campaign, condition))
            || source
                .check
                .as_ref()
                .and_then(|check| check.skill.as_ref())
                .is_some_and(|skill| {
                    !campaign
                        .ruleset
                        .catalog
                        .skills
                        .iter()
                        .any(|entry| &entry.id == skill)
                })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "secret.invalid-source-reference",
                message: format!(
                    "secret source `{}` references an invalid scene, condition, or skill",
                    source.id
                ),
                path: path.clone(),
            });
        }
    }
    let rules = campaign.relationship_rules().and_then(|relationships| {
        storyforge_core::SecretRules::new(
            campaign.secrets.definitions.clone(),
            campaign.secrets.sources.clone(),
            &relationships,
        )
    });
    if let Err(message) = rules {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "secret.invalid-catalog",
            message,
            path,
        });
    }
}

fn validate_companion_conversations(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for conversation in &campaign.companions.conversations {
        let trigger_valid = match &conversation.trigger {
            storyforge_core::ConversationTrigger::Hub { scene }
            | storyforge_core::ConversationTrigger::AfterScene { scene } => {
                scene_ids.contains(scene.as_str())
            }
            storyforge_core::ConversationTrigger::SafeShortRest => true,
            storyforge_core::ConversationTrigger::PersonalQuestUpdate { quest } => campaign
                .quests
                .quests
                .iter()
                .any(|entry| &entry.id == quest),
            storyforge_core::ConversationTrigger::BeforeArcTransition { arc } => {
                campaign.progression.as_ref().is_some_and(|definition| {
                    definition.arcs.iter().skip(1).any(|entry| entry.id == *arc)
                })
            }
        };
        if !scene_ids.contains(conversation.scene.as_str()) || !trigger_valid {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "companion.invalid-conversation",
                message: format!(
                    "conversation `{}` references an unknown scene, quest, or arc",
                    conversation.id
                ),
                path: Some(campaign.root.join("companions.ron")),
            });
        }
    }
}

fn validate_companions(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let path = Some(campaign.root.join("companions.ron"));
    let rules = campaign.relationship_rules().and_then(|relationships| {
        storyforge_core::CompanionRules::new(
            campaign.companions.definitions.clone(),
            campaign.companions.approvals.clone(),
            &relationships,
        )?
        .with_conversations(campaign.companions.conversations.clone())
    });
    if let Err(message) = rules {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "companion.invalid",
            message,
            path: path.clone(),
        });
    }
    validate_companion_conversations(campaign, scene_ids, diagnostics);
    let catalog = &campaign.ruleset.catalog;
    for companion in &campaign.companions.definitions {
        let valid = scene_ids.contains(companion.recruit_scene.as_str())
            && companion
                .recruit_when
                .iter()
                .all(|condition| valid_social_condition(campaign, condition))
            && companion.personal_quest.as_ref().is_none_or(|quest| {
                campaign
                    .quests
                    .quests
                    .iter()
                    .any(|entry| &entry.id == quest)
            })
            && companion.departure.as_ref().is_none_or(|policy| {
                scene_ids.contains(policy.scene.as_str())
                    && policy
                        .when
                        .iter()
                        .all(|condition| valid_social_condition(campaign, condition))
                    && policy.required_memory.as_ref().is_none_or(|memory| {
                        campaign.relationships.actions.iter().any(|action| {
                            action.actor == companion.actor && &action.memory == memory
                        })
                    })
                    && policy.required_quest.as_ref().is_none_or(|quest| {
                        campaign
                            .quests
                            .quests
                            .iter()
                            .any(|entry| entry.id == quest.quest)
                    })
            })
            && companion
                .inventory
                .stacks()
                .keys()
                .all(|id| catalog.items.iter().any(|item| &item.id == id))
            && companion.inventory.unique_items().values().all(|instance| {
                catalog
                    .items
                    .iter()
                    .any(|item| item.id == instance.definition_id)
            })
            && companion
                .equipment
                .equipped_instances()
                .all(|id| companion.inventory.unique_items().contains_key(&id))
            && companion
                .spellcasting
                .known_spells
                .iter()
                .all(|id| catalog.spells.iter().any(|spell| &spell.id == id))
            && companion
                .spellcasting
                .prepared_spells
                .iter()
                .all(|id| companion.spellcasting.known_spells.contains(id))
            && companion
                .spellcasting
                .slots
                .values()
                .all(|slot| slot.current <= slot.maximum);
        if !valid {
            diagnostics.push(Diagnostic { severity: Severity::Error, code: "companion.invalid-reference",
                message: format!("companion `{}` references an invalid scene, quest, memory, condition, item, or spell", companion.actor), path: path.clone() });
        }
    }
}

fn validate_companion_world(
    campaign: &LoadedCampaign,
    scenes: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let catalog = &campaign.companions.world;
    let mut report = |message: String| {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "companion-world.invalid",
            message,
            path: Some(campaign.root.join("companions.ron")),
        });
    };
    if let Err(message) = campaign.social_rules()
        && (!catalog.goals.is_empty()
            || !catalog.activities.is_empty()
            || !catalog.arc_rules.is_empty())
    {
        report(message);
    }
    let location_exists = |id: &storyforge_core::ContentId| {
        campaign.world.locations.iter().any(|entry| &entry.id == id)
    };
    for goal in &catalog.goals {
        if !valid_companion_rumors(campaign, &goal.completion)
            || !valid_companion_rumors(campaign, &goal.failure)
        {
            report(format!(
                "goal `{}` references an unknown rumor version",
                goal.id
            ));
        }
        if !goal
            .conditions
            .iter()
            .all(|condition| valid_social_condition(campaign, condition))
        {
            report(format!("goal `{}` has an invalid start condition", goal.id));
        }
        for stage in &goal.stages {
            if !valid_companion_rumors(campaign, &stage.success)
                || !valid_companion_rumors(campaign, &stage.failure)
            {
                report(format!(
                    "goal stage `{}` references an unknown rumor version",
                    stage.id
                ));
            }
            if stage
                .help_scene
                .as_ref()
                .is_some_and(|scene| !scenes.contains(scene.as_str()))
            {
                report(format!(
                    "goal stage `{}` references an unknown scene",
                    stage.id
                ));
            }
            if !catalog.activities.iter().any(|activity| {
                (activity.actors.is_empty() || activity.actors.contains(&goal.actor))
                    && !activity.tags.is_disjoint(&stage.tags)
            }) {
                report(format!(
                    "goal stage `{}` has no matching activity",
                    stage.id
                ));
            }
        }
    }
    for activity in &catalog.activities {
        let permission = activity.conditions.iter().any(|condition| {
            matches!(
                condition,
                SceneCondition::FlagEquals { .. }
                    | SceneCondition::FactionReputationAtLeast { .. }
                    | SceneCondition::FactionLeader { .. }
            )
        });
        if !location_exists(&activity.location)
            || !valid_companion_rumors(campaign, &activity.success)
            || !valid_companion_rumors(campaign, &activity.failure)
            || !activity
                .conditions
                .iter()
                .all(|condition| valid_social_condition(campaign, condition))
            || (activity.risky && !permission)
        {
            report(format!(
                "downtime activity `{}` has an invalid location or permission",
                activity.id
            ));
        }
    }
    for link in &catalog.travel {
        if !location_exists(&link.from) || !location_exists(&link.to) {
            report("companion travel link references an unknown location".into());
        }
    }
    for message in invalid_companion_arc_rules(campaign, scenes) {
        report(message);
    }
}

fn valid_companion_rumors(
    campaign: &LoadedCampaign,
    effects: &[storyforge_core::CompanionWorldEffect],
) -> bool {
    effects.iter().all(|effect| match effect {
        storyforge_core::CompanionWorldEffect::Rumor { rumor, variant } => {
            campaign.living_world.rumors.text(rumor, variant).is_some()
        }
        _ => true,
    })
}

fn invalid_companion_arc_rules(campaign: &LoadedCampaign, scenes: &BTreeSet<&str>) -> Vec<String> {
    let mut errors = Vec::new();
    for rule in &campaign.companions.world.arc_rules {
        let known_arc = |id: &storyforge_core::ContentId| {
            campaign
                .progression
                .as_ref()
                .is_some_and(|progression| progression.arcs.iter().any(|arc| &arc.id == id))
        };
        if !known_arc(&rule.from)
            || !known_arc(&rule.to)
            || rule.effects.iter().any(|effect| {
                matches!(effect,
                storyforge_core::CompanionWorldEffect::Rumor { rumor, variant }
                    if campaign.living_world.rumors.text(rumor, variant).is_none())
            })
            || rule
                .replacement_scene
                .as_ref()
                .is_some_and(|scene| !scenes.contains(scene.as_str()))
        {
            errors.push(format!(
                "goal arc rule for `{}` has an unknown arc or scene",
                rule.goal
            ));
        }
    }
    errors
}

fn validate_relationships(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let path = Some(campaign.root.join("relationships.ron"));
    if let Err(message) = campaign.relationship_rules() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "relationship.invalid",
            message,
            path: path.clone(),
        });
    }
    for action in &campaign.relationships.actions {
        if !scene_ids.contains(action.scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "relationship.missing-scene",
                message: format!(
                    "relationship action `{}` references unknown scene `{}`",
                    action.id, action.scene
                ),
                path: path.clone(),
            });
        }
    }
    for profile in &campaign.relationships.gifts {
        if !scene_ids.contains(profile.scene.as_str())
            || campaign.world.starting_location.is_none()
            || profile.location.as_ref().is_some_and(|location| {
                !campaign
                    .world
                    .locations
                    .iter()
                    .any(|entry| &entry.id == location)
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "relationship.invalid-gift-scene",
                message: format!(
                    "gift profile for `{}` needs a valid scene, world clock, and optional location",
                    profile.actor
                ),
                path: path.clone(),
            });
        }
    }
    validate_relationship_milestones(campaign, scene_ids, diagnostics, path.as_ref());
    if campaign.world.starting_location.is_none()
        && campaign.relationships.memories.iter().any(|memory| {
            matches!(
                memory.repeat,
                storyforge_core::MemoryRepeat::AfterMinutes(_)
            ) || memory.expires_after_minutes.is_some()
        })
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "relationship.missing-clock",
            message: "time-based memories require a campaign world clock".into(),
            path,
        });
    }
}

fn valid_cipher_effect(effect: &SceneEffect, catalog: &storyforge_core::RulesetCatalog) -> bool {
    match effect {
        SceneEffect::DiscoverCipher { cipher } => cipher.is_valid_for(catalog),
        SceneEffect::GrantCipherAccess { method, .. } => {
            *method == storyforge_core::CipherAccess::Taught
        }
        _ => true,
    }
}

fn validate_relationship_milestones(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
    path: Option<&std::path::PathBuf>,
) {
    for milestone in &campaign.relationships.milestones {
        let scene = campaign
            .scenes
            .iter()
            .find(|scene| scene.id == milestone.scene);
        let valid_fallback = milestone.fallback_scene.as_ref().is_none_or(|fallback| {
            scene.is_some_and(|scene| {
                scene.choices.iter().any(|choice| {
                    choice.target.as_ref() == Some(fallback)
                        && !choice.hidden
                        && !choice.disabled
                        && choice.condition.is_none()
                        && choice.check.is_none()
                        && choice.combat.is_none()
                })
            }) && scene_ids.contains(fallback.as_str())
        });
        if !scene_ids.contains(milestone.source_scene.as_str())
            || scene.is_none()
            || !valid_fallback
            || milestone.location.as_ref().is_some_and(|location| {
                !campaign
                    .world
                    .locations
                    .iter()
                    .any(|entry| &entry.id == location)
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "relationship.invalid-milestone-scene",
                message: format!("milestone `{}` needs valid scenes, location, and an unconditional fallback route", milestone.id),
                path: path.cloned(),
            });
        }
        for effect in &milestone.effects {
            let valid = match effect {
                SceneEffect::SetFlag { key, .. } | SceneEffect::AddFlag { key, .. } => {
                    !key.trim().is_empty()
                }
                SceneEffect::DiscoverCipher { .. } | SceneEffect::GrantCipherAccess { .. } => {
                    valid_cipher_effect(effect, &campaign.ruleset.catalog)
                }
                SceneEffect::LearnRecipe { recipe } => campaign
                    .recipes
                    .recipes
                    .iter()
                    .any(|entry| &entry.id == recipe),
                SceneEffect::AwardExperience { reward } => campaign
                    .ruleset
                    .catalog
                    .experience
                    .awards
                    .contains_key(reward),
                SceneEffect::MagicalAging { .. }
                | SceneEffect::InteractWithSubstance { .. }
                | SceneEffect::InviteToResidence { .. }
                | SceneEffect::StudyCreatureTracks { .. }
                | SceneEffect::TrackHuntedCreature { .. }
                | SceneEffect::ObserveInLight { .. }
                | SceneEffect::InspectDrasticDisguise { .. }
                | SceneEffect::SenseMagic { .. }
                | SceneEffect::InspectMagic { .. }
                | SceneEffect::EndMagicSense => false,
            };
            if !valid {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "relationship.invalid-milestone-effect",
                    message: format!("milestone `{}` has an invalid effect", milestone.id),
                    path: path.cloned(),
                });
            }
        }
    }
}

fn validate_exams(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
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

fn validate_puzzles(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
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
fn validate_school(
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

fn validate_quests(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let path = campaign.root.join("quests.ron");
    let recipe_ids = campaign
        .recipes
        .recipes
        .iter()
        .map(|recipe| recipe.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut quest_ids = BTreeSet::new();
    for quest in &campaign.quests.quests {
        let mut report = |code, message: String| {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code,
                message: format!("quest `{}`: {message}", quest.id),
                path: Some(path.clone()),
            });
        };
        if !quest_ids.insert(quest.id.as_str()) {
            report("quest.duplicate-id", "ID appears more than once".to_owned());
        }
        if let Err(error) = quest.validate() {
            report("quest.invalid", error.to_string());
        }
        if quest.deadline_minute.is_some() && campaign.world.starting_location.is_none() {
            report(
                "quest.missing-clock",
                "timed quests require a world starting location".to_owned(),
            );
        }
        for condition in quest.conditions() {
            if let QuestCondition::SceneVisited { scene } = condition
                && !scene_ids.contains(scene.as_str())
            {
                report(
                    "quest.missing-scene",
                    format!("condition references unknown scene `{scene}`"),
                );
            }
        }
        for reward in &quest.rewards {
            match reward {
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
                        "quest.invalid-effect",
                        "creature tracking and study must be scene choices".into(),
                    );
                }
                _ if !valid_cipher_effect(reward, &campaign.ruleset.catalog) => {
                    report(
                        "quest.invalid-cipher",
                        "reward has an invalid cipher effect".to_owned(),
                    );
                }
                SceneEffect::LearnRecipe { recipe } if !recipe_ids.contains(recipe.as_str()) => {
                    report(
                        "quest.missing-recipe",
                        format!("reward teaches unknown recipe `{recipe}`"),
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
                        "quest.missing-experience-award",
                        format!("reward grants unknown XP award `{reward}`"),
                    );
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    use storyforge_core::{
        Ability, CantripScale, CombatTarget, ContentId, CraftedItemDefinition,
        CraftingCheckDefinition, DuelHostileSpellAction, IngredientRequirement, InventoryItemRules,
        ItemQuality, LootContainer, LootEntry, LootReward, LootTable, Money, PriceModifiers,
        RecipeDefinition, RollMode, SceneCondition, SceneEffect, SpellEffect, SpellUpcastStep,
    };

    use crate::{
        BuybackDefinition, LootCatalog, RecipeCatalog, ShopCatalog, ShopDefinition,
        ShopProductDefinition, load_campaign,
    };

    use super::{
        HostileSpellActionValidation, collect_hostile_spell_definition_rules, validate_campaign,
        validate_hostile_spell_action,
    };

    #[test]
    fn opponent_escape_route_must_reference_a_scene() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/tactical-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let tactics = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .filter_map(|choice| choice.combat.as_mut())
            .filter_map(|combat| combat.battlefield.as_mut())
            .find_map(|field| field.tactics.as_mut())
            .unwrap();
        tactics.opponent_escape_target = Some(ContentId::new("test.scene.missing").unwrap());
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "combat.missing-route"
                    && diagnostic.message.contains("opponent escape")
                    && diagnostic.message.contains("test.scene.missing"))
        );
    }

    #[test]
    fn arc_fixture_validates_and_reports_dangling_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/arc-demo");
        let mut campaign = load_campaign(&root).expect("arc fixture should load");
        let diagnostics = validate_campaign(&campaign);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let progression = campaign.progression.as_mut().expect("arc definitions");
        progression.arcs[0].entry_scene = ContentId::new("test.scene.missing").unwrap();
        progression.decisions[0].scene = ContentId::new("test.scene.unknown").unwrap();
        let diagnostics = validate_campaign(&campaign);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "campaign.invalid-progression"
                && diagnostic.message.contains("test.scene.missing")
        }));
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "campaign.invalid-progression"
                && diagnostic.message.contains("test.scene.unknown")
        }));
    }

    #[test]
    fn lunar_cycle_requires_a_valid_world_clock() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let cycle = campaign.world.lunar_cycle.unwrap();
        assert!(cycle.is_valid());
        campaign.world.lunar_cycle = Some(storyforge_core::LunarCycle {
            cycle_days: 0,
            ..cycle
        });
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "world.invalid-lunar-cycle")
        );
        campaign.world.lunar_cycle = Some(cycle);
        campaign.world.starting_location = None;
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "world.invalid-lunar-cycle")
        );
    }

    #[test]
    fn relationship_catalog_rejects_bad_profiles_references_and_clock() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/relationship-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        campaign.relationships.actors[0]
            .relationship
            .insert(storyforge_core::RelationshipAxis::Trust, 6);
        campaign.relationships.actions[0].scene = ContentId::new("test.scene.missing").unwrap();
        campaign.world.starting_location = None;
        let diagnostics = validate_campaign(&campaign);
        for code in [
            "relationship.invalid",
            "relationship.missing-scene",
            "relationship.missing-clock",
        ] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
        campaign.relationships.actors[0]
            .relationship
            .insert(storyforge_core::RelationshipAxis::Trust, 2);
        campaign.relationships.actions[0].actor = ContentId::new("test.actor.missing").unwrap();
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "relationship.invalid")
        );
    }

    #[test]
    fn social_catalog_validates_factions_and_memory_conditions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/social-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        campaign.factions.factions[0].ranks.remove(0);
        campaign.factions.actions[0].scene = ContentId::new("test.scene.missing").unwrap();
        campaign.quests.quests[0].objectives[0].complete_when =
            vec![storyforge_core::QuestCondition::HasMemory {
                actor: ContentId::new("test.actor.missing").unwrap(),
                memory: ContentId::new("test.memory.missing").unwrap(),
                discussed: true,
            }];
        let diagnostics = validate_campaign(&campaign);
        for code in [
            "faction.invalid",
            "faction.missing-scene",
            "quest.unknown-memory",
        ] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn social_dialogue_rejects_impossible_memory_and_attitude_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/social-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        let scene = campaign
            .scenes
            .iter_mut()
            .find(|scene| scene.id.as_str() == "lantern.scene.hall")
            .unwrap();
        let actor = ContentId::new("lantern.actor.keeper").unwrap();
        scene.choices[0].condition = Some(SceneCondition::MemoryCountAtLeast {
            actor: actor.clone(),
            memory: ContentId::new("lantern.memory.trimmed").unwrap(),
            minimum: 0,
        });
        scene.choices[1].condition = Some(SceneCondition::MemoryEmotion {
            actor,
            emotion: storyforge_core::MemoryEmotion::Fear,
        });
        scene.choices[2].condition = Some(SceneCondition::AttitudeAtLeast {
            actor: ContentId::new("test.actor.missing").unwrap(),
            band: storyforge_core::AttitudeBand::Warm,
        });
        assert_eq!(
            validate_campaign(&campaign)
                .iter()
                .filter(|diagnostic| diagnostic.code == "social.invalid-condition")
                .count(),
            3
        );
    }

    #[test]
    fn tactical_retrieval_requires_a_stackable_inventory_item() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/tactical-demo");
        let mut campaign = load_campaign(&root).unwrap();
        for item in [
            "core.item.rations",
            "srd2014.item.spellbook",
            "test.item.missing",
        ] {
            let tactics = campaign
                .scenes
                .iter_mut()
                .flat_map(|scene| &mut scene.choices)
                .filter_map(|choice| choice.combat.as_mut())
                .filter_map(|duel| duel.battlefield.as_mut())
                .find_map(|field| field.tactics.as_mut())
                .unwrap();
            tactics.objectives[0].kind = storyforge_core::CombatObjectiveKind::RetrieveItem {
                interactable: tactics.interactables[0].id.clone(),
                item: ContentId::new(item).unwrap(),
            };
            let invalid = validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "scene.invalid-retrieval-item");
            assert_eq!(invalid, item != "core.item.rations");
        }
    }

    #[test]
    fn tactical_fixture_rejects_invalid_hazard_and_objective_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/tactical-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let tactics = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .filter_map(|choice| choice.combat.as_mut())
            .filter_map(|duel| duel.battlefield.as_mut())
            .find_map(|field| field.tactics.as_mut())
            .unwrap();
        tactics.hazards[0].disabled_by = ContentId::new("test.interaction.missing").unwrap();
        tactics.objectives[0].kind = storyforge_core::CombatObjectiveKind::DisableInteractable(
            ContentId::new("test.interaction.missing").unwrap(),
        );
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "scene.invalid-battlefield")
        );
    }

    #[test]
    fn tactical_fixture_rejects_overlapping_cover_and_invalid_profiles() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/tactical-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.combat.as_mut())
            .unwrap();
        duel.battlefield
            .as_mut()
            .unwrap()
            .cover_areas
            .push(storyforge_core::CoverArea {
                start: 30,
                end: 40,
                cover: storyforge_core::Cover::Full,
            });
        campaign
            .ruleset
            .catalog
            .cover
            .as_mut()
            .unwrap()
            .partial_bonus = 0;
        let diagnostics = validate_campaign(&campaign);
        for code in ["scene.invalid-battlefield", "ruleset.invalid-cover-profile"] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn companion_catalog_checks_recruitment_quests_and_departure_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/social-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        campaign.companions.definitions[0].recruit_scene =
            ContentId::new("test.scene.missing").unwrap();
        campaign.companions.definitions[0].personal_quest =
            Some(ContentId::new("test.quest.missing").unwrap());
        campaign.companions.definitions[0]
            .departure
            .as_mut()
            .unwrap()
            .required_memory = Some(ContentId::new("test.memory.missing").unwrap());
        campaign.companions.approvals[0].action = ContentId::new("test.action.missing").unwrap();
        let diagnostics = validate_campaign(&campaign);
        for code in ["companion.invalid", "companion.invalid-reference"] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn companion_conversations_validate_scene_and_personal_quest_ownership() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/social-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        campaign.companions.conversations[0].scene = ContentId::new("test.scene.missing").unwrap();
        campaign.companions.conversations[1].trigger =
            storyforge_core::ConversationTrigger::PersonalQuestUpdate {
                quest: ContentId::new("test.quest.missing").unwrap(),
            };
        let diagnostics = validate_campaign(&campaign);
        for code in ["companion.invalid", "companion.invalid-conversation"] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn companion_conversations_require_a_transitionable_arc() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/social-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.companions.conversations[0].trigger =
            storyforge_core::ConversationTrigger::BeforeArcTransition {
                arc: ContentId::new("test.arc.missing").unwrap(),
            };
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "companion.invalid-conversation")
        );
        let arc_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/arc-demo");
        campaign.progression = load_campaign(&arc_root).unwrap().progression;
        for (arc, valid) in [("arc.reconstruction", false), ("arc.fracture", true)] {
            campaign.companions.conversations[0].trigger =
                storyforge_core::ConversationTrigger::BeforeArcTransition {
                    arc: ContentId::new(arc).unwrap(),
                };
            let diagnostics = validate_campaign(&campaign);
            assert_eq!(
                !diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == "companion.invalid-conversation"),
                valid,
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn secret_catalog_checks_sources_and_confidence() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/social-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        campaign.secrets.sources[0].scene = ContentId::new("test.scene.missing").unwrap();
        campaign.secrets.sources[0].confidence = storyforge_core::SecretConfidence::Confirmed;
        let diagnostics = validate_campaign(&campaign);
        for code in ["secret.invalid-source-reference", "secret.invalid-catalog"] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn authored_puzzle_kinds_validate_from_campaign_content() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.puzzles =
            ron::from_str(include_str!("../tests/fixtures/academy-puzzle-kinds.ron")).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        assert_eq!(campaign.puzzles.puzzles.len(), 3);
        let storyforge_core::PuzzleKind::LogicGrid { clues, .. } =
            &mut campaign.puzzles.puzzles[1].kind
        else {
            panic!("expected logic grid")
        };
        clues.clear();
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "puzzle.invalid")
        );
    }

    #[test]
    fn exam_fixture_validates_and_reports_invalid_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.school =
            ron::from_str(include_str!("../tests/fixtures/academy-exam-school.ron")).unwrap();
        campaign.exams =
            ron::from_str(include_str!("../tests/fixtures/academy-exams.ron")).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        let exam = &mut campaign.exams.exams[0];
        exam.location = ContentId::new("test.location.missing").unwrap();
        exam.check.skill = Some(ContentId::new("test.skill.missing").unwrap());
        exam.attendance[0].session = ContentId::new("test.class.missing").unwrap();
        exam.passing_score = 1000;
        let codes = validate_campaign(&campaign)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<BTreeSet<_>>();
        for expected in [
            "exam.invalid",
            "exam.missing-location",
            "exam.missing-skill",
        ] {
            assert!(codes.contains(expected), "missing {expected}");
        }
    }

    #[test]
    fn puzzle_fixture_validates_and_reports_invalid_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.puzzles =
            ron::from_str(include_str!("../tests/fixtures/academy-puzzles.ron")).unwrap();
        assert!(
            campaign
                .ruleset
                .catalog
                .items
                .iter()
                .any(|item| item.id.as_str() == "academy.item.rune-chalk")
        );
        assert!(validate_campaign(&campaign).is_empty());
        let puzzle = &mut campaign.puzzles.puzzles[0];
        puzzle.location = ContentId::new("test.location.missing").unwrap();
        puzzle.hints[0].required_skill = Some(ContentId::new("test.skill.missing").unwrap());
        puzzle.bypass_cost.as_mut().unwrap().item = ContentId::new("test.item.missing").unwrap();
        puzzle.length = 0;
        let codes = validate_campaign(&campaign)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<BTreeSet<_>>();
        for expected in [
            "puzzle.invalid",
            "puzzle.missing-location",
            "puzzle.missing-skill",
            "puzzle.invalid-cost-item",
        ] {
            assert!(codes.contains(expected), "missing {expected}");
        }
    }

    #[test]
    fn brewing_permission_fixture_validates_and_rejects_empty_permissions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.recipes = ron::from_str(include_str!(
            "../tests/fixtures/academy-brewing-permission.ron"
        ))
        .unwrap();
        let arrival = campaign
            .scenes
            .iter_mut()
            .find(|scene| scene.id.as_str() == "academy.scene.arrival")
            .unwrap();
        *arrival = ron::from_str(include_str!(
            "../tests/fixtures/academy-brewing-arrival.ron"
        ))
        .unwrap();
        let diagnostics = validate_campaign(&campaign);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        campaign.recipes.recipes[0]
            .required_permission
            .as_mut()
            .unwrap()
            .flag
            .clear();
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "recipe.invalid" && diagnostic.message.contains("permission")
        }));
    }

    #[test]
    fn potion_analysis_fixture_validates_and_checks_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.recipes = ron::from_str(include_str!(
            "../tests/fixtures/academy-potion-analysis.ron"
        ))
        .unwrap();
        campaign.shops =
            ron::from_str(include_str!("../tests/fixtures/academy-analysis-shops.ron")).unwrap();
        *campaign
            .scenes
            .iter_mut()
            .find(|scene| scene.id.as_str() == "academy.scene.arrival")
            .unwrap() = ron::from_str(include_str!(
            "../tests/fixtures/academy-analysis-arrival.ron"
        ))
        .unwrap();
        let diagnostics = validate_campaign(&campaign);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let profile = campaign.recipes.recipes[0].deconstruction.as_mut().unwrap();
        profile.spell = ContentId::new("test.spell.missing").unwrap();
        profile.skill = ContentId::new("test.skill.missing").unwrap();
        let mut duplicate = campaign.recipes.recipes[0].clone();
        duplicate.id = ContentId::new("test.recipe.duplicate").unwrap();
        campaign.recipes.recipes.push(duplicate);
        let diagnostics = validate_campaign(&campaign);
        for code in [
            "recipe.invalid-deconstruction-spell",
            "recipe.invalid-deconstruction-skill",
            "recipe.duplicate-deconstruction-item",
        ] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn magic_sense_requires_valid_sources_and_matching_visible_inspections() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let initial = validate_campaign(&campaign);
        assert!(initial.is_empty(), "{initial:?}");
        let scene = campaign
            .scenes
            .iter_mut()
            .find(|scene| scene.id.as_str() == "academy.scene.route-found")
            .unwrap();
        let sense = scene
            .choices
            .iter_mut()
            .find(|choice| choice.id == "sense-magic-traces")
            .unwrap();
        if let [SceneEffect::SenseMagic { sources }] = sense.effects.as_mut_slice() {
            sources.push(sources[0].clone());
        } else {
            panic!("expected a magic sense");
        }
        let inspect = scene
            .choices
            .iter_mut()
            .find(|choice| choice.id == "inspect-stair-lantern")
            .unwrap();
        inspect.condition = Some(SceneCondition::MagicSensed(
            storyforge_core::ContentId::new("academy.magic.hidden-note").unwrap(),
        ));
        let diagnostics = validate_campaign(&campaign);
        for code in ["scene.invalid-magic-source", "scene.invalid-magic-sense"] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn magical_aging_requires_valid_dice_source_and_standalone_choice() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| choice.id == "aging-dose-1")
            .unwrap();
        let [SceneEffect::MagicalAging { effect }] = choice.effects.as_mut_slice() else {
            panic!("expected magical aging");
        };
        effect.source = ContentId::new("test.item.missing").unwrap();
        effect.dice[0].count = 0;
        effect.minutes = 0;
        choice.target = Some(ContentId::new("academy.scene.route-found").unwrap());
        let diagnostics = validate_campaign(&campaign);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "scene.invalid-magical-aging")
        );
    }

    #[test]
    fn substance_interactions_require_known_items_and_standalone_choices() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| choice.id == "touch-garlic")
            .unwrap();
        let [SceneEffect::InteractWithSubstance { substance, .. }] = choice.effects.as_mut_slice()
        else {
            panic!("expected a substance interaction");
        };
        *substance = ContentId::new("test.item.missing").unwrap();
        choice.effects.push(SceneEffect::EndMagicSense);
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| { diagnostic.code == "scene.invalid-substance-interaction" })
        );
    }

    #[test]
    fn residence_gates_require_valid_occupants_features_and_all_entrances() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        let threshold = campaign
            .scenes
            .iter_mut()
            .find(|scene| scene.id.as_str() == "academy.scene.residence-threshold")
            .unwrap();
        let invite = threshold
            .choices
            .iter_mut()
            .find(|choice| choice.id == "ask-for-invitation")
            .unwrap();
        let [SceneEffect::InviteToResidence { occupant, .. }] = invite.effects.as_mut_slice()
        else {
            panic!("expected a residence invitation");
        };
        *occupant = ContentId::new("test.actor.unknown").unwrap();
        let gate = threshold
            .choices
            .iter_mut()
            .find(|choice| choice.id == "enter-residence")
            .unwrap();
        let Some(SceneCondition::ResidenceEntryAllowed(residence)) = &mut gate.condition else {
            panic!("expected a residence gate");
        };
        residence.invitation_feature = ContentId::new("test.feature.unknown").unwrap();
        let route = campaign
            .scenes
            .iter_mut()
            .find(|scene| scene.id.as_str() == "academy.scene.route-found")
            .unwrap();
        let visit = route
            .choices
            .iter_mut()
            .find(|choice| choice.id == "visit-iren-residence")
            .unwrap();
        visit.target = Some(ContentId::new("academy.scene.iren-residence").unwrap());
        let diagnostics = validate_campaign(&campaign);
        for code in [
            "residence.invalid-definition",
            "residence.unguarded-entrance",
        ] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn track_study_requires_valid_facts_feature_and_hunted_reference() {
        use storyforge_core::SceneEffect;

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| choice.id == "hunt-mooncalf")
            .unwrap();
        choice.condition = None;
        if let [SceneEffect::StudyCreatureTracks { tracks, .. }] = choice.effects.as_mut_slice() {
            tracks.name.clear();
        } else {
            panic!("the choice must study tracks");
        }
        let recall = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| choice.id == "recall-hunted-mooncalf")
            .unwrap();
        recall.condition = Some(SceneCondition::HuntedCreature(
            ContentId::new("test.creature.missing").unwrap(),
        ));
        let diagnostics = validate_campaign(&campaign);
        for code in [
            "scene.invalid-creature-tracks",
            "scene.invalid-track-study",
            "scene.missing-creature-tracks",
        ] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn hunted_tracking_requires_matching_creature_location_and_check() {
        use storyforge_core::{CreatureDirection, SceneEffect};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| choice.id == "track-hunted-mooncalf")
            .unwrap();
        if let [SceneEffect::TrackHuntedCreature { creature, location }] =
            choice.effects.as_mut_slice()
        {
            *creature = ContentId::new("test.creature.other").unwrap();
            location.direction = CreatureDirection::Here;
        } else {
            panic!("the choice must track a creature");
        }
        choice.check.as_mut().unwrap().ability = storyforge_core::Ability::Intelligence;
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "scene.invalid-hunted-tracking")
        );
    }

    #[test]
    fn scene_condition_must_reference_a_defined_condition() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| choice.id == "read-gate-inscription")
            .unwrap();
        choice.condition = Some(storyforge_core::SceneCondition::ConditionActive(
            ContentId::new("test.condition.missing").unwrap(),
        ));
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.missing-condition"
                && diagnostic.message.contains("test.condition.missing")
        }));
    }

    #[test]
    fn scene_feature_must_be_defined_by_the_ruleset() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| choice.id == "rehearse-prefect-voice")
            .unwrap();
        choice.condition = Some(SceneCondition::HasFeature(
            ContentId::new("test.feature.missing").unwrap(),
        ));
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "social.invalid-condition"
                && diagnostic.message.contains("rehearse-prefect-voice")
        }));
    }

    #[test]
    fn scene_language_must_be_granted_by_the_ruleset() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        assert!(
            !validate_campaign(&campaign)
                .iter()
                .any(|d| d.code == "scene.unknown-language")
        );
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| choice.id == "speak-to-the-snake")
            .unwrap();
        choice.condition = Some(storyforge_core::SceneCondition::SpeaksLanguage(
            ContentId::new("test.language.missing").unwrap(),
        ));
        assert!(validate_campaign(&campaign).iter().any(|d| {
            d.code == "scene.unknown-language" && d.message.contains("test.language.missing")
        }));
    }

    fn hostile_spell_context<'a>(
        enemy_saving_throw_modifiers: &'a BTreeMap<ContentId, i8>,
        opponent_distance_feet: Option<u16>,
        features: &'a [storyforge_core::FeatureDefinition],
        spells: &'a [storyforge_core::SpellDefinition],
        scene_id: &'a ContentId,
        choice_id: &'a str,
    ) -> HostileSpellActionValidation<'a> {
        HostileSpellActionValidation {
            enemy_saving_throw_modifiers,
            opponent_distance_feet,
            features,
            spells,
            scene_id,
            choice_id,
        }
    }

    #[test]
    fn school_validation_reports_bad_references_and_overlapping_sessions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.school =
            ron::from_str(include_str!("../tests/fixtures/academy-school.ron")).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        let first = &mut campaign.school.classes[0];
        first.scene = ContentId::new("test.scene.missing").unwrap();
        first.location = ContentId::new("test.location.missing").unwrap();
        first.attendance_effects = vec![storyforge_core::SceneEffect::LearnRecipe {
            recipe: ContentId::new("test.recipe.missing").unwrap(),
        }];
        campaign.school.classes[1].start_minute = 1;
        let diagnostics = validate_campaign(&campaign);
        for code in [
            "school.invalid",
            "school.missing-scene",
            "school.missing-location",
            "school.missing-recipe",
        ] {
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code == code),
                "missing {code}"
            );
        }
    }

    #[test]
    fn cohort_fixture_validates_and_rejects_unattributed_points() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.exams.exams.clear();
        campaign.school =
            ron::from_str(include_str!("../tests/fixtures/academy-cohorts.ron")).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        campaign.school.classes[0].attendance_points[0]
            .reason
            .clear();
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "school.invalid")
        );
    }

    #[test]
    fn training_fixture_validates_features_thresholds_and_awards() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.exams.exams.clear();
        campaign.school =
            ron::from_str(include_str!("../tests/fixtures/academy-training.ron")).unwrap();
        assert!(validate_campaign(&campaign).is_empty());
        campaign.school.training[0].threshold = 0;
        campaign.school.training[0].feature = ContentId::new("test.feature.missing").unwrap();
        campaign.school.classes[0].training_awards[0].points = 0;
        let diagnostics = validate_campaign(&campaign);
        for code in ["school.invalid", "school.missing-feature"] {
            assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == code));
        }
    }

    #[test]
    fn timed_quest_fixture_requires_a_world_clock_and_valid_metadata() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.quests =
            ron::from_str(include_str!("../tests/fixtures/academy-timed-quests.ron")).unwrap();
        assert!(
            !validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code.starts_with("quest."))
        );
        campaign.world.starting_location = None;
        campaign.quests.quests[0].deadline_minute = Some(0);
        let diagnostics = validate_campaign(&campaign);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "quest.missing-clock")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "quest.invalid")
        );
    }

    #[test]
    fn campaign_validation_reports_dangling_quest_references_and_duplicate_ids() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let fixture = include_str!("../tests/fixtures/academy-quests.ron")
            .replace("academy.scene.arrival", "academy.scene.missing-start")
            .replace("academy.scene.duel", "academy.scene.missing-completion")
            .replace("objective: \"find-stair\"", "objective: \"missing-objective\"")
            .replace("academy.quest.field-notes", "academy.quest.practice-ring")
            .replace(
                "LearnRecipe(recipe: \"academy.recipe.mending-tonic\")",
                "LearnRecipe(recipe: \"academy.recipe.missing\"), AwardExperience(reward: \"academy.xp.missing\")",
            );
        campaign.quests = ron::from_str(&fixture).unwrap();
        let diagnostics = validate_campaign(&campaign);
        for (code, detail) in [
            ("quest.duplicate-id", "academy.quest.practice-ring"),
            ("quest.invalid", "missing-objective"),
            ("quest.missing-scene", "missing-start"),
            ("quest.missing-scene", "missing-completion"),
            ("quest.missing-recipe", "academy.recipe.missing"),
            ("quest.missing-experience-award", "academy.xp.missing"),
        ] {
            assert!(
                diagnostics.iter().any(|diagnostic| {
                    diagnostic.code == code
                        && diagnostic.message.contains(detail)
                        && diagnostic
                            .path
                            .as_ref()
                            .is_some_and(|path| path.ends_with("quests.ron"))
                }),
                "missing {code} for {detail}"
            );
        }
    }

    #[test]
    fn duel_movement_requires_an_opponent_and_valid_initial_separation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        for remove_opponent in [true, false] {
            let mut campaign = load_campaign(&root).unwrap();
            let duel = campaign
                .scenes
                .iter_mut()
                .flat_map(|scene| &mut scene.choices)
                .find_map(|choice| choice.combat.as_mut())
                .unwrap();
            if remove_opponent {
                duel.opponent = None;
            } else {
                duel.opponent.as_mut().unwrap().distance_feet = 121;
            }
            assert!(
                validate_campaign(&campaign)
                    .iter()
                    .any(|diagnostic| { diagnostic.code == "scene.invalid-duel-movement" })
            );
        }
    }

    #[test]
    fn duel_held_objects_require_nonblank_titles_and_unique_ids() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.combat.as_mut())
            .unwrap();
        let id = ContentId::new("test.object.opponent-wand").unwrap();
        duel.enemy_held_objects = vec![
            storyforge_core::HeldDuelObject {
                inventory_item: None,
                id: id.clone(),
                title: "  ".to_owned(),
                disarm_advantage_expires_after_round: None,
            },
            storyforge_core::HeldDuelObject {
                inventory_item: None,
                id,
                title: "Duplicate wand".to_owned(),
                disarm_advantage_expires_after_round: None,
            },
        ];

        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "combat.invalid-setup"
                && diagnostic.message.contains("invalid duel setup")
        }));
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.combat.as_mut())
            .unwrap();
        duel.enemy_held_objects[0].inventory_item =
            Some(ContentId::new("test.item.missing").unwrap());
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| { diagnostic.code == "combat.invalid-held-object-item" })
        );
    }

    #[test]
    fn duel_damage_resistances_must_not_repeat_a_damage_type() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.combat.as_mut())
            .unwrap();
        let fire = storyforge_core::ContentId::new("ww.damage.fire").unwrap();
        duel.enemy_damage_resistances = vec![fire.clone(), fire];

        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| { diagnostic.code == "scene.duplicate-duel-damage-resistance" })
        );
    }

    #[test]
    fn duel_damage_immunities_must_not_repeat_a_damage_type() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.combat.as_mut())
            .unwrap();
        let fire = storyforge_core::ContentId::new("ww.damage.fire").unwrap();
        duel.enemy_damage_immunities = vec![fire.clone(), fire];

        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| { diagnostic.code == "scene.duplicate-duel-damage-immunity" })
        );
    }

    #[test]
    fn rest_interruptions_require_standalone_choices_and_valid_durations() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| {
                choice
                    .combat
                    .as_ref()
                    .is_some_and(|duel| duel.rest_interruption.is_some())
            })
            .unwrap();
        choice
            .combat
            .as_mut()
            .unwrap()
            .rest_interruption
            .as_mut()
            .unwrap()
            .minutes = 480;
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "scene.invalid-rest-interruption")
        );
    }

    #[test]
    fn duel_damage_vulnerabilities_must_not_repeat_a_damage_type() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.combat.as_mut())
            .unwrap();
        let fire = storyforge_core::ContentId::new("ww.damage.fire").unwrap();
        duel.enemy_damage_vulnerabilities = vec![fire.clone(), fire];

        assert!(
            validate_campaign(&campaign).iter().any(|diagnostic| {
                diagnostic.code == "scene.duplicate-duel-damage-vulnerability"
            })
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test exercises hostile-spell catalog, target, area, and save-fact validation together"
    )]
    fn hostile_spell_action_checks_catalog_level_target_membership_and_area_facts() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let scene_index = campaign
            .scenes
            .iter()
            .position(|scene| scene.choices.iter().any(|choice| choice.combat.is_some()))
            .unwrap();
        let choice_index = campaign.scenes[scene_index]
            .choices
            .iter()
            .position(|choice| choice.combat.is_some())
            .unwrap();

        let missing_spell = storyforge_core::ContentId::new("test.missing-spell").unwrap();
        campaign.scenes[scene_index].choices[choice_index]
            .combat
            .as_mut()
            .unwrap()
            .enemy_spell_action = Some(Box::new(DuelHostileSpellAction {
            spell: missing_spell,
            cast_level: 1,
            caster_level: 1,
            save_dc: 14,
            spell_attack_bonus: None,
            spellcasting_ability_modifier: None,
            directly_targeted: vec![CombatTarget::Player],
            area_targets: Vec::new(),
        }));
        let missing = validate_campaign(&campaign);
        assert!(
            missing
                .iter()
                .any(|diagnostic| { diagnostic.code == "combat.missing-hostile-spell" })
        );

        let spell = campaign
            .ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| {
                let mut contains_area = false;
                let mut saves = BTreeSet::new();
                collect_hostile_spell_definition_rules(
                    spell,
                    spell.level,
                    1,
                    &mut contains_area,
                    &mut saves,
                ) && !saves.is_empty()
            })
            .expect("the campaign ruleset should contain a save-bearing spell")
            .clone();
        let mut contains_area = false;
        let mut save_abilities = BTreeSet::new();
        assert!(collect_hostile_spell_definition_rules(
            &spell,
            spell.level,
            1,
            &mut contains_area,
            &mut save_abilities,
        ));
        assert!(
            !save_abilities.is_empty(),
            "the spell should require a save"
        );

        let affected = vec![CombatTarget::Player, CombatTarget::Enemy];
        let duel = campaign.scenes[scene_index].choices[choice_index]
            .combat
            .as_mut()
            .unwrap();
        duel.enemy_saving_throw_modifiers.clear();
        duel.enemy_spell_action = Some(Box::new(DuelHostileSpellAction {
            spell: spell.id.clone(),
            cast_level: spell.level,
            caster_level: 1,
            save_dc: 14,
            spell_attack_bonus: None,
            spellcasting_ability_modifier: None,
            directly_targeted: if contains_area {
                Vec::new()
            } else {
                affected.clone()
            },
            area_targets: if contains_area { affected } else { Vec::new() },
        }));
        let missing_enemy_save = validate_campaign(&campaign);
        assert!(
            missing_enemy_save
                .iter()
                .any(|diagnostic| { diagnostic.code == "combat.missing-hostile-spell-enemy-save" })
        );

        campaign.scenes[scene_index].choices[choice_index]
            .combat
            .as_mut()
            .unwrap()
            .enemy_saving_throw_modifiers
            .extend(save_abilities.into_iter().map(|ability| (ability, 0)));
        let invalid_area = validate_campaign(&campaign);
        assert!(
            invalid_area.iter().all(|diagnostic| {
                diagnostic.code != "combat.missing-hostile-spell"
                    && diagnostic.code != "combat.invalid-hostile-spell-action"
                    && diagnostic.code != "combat.invalid-hostile-spell-area-membership"
                    && diagnostic.code != "combat.missing-hostile-spell-enemy-save"
            }),
            "valid catalog spell facts should pass hostile action validation: {invalid_area:?}"
        );

        campaign.scenes[scene_index].choices[choice_index]
            .combat
            .as_mut()
            .unwrap()
            .enemy_spell_action
            .as_mut()
            .unwrap()
            .save_dc = 31;
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| { diagnostic.code == "combat.invalid-hostile-spell-action" })
        );
        {
            let action = campaign.scenes[scene_index].choices[choice_index]
                .combat
                .as_mut()
                .unwrap()
                .enemy_spell_action
                .as_mut()
                .unwrap();
            action.save_dc = 14;
            action.caster_level = 21;
        }
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| { diagnostic.code == "combat.invalid-hostile-spell-action" })
        );
        {
            let action = campaign.scenes[scene_index].choices[choice_index]
                .combat
                .as_mut()
                .unwrap()
                .enemy_spell_action
                .as_mut()
                .unwrap();
            action.caster_level = 1;
            action.area_targets.push(CombatTarget::Player);
        }
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| { diagnostic.code == "combat.invalid-hostile-spell-action" })
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one regression covers both slot and caster-level scaling through campaign validation"
    )]
    fn hostile_spell_validation_uses_effects_at_the_authored_cast_level() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let campaign = load_campaign(&root).unwrap();
        let saving_throw = SpellEffect::SavingThrow {
            ability: ContentId::new("test.ability.dexterity").unwrap(),
            on_success: Vec::new(),
            on_failure: Vec::new(),
            half_damage_on_success: false,
            upcast: Vec::new(),
        };
        let mut spell = campaign.ruleset.catalog.spells[0].clone();
        spell.level = 1;
        spell.effects.clear();
        spell.cantrip_scaling.clear();
        spell.upcast = vec![SpellUpcastStep {
            slot_level: 2,
            additional_effects: vec![SpellEffect::Area {
                radius_feet: 10,
                radius_feet_per_slot_above: 0,
                push_non_center_on_failure_feet: None,
                effects: vec![saving_throw],
            }],
        }];
        let scene_id = ContentId::new("test.scene.hostile-spell").unwrap();
        let action = DuelHostileSpellAction {
            spell: spell.id.clone(),
            cast_level: 1,
            caster_level: 1,
            save_dc: 14,
            spell_attack_bonus: None,
            spellcasting_ability_modifier: None,
            directly_targeted: vec![CombatTarget::Player],
            area_targets: Vec::new(),
        };
        let mut diagnostics = Vec::new();
        validate_hostile_spell_action(
            &action,
            hostile_spell_context(
                &BTreeMap::new(),
                None,
                &[],
                std::slice::from_ref(&spell),
                &scene_id,
                "low-slot",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics.is_empty(),
            "base cast was rejected: {diagnostics:?}"
        );

        let high_cast = DuelHostileSpellAction {
            cast_level: 2,
            directly_targeted: Vec::new(),
            area_targets: vec![CombatTarget::Player, CombatTarget::Enemy],
            ..action.clone()
        };
        validate_hostile_spell_action(
            &high_cast,
            hostile_spell_context(
                &BTreeMap::new(),
                None,
                &[],
                std::slice::from_ref(&spell),
                &scene_id,
                "high-slot",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "combat.missing-hostile-spell-enemy-save" })
        );
        assert!(diagnostics.iter().all(|diagnostic| {
            diagnostic.code != "combat.invalid-hostile-spell-area-membership"
        }));

        let mut cantrip = spell;
        cantrip.level = 0;
        cantrip.upcast.clear();
        let scaled_damage = SpellEffect::Damage {
            dice: vec![storyforge_core::DiceGroup { count: 1, sides: 4 }],
            damage_type: ContentId::new("test.damage.fire").unwrap(),
            double_damage_to_magic_resistance: false,
        };
        cantrip.cantrip_scaling = vec![CantripScale {
            character_level: 5,
            additional_effects: vec![SpellEffect::Area {
                radius_feet: 10,
                radius_feet_per_slot_above: 0,
                push_non_center_on_failure_feet: None,
                effects: vec![SpellEffect::SavingThrow {
                    ability: ContentId::new("test.ability.dexterity").unwrap(),
                    on_success: vec![scaled_damage.clone()],
                    on_failure: vec![scaled_damage],
                    half_damage_on_success: true,
                    upcast: Vec::new(),
                }],
            }],
        }];
        let cantrip_action = DuelHostileSpellAction {
            spell: cantrip.id.clone(),
            cast_level: 0,
            caster_level: 1,
            save_dc: 14,
            spell_attack_bonus: None,
            spellcasting_ability_modifier: None,
            directly_targeted: vec![CombatTarget::Player],
            area_targets: Vec::new(),
        };
        diagnostics.clear();
        validate_hostile_spell_action(
            &cantrip_action,
            hostile_spell_context(
                &BTreeMap::new(),
                None,
                &[],
                std::slice::from_ref(&cantrip),
                &scene_id,
                "unscaled-cantrip",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics.is_empty(),
            "unscaled cantrip was rejected: {diagnostics:?}"
        );

        let scaled_cantrip = DuelHostileSpellAction {
            caster_level: 5,
            directly_targeted: Vec::new(),
            area_targets: vec![CombatTarget::Player, CombatTarget::Enemy],
            ..cantrip_action
        };
        validate_hostile_spell_action(
            &scaled_cantrip,
            hostile_spell_context(
                &BTreeMap::new(),
                None,
                &[],
                std::slice::from_ref(&cantrip),
                &scene_id,
                "scaled-cantrip",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "combat.missing-hostile-spell-enemy-save" })
        );

        let mut attack_spell = cantrip.clone();
        attack_spell.effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![SpellEffect::CastingAbilityDamage {
                dice: vec![storyforge_core::DiceGroup { count: 1, sides: 4 }],
                damage_type: ContentId::new("test.damage.force").unwrap(),
                ability_modifier_multiplier: 1,
                double_damage_to_magic_resistance: false,
            }],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        }];
        let attack_action = DuelHostileSpellAction {
            spell: attack_spell.id.clone(),
            cast_level: 0,
            caster_level: 1,
            save_dc: 14,
            spell_attack_bonus: None,
            spellcasting_ability_modifier: None,
            directly_targeted: vec![CombatTarget::Player],
            area_targets: Vec::new(),
        };
        diagnostics.clear();
        validate_hostile_spell_action(
            &attack_action,
            hostile_spell_context(
                &BTreeMap::new(),
                None,
                &[],
                std::slice::from_ref(&attack_spell),
                &scene_id,
                "unsupported-attack",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "combat.missing-hostile-spell-attack-bonus"
            })
        );
        let attack_action = DuelHostileSpellAction {
            spell_attack_bonus: Some(6),
            ..attack_action
        };
        diagnostics.clear();
        validate_hostile_spell_action(
            &attack_action,
            hostile_spell_context(
                &BTreeMap::new(),
                None,
                &[],
                std::slice::from_ref(&attack_spell),
                &scene_id,
                "supported-attack",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "combat.missing-hostile-spell-casting-ability-modifier"
            }),
            "modifier-based damage should require the enemy casting modifier: {diagnostics:?}"
        );
        let attack_action = DuelHostileSpellAction {
            spellcasting_ability_modifier: Some(4),
            ..attack_action
        };
        diagnostics.clear();
        validate_hostile_spell_action(
            &attack_action,
            hostile_spell_context(
                &BTreeMap::new(),
                None,
                &[],
                std::slice::from_ref(&attack_spell),
                &scene_id,
                "supported-attack",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics.is_empty(),
            "authored enemy attack and casting stats should support the hostile attack: {diagnostics:?}"
        );
    }

    #[test]
    fn hostile_spell_validation_requires_saves_for_a_legal_deflection_target() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let campaign = load_campaign(&root).unwrap();
        let mut spell = campaign.ruleset.catalog.spells[0].clone();
        spell.level = 1;
        spell.cantrip_scaling.clear();
        spell.upcast.clear();
        spell.effects = vec![SpellEffect::SavingThrow {
            ability: campaign.ruleset.catalog.abilities[0].id.clone(),
            on_success: Vec::new(),
            on_failure: Vec::new(),
            half_damage_on_success: false,
            upcast: Vec::new(),
        }];
        let action = DuelHostileSpellAction {
            spell: spell.id.clone(),
            cast_level: 1,
            caster_level: 1,
            save_dc: 14,
            spell_attack_bonus: None,
            spellcasting_ability_modifier: None,
            directly_targeted: vec![CombatTarget::Player],
            area_targets: Vec::new(),
        };
        let scene_id = ContentId::new("test.scene.hostile-spell-redirect").unwrap();
        let mut diagnostics = Vec::new();

        validate_hostile_spell_action(
            &action,
            hostile_spell_context(
                &BTreeMap::new(),
                Some(10),
                &campaign.ruleset.catalog.features,
                std::slice::from_ref(&spell),
                &scene_id,
                "redirect-in-range",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "combat.missing-hostile-spell-enemy-save")
        );

        diagnostics.clear();
        validate_hostile_spell_action(
            &action,
            hostile_spell_context(
                &BTreeMap::new(),
                Some(11),
                &campaign.ruleset.catalog.features,
                std::slice::from_ref(&spell),
                &scene_id,
                "redirect-out-of-range",
            ),
            &mut diagnostics,
        );
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| { diagnostic.code != "combat.missing-hostile-spell-enemy-save" })
        );
    }

    fn inventory_profile(stack_limit: Option<u32>) -> InventoryItemRules {
        InventoryItemRules {
            slot_cost: 1,
            stack_limit,
            quest_item: false,
            equipment_slot: None,
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        }
    }

    fn output(definition: ContentId, quality: ItemQuality) -> CraftedItemDefinition {
        CraftedItemDefinition {
            definition,
            charges: None,
            quality,
            custom_name: None,
        }
    }

    fn crafting_check() -> CraftingCheckDefinition {
        CraftingCheckDefinition {
            ability: Ability::Wisdom,
            skill: None,
            dc: 11,
            exceptional_margin: 5,
            mode: RollMode::Normal,
            modifier: 0,
        }
    }

    fn no_check_recipe(ingredient: ContentId, product: ContentId) -> RecipeDefinition {
        RecipeDefinition {
            id: ContentId::new("academy.recipe.tonic-without-check").expect("valid recipe ID"),
            ingredients: vec![IngredientRequirement {
                item: ingredient,
                quantity: 2,
            }],
            flawed: Vec::new(),
            standard: vec![output(product, ItemQuality::Standard)],
            exceptional: Vec::new(),
            check: None,
            duration_minutes: 0,
            required_location: None,
            required_tool: None,
            required_permission: None,
            deconstruction: None,
            ingredient_quality: None,
        }
    }

    #[test]
    fn campaign_validation_reports_loot_item_scene_and_table_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        campaign.loot = LootCatalog {
            tables: vec![LootTable {
                id: ContentId::new("academy.loot.table.fixture").expect("valid table ID"),
                entries: vec![LootEntry {
                    id: ContentId::new("academy.loot.entry.fixture").expect("valid entry ID"),
                    weight: 1,
                    rewards: vec![LootReward::Stack {
                        item: ContentId::new("academy.item.missing").expect("valid item ID"),
                        quantity: 1,
                        required_quest_reward: false,
                    }],
                }],
            }],
            containers: vec![LootContainer {
                id: ContentId::new("academy.loot.container.fixture").expect("valid container ID"),
                scene: ContentId::new("academy.scene.missing").expect("valid scene ID"),
                table: ContentId::new("academy.loot.table.missing").expect("valid table ID"),
            }],
        };

        let codes = validate_campaign(&campaign)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();

        assert!(codes.contains(&"loot.missing-item"));
        assert!(codes.contains(&"loot.missing-scene"));
        assert!(codes.contains(&"loot.missing-table"));
    }

    #[test]
    fn campaign_validation_rejects_invalid_disguise_inspections() {
        use storyforge_core::SceneEffect;

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| {
                choice
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, SceneEffect::InspectDrasticDisguise { .. }))
            })
            .unwrap();
        if let SceneEffect::InspectDrasticDisguise {
            condition, name, ..
        } = &mut choice.effects[0]
        {
            *condition = ContentId::new("test.condition.missing").unwrap();
            *name = " ".into();
        }
        choice.target = Some(ContentId::new("academy.scene.arrival").unwrap());
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "scene.invalid-disguise-inspection")
        );
    }

    #[test]
    fn campaign_validation_rejects_invalid_cipher_definitions_and_grants() {
        use storyforge_core::SceneEffect;

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| {
                choice
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, SceneEffect::DiscoverCipher { .. }))
            })
            .unwrap();
        for effect in &mut choice.effects {
            if let SceneEffect::DiscoverCipher { cipher } = effect {
                cipher.ability = ContentId::new("test.ability.missing").unwrap();
            }
        }
        choice.effects.push(SceneEffect::GrantCipherAccess {
            cipher: ContentId::new("academy.cipher.gate-note").unwrap(),
            method: storyforge_core::CipherAccess::IntelligenceCheck,
        });
        assert_eq!(
            validate_campaign(&campaign)
                .iter()
                .filter(|diagnostic| diagnostic.code == "scene.invalid-cipher")
                .count(),
            2
        );
    }

    #[test]
    fn campaign_validation_requires_a_supported_cipher_reveal_spell() {
        use storyforge_core::{CipherAccess, SceneEffect};

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let choice = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find(|choice| {
                choice.effects.iter().any(|effect| {
                    matches!(effect,
                        SceneEffect::DiscoverCipher { cipher } if cipher.reveal_spell.is_some()
                    )
                })
            })
            .unwrap();
        for effect in &mut choice.effects {
            if let SceneEffect::DiscoverCipher { cipher } = effect {
                cipher.reveal_spell = Some(ContentId::new("test.spell.missing").unwrap());
            }
        }
        choice.effects.push(SceneEffect::GrantCipherAccess {
            cipher: ContentId::new("academy.cipher.sealed-note").unwrap(),
            method: CipherAccess::Magic,
        });
        assert_eq!(
            validate_campaign(&campaign)
                .iter()
                .filter(|diagnostic| diagnostic.code == "scene.invalid-cipher")
                .count(),
            2
        );
    }

    #[test]
    fn campaign_validation_rejects_scene_effects_that_teach_missing_recipes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let choice = campaign
            .scenes
            .iter_mut()
            .find_map(|scene| scene.choices.first_mut())
            .expect("academy campaign should define a scene choice");
        choice
            .effects
            .push(storyforge_core::SceneEffect::LearnRecipe {
                recipe: ContentId::new("academy.recipe.missing").expect("valid recipe ID"),
            });

        assert!(
            validate_campaign(&campaign)
                .into_iter()
                .any(|diagnostic| diagnostic.code == "scene.missing-recipe")
        );
    }

    #[test]
    fn campaign_validation_rejects_an_unknown_scene_xp_reward() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.ruleset.catalog.experience.awards.clear();
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.missing-experience-award"
                && diagnostic.message.contains("academy.xp.brass-seal")
        }));
    }

    #[test]
    fn campaign_validation_rejects_an_unknown_skill_on_scene_check() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let check = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.check.as_mut())
            .expect("academy should define a scene ability check");
        check.skill = Some(ContentId::new("ww.skill.missing").expect("valid skill ID"));

        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.missing-check-skill"
                && diagnostic.message.contains("ww.skill.missing")
        }));
    }

    #[test]
    fn campaign_validation_rejects_invalid_stealth_destinations() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/shattered-observatory");
        let mut campaign = load_campaign(&root).unwrap();
        let check = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| {
                choice
                    .check
                    .as_mut()
                    .filter(|check| check.stealth.is_some())
            })
            .unwrap();
        check.stealth.as_mut().unwrap().partial_target =
            ContentId::new("test.scene.missing").unwrap();
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.missing-check-target"
                && diagnostic.message.contains("test.scene.missing")
        }));
        let check = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| {
                choice
                    .check
                    .as_mut()
                    .filter(|check| check.stealth.is_some())
            })
            .unwrap();
        check.success_target = check.failure_target.clone();
        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| { diagnostic.code == "scene.invalid-stealth-opening" })
        );
    }

    #[test]
    fn campaign_validation_rejects_stack_rewards_for_unique_items() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let definition = campaign
            .ruleset
            .catalog
            .items
            .first_mut()
            .expect("academy ruleset defines items");
        definition.inventory = Some(storyforge_core::InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: None,
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        });
        campaign.loot = LootCatalog {
            tables: vec![LootTable {
                id: ContentId::new("academy.loot.table.fixture").expect("valid table ID"),
                entries: vec![LootEntry {
                    id: ContentId::new("academy.loot.entry.fixture").expect("valid entry ID"),
                    weight: 1,
                    rewards: vec![LootReward::Stack {
                        item: definition.id.clone(),
                        quantity: 1,
                        required_quest_reward: false,
                    }],
                }],
            }],
            containers: Vec::new(),
        };

        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "loot.reward-kind-mismatch")
        );
    }

    #[test]
    fn campaign_validation_reports_runtime_shop_and_recipe_reference_errors() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let item_without_profile = campaign.ruleset.catalog.items[0].id.clone();
        let missing_item = ContentId::new("academy.item.missing").expect("valid item ID");
        let missing_location =
            ContentId::new("academy.location.missing").expect("valid location ID");
        let product = ShopProductDefinition {
            item: item_without_profile.clone(),
            required_option: Some(
                ContentId::new("academy.option.missing").expect("valid option ID"),
            ),
            stock: 3,
            base_unit_price: Money::new(5).expect("test price is nonnegative"),
            modifiers: PriceModifiers::default(),
            buyback: Some(BuybackDefinition {
                base_unit_price: Money::new(2).expect("buyback price is nonnegative"),
                modifiers: PriceModifiers::default(),
            }),
        };
        campaign.shops = ShopCatalog {
            shops: vec![ShopDefinition {
                id: ContentId::new("academy.shop.invalid").expect("valid shop ID"),
                title: "  ".to_owned(),
                location: missing_location.clone(),
                products: vec![
                    ShopProductDefinition {
                        item: missing_item.clone(),
                        required_option: None,
                        ..product.clone()
                    },
                    product.clone(),
                    product,
                ],
            }],
        };
        campaign.recipes = RecipeCatalog {
            recipes: vec![RecipeDefinition {
                id: ContentId::new("academy.recipe.invalid").expect("valid recipe ID"),
                ingredients: vec![
                    IngredientRequirement {
                        item: missing_item.clone(),
                        quantity: 1,
                    },
                    IngredientRequirement {
                        item: item_without_profile,
                        quantity: 1,
                    },
                ],
                flawed: vec![output(missing_item.clone(), ItemQuality::Flawed)],
                standard: vec![output(missing_item.clone(), ItemQuality::Standard)],
                exceptional: vec![output(missing_item, ItemQuality::Exceptional)],
                check: Some(CraftingCheckDefinition {
                    skill: Some(
                        ContentId::new("academy.skill.missing").expect("valid missing skill ID"),
                    ),
                    ..crafting_check()
                }),
                duration_minutes: 30,
                required_location: Some(missing_location),
                required_tool: Some(
                    ContentId::new("academy.item.missing-tool").expect("valid missing tool ID"),
                ),
                required_permission: None,
                deconstruction: None,
                ingredient_quality: Some(storyforge_core::IngredientQualityProfile {
                    skill_proficiency: ContentId::new("academy.skill.missing-quality")
                        .expect("valid missing quality skill ID"),
                    tool_proficiency: ContentId::new("academy.item.missing-quality-tool")
                        .expect("valid missing quality tool ID"),
                }),
            }],
        };

        let codes = validate_campaign(&campaign)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();

        for code in [
            "shop.empty-title",
            "shop.missing-location",
            "shop.duplicate-product",
            "shop.missing-required-option",
            "shop.missing-item",
            "shop.item-without-inventory-profile",
            "recipe.missing-item",
            "recipe.item-without-inventory-profile",
            "recipe.missing-skill",
            "recipe.missing-location",
            "recipe.missing-tool",
            "recipe.missing-quality-skill",
            "recipe.missing-quality-tool",
        ] {
            assert!(codes.contains(&code), "expected diagnostic {code}");
        }
    }

    #[test]
    fn valid_runtime_shop_and_recipe_build_core_rules() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let item_ids = campaign
            .ruleset
            .catalog
            .items
            .iter()
            .take(4)
            .map(|item| item.id.clone())
            .collect::<Vec<_>>();
        assert_eq!(item_ids.len(), 4, "fixture needs four item definitions");
        for (index, item) in campaign
            .ruleset
            .catalog
            .items
            .iter_mut()
            .take(4)
            .enumerate()
        {
            item.inventory = Some(inventory_profile((index == 0).then_some(10)));
        }
        let location = campaign
            .world
            .locations
            .first()
            .expect("Academy defines a world location")
            .id
            .clone();
        let shop_id = ContentId::new("academy.shop.apothecary").expect("valid shop ID");
        campaign.shops = ShopCatalog {
            shops: vec![ShopDefinition {
                id: shop_id.clone(),
                title: "Academy Apothecary".to_owned(),
                location,
                products: vec![ShopProductDefinition {
                    item: item_ids[0].clone(),
                    required_option: None,
                    stock: 4,
                    base_unit_price: Money::new(7).expect("price is nonnegative"),
                    modifiers: PriceModifiers::default(),
                    buyback: None,
                }],
            }],
        };
        campaign.recipes = RecipeCatalog {
            recipes: vec![
                RecipeDefinition {
                    id: ContentId::new("academy.recipe.tonic").expect("valid recipe ID"),
                    ingredients: vec![IngredientRequirement {
                        item: item_ids[0].clone(),
                        quantity: 2,
                    }],
                    flawed: vec![output(item_ids[1].clone(), ItemQuality::Flawed)],
                    standard: vec![output(item_ids[2].clone(), ItemQuality::Standard)],
                    exceptional: vec![output(item_ids[3].clone(), ItemQuality::Exceptional)],
                    check: Some(crafting_check()),
                    duration_minutes: 30,
                    required_location: None,
                    required_tool: None,
                    required_permission: None,
                    deconstruction: None,
                    ingredient_quality: None,
                },
                no_check_recipe(item_ids[0].clone(), item_ids[2].clone()),
            ],
        };

        let diagnostics = validate_campaign(&campaign);
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| !diagnostic.code.starts_with("shop.")
                    && !diagnostic.code.starts_with("recipe.")),
            "valid commerce content should pass its validators: {diagnostics:?}"
        );
        let runtime_shops = campaign.runtime_shops().expect("shop should build");
        assert_eq!(runtime_shops[0].id(), &shop_id);
        assert_eq!(
            runtime_shops[0]
                .quote_buy(&item_ids[0], 2)
                .expect("configured product should be purchasable")
                .total(),
            Money::new(14).unwrap()
        );
        let runtime_crafting = campaign
            .crafting_rules()
            .expect("checked and deterministic recipes should build core rules");
        let no_check_recipe =
            ContentId::new("academy.recipe.tonic-without-check").expect("valid recipe ID");
        assert!(
            runtime_crafting
                .recipe(&no_check_recipe)
                .is_some_and(|recipe| recipe.check.is_none())
        );
    }
}
