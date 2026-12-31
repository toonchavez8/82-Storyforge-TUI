use std::collections::{BTreeMap, BTreeSet};

use storyforge_core::{
    AtomicEffect, CombatTarget, DuelHostileSpellAction, QuestCondition, SceneCondition,
    SceneEffect, SpellDefinition, SpellEffect,
};

use crate::{
    CreationShopKind, Diagnostic, LoadedCampaign, Severity, schema_version, validate_ruleset,
};

mod index;
mod inventory;
mod markets;
mod progression;
mod quests;
mod scene_rules;
mod scenes;
mod school;
mod social;
mod tactics;
mod world;

use progression::validate_campaign_progression;
use quests::validate_quests;
#[cfg(test)]
use scene_rules::{
    HostileSpellActionValidation, collect_hostile_spell_definition_rules,
    validate_hostile_spell_action,
};
use school::{validate_exams, validate_puzzles, validate_school};
use social::{
    validate_companion_world, validate_companions, validate_factions, validate_relationships,
    validate_secrets,
};

/// Validates a fully loaded campaign and returns every issue that was found.
///
/// Validation intentionally collects all problems instead of stopping at the
/// first one. This gives campaign authors a complete report so they can fix
/// multiple issues in a single iteration.
#[must_use]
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

    let scene_ids = index::validate(campaign, &mut diagnostics);
    validate_links(campaign, &scene_ids, &mut diagnostics);
    let recipe_ids = inventory::validate(campaign, &scene_ids, &mut diagnostics);
    markets::validate(campaign, &scene_ids, &mut diagnostics);
    world::validate(campaign, &scene_ids, &mut diagnostics);
    scenes::validate(campaign, &scene_ids, &recipe_ids, &mut diagnostics);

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

fn validate_links(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_quests(campaign, scene_ids, diagnostics);
    validate_school(campaign, scene_ids, diagnostics);
    validate_puzzles(campaign, diagnostics);
    validate_exams(campaign, diagnostics);
    validate_relationships(campaign, scene_ids, diagnostics);
    validate_factions(campaign, scene_ids, diagnostics);
    diagnostics.extend(crate::region_validation::validate(campaign));
    validate_companions(campaign, scene_ids, diagnostics);
    validate_companion_world(campaign, scene_ids, diagnostics);
    validate_secrets(campaign, scene_ids, diagnostics);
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
    fn duel_relationship_actor_must_be_an_authored_veela_target() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        {
            let duel = campaign
                .scenes
                .iter_mut()
                .flat_map(|scene| &mut scene.choices)
                .find_map(|choice| choice.combat.as_mut())
                .expect("academy fixture has a duel");
            duel.enemy_relationship_actor =
                Some(ContentId::new("academy.actor.not-authored").expect("valid actor ID"));
        }
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.invalid-duel-relationship-actor"
                && diagnostic.message.contains("academy.actor.not-authored")
        }));

        {
            let duel = campaign
                .scenes
                .iter_mut()
                .flat_map(|scene| &mut scene.choices)
                .find_map(|choice| choice.combat.as_mut())
                .expect("academy fixture has a duel");
            duel.enemy_relationship_actor =
                Some(ContentId::new("academy.actor.iren").expect("valid actor ID"));
        }
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.invalid-duel-relationship-actor"
                && diagnostic.message.contains("academy.actor.iren")
        }));
    }

    fn additional_opponent_definition(
        primary: storyforge_core::DuelOpponent,
    ) -> storyforge_core::DuelOpponentDefinition {
        storyforge_core::DuelOpponentDefinition {
            id: storyforge_core::OpponentId(7),
            name: "Second practice shade".to_owned(),
            hit_points: 12,
            armor_class: 13,
            attack: storyforge_core::DuelOpponentAttack {
                attack_bonus: 3,
                damage: storyforge_core::DiceRollRequest {
                    label: "second shade damage".to_owned(),
                    dice: vec![storyforge_core::DiceGroup { count: 1, sides: 4 }],
                    modifier: 2,
                    mode: storyforge_core::RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
            },
            movement_speed_feet: 30,
            attack_range_feet: 5,
            position_feet: i32::from(primary.distance_feet),
            targeting: primary,
            saving_throw_modifiers: BTreeMap::new(),
            identical_to: None,
        }
    }

    #[test]
    fn additional_opponent_roster_rejects_duplicate_stable_ids() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| {
                choice
                    .combat
                    .as_mut()
                    .filter(|duel| duel.opponent.is_some())
            })
            .expect("academy fixture has a duel with a primary opponent");
        let primary = duel.opponent.expect("selected duel has an opponent");
        let definition = additional_opponent_definition(primary);
        duel.additional_opponents = vec![definition.clone()];
        assert!(duel.has_valid_additional_opponents());
        duel.additional_opponents = vec![definition.clone(), definition];

        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.invalid-opponent-roster"
                && diagnostic.message.contains("additional-opponent roster")
        }));
    }

    #[test]
    fn identical_beast_links_require_stable_beast_targets() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| {
                choice
                    .combat
                    .as_mut()
                    .filter(|duel| duel.opponent.is_some())
            })
            .expect("academy fixture has a duel with a primary opponent");
        let primary = duel
            .opponent
            .as_mut()
            .expect("the selected duel has an opponent");
        primary.kind = storyforge_core::DuelCreatureKind::Beast;
        let mut first = additional_opponent_definition(*primary);
        first.id = storyforge_core::OpponentId(7);
        first.targeting.kind = storyforge_core::DuelCreatureKind::Beast;
        first.identical_to = Some(storyforge_core::CombatTarget::Enemy);
        let mut second = additional_opponent_definition(*primary);
        second.id = storyforge_core::OpponentId(8);
        second.targeting.kind = storyforge_core::DuelCreatureKind::Beast;
        second.identical_to = Some(storyforge_core::CombatTarget::AdditionalOpponent(
            storyforge_core::OpponentId(7),
        ));
        duel.additional_opponents = vec![first, second.clone()];

        assert!(duel.has_valid_identical_beast_groups());
        assert!(duel.are_identical_beasts(
            storyforge_core::CombatTarget::Enemy,
            storyforge_core::CombatTarget::AdditionalOpponent(storyforge_core::OpponentId(8)),
        ));

        second.identical_to = Some(storyforge_core::CombatTarget::AdditionalOpponent(
            storyforge_core::OpponentId(8),
        ));
        duel.additional_opponents[1] = second;
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.invalid-opponent-roster"
                && diagnostic.message.contains("invalid identical-beast group")
        }));
    }

    #[test]
    fn additional_opponent_roster_rejects_unknown_saving_throw_abilities() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| {
                choice
                    .combat
                    .as_mut()
                    .filter(|duel| duel.opponent.is_some())
            })
            .expect("academy fixture has a duel with a primary opponent");
        let primary = duel.opponent.expect("selected duel has an opponent");
        let mut definition = additional_opponent_definition(primary);
        definition.saving_throw_modifiers.insert(
            ContentId::new("test.ability.unknown").expect("valid content ID"),
            2,
        );
        duel.additional_opponents.push(definition);

        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.invalid-opponent-roster"
                && diagnostic
                    .message
                    .contains("unknown opponent saving-throw ability")
        }));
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
    fn duel_unattended_objects_require_nonblank_titles_and_unique_ids() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.combat.as_mut())
            .unwrap();
        let id = ContentId::new("test.object.unattended-lantern").unwrap();
        let object = storyforge_core::HeldDuelObject {
            inventory_item: None,
            id: id.clone(),
            title: "  ".to_owned(),
            disarm_advantage_expires_after_round: None,
        };
        duel.initial_dropped_objects = vec![storyforge_core::DroppedDuelObject {
            object,
            distance_from_enemy_feet: 0,
            direction: storyforge_core::DuelObjectDirection::AtFeet,
            blocked_by_opaque_covering: false,
            player_item: None,
        }];
        assert!(!duel.has_valid_initial_dropped_objects());

        duel.initial_dropped_objects[0].object.title = "Practice Lantern".to_owned();
        duel.initial_dropped_objects
            .push(storyforge_core::DroppedDuelObject {
                object: storyforge_core::HeldDuelObject {
                    inventory_item: None,
                    id,
                    title: "Duplicate lantern".to_owned(),
                    disarm_advantage_expires_after_round: None,
                },
                distance_from_enemy_feet: 5,
                direction: storyforge_core::DuelObjectDirection::AwayFromPlayer,
                blocked_by_opaque_covering: false,
                player_item: None,
            });

        assert!(!duel.has_valid_initial_dropped_objects());
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "combat.invalid-setup"
                && diagnostic.message.contains("invalid duel setup")
        }));
    }

    #[test]
    fn duel_initial_unattended_objects_accept_a_valid_axis_position() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        let duel = campaign
            .scenes
            .iter_mut()
            .flat_map(|scene| &mut scene.choices)
            .find_map(|choice| choice.combat.as_mut())
            .unwrap();
        duel.initial_dropped_objects = vec![storyforge_core::DroppedDuelObject {
            object: storyforge_core::HeldDuelObject {
                inventory_item: None,
                id: ContentId::new("test.object.unattended-lantern").unwrap(),
                title: "Practice Lantern".to_owned(),
                disarm_advantage_expires_after_round: None,
            },
            distance_from_enemy_feet: 5,
            direction: storyforge_core::DuelObjectDirection::AwayFromPlayer,
            blocked_by_opaque_covering: false,
            player_item: None,
        }];

        assert!(duel.has_valid_initial_dropped_objects());
        assert!(!validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "combat.invalid-setup"
                && diagnostic.message.contains("invalid duel setup")
        }));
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
            on_miss: Vec::new(),
            half_damage_on_miss: false,
            merge_upcast_damage_with_base: false,
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            on_miss_upcast: Vec::new(),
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
