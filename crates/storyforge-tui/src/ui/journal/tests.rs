use std::path::Path;

use storyforge_core::{
    Ability, CharacterAggregate, ContentId, CraftingCheckResult, DiceGroup, DiceRoll,
    DiceRollRequest, GameEngine, GameEvent, GameState, ItemInstance, ItemInstanceId, ItemQuality,
    MagicRules, PotionDeconstructionResolution, RollMode, RolledDie, WorldState,
};

use crate::app::{App, JournalTab};

use super::memory_journal;

fn id(value: &str) -> ContentId {
    ContentId::new(value).expect("valid content ID")
}

fn deconstruction_event(recipe: ContentId) -> GameEvent {
    GameEvent::PotionDeconstructed(Box::new(PotionDeconstructionResolution {
        item: ItemInstance {
            instance_id: ItemInstanceId(1),
            definition_id: id("ww.item.finished-potion"),
            charges: None,
            quality: ItemQuality::Standard,
            custom_name: None,
        },
        slot_level: 1,
        check: CraftingCheckResult {
            ability: Ability::Intelligence,
            skill: Some(id("ww.skill.potion_making")),
            dc: 12,
            dice: DiceRoll {
                request: DiceRollRequest {
                    label: "Recipe analysis".to_owned(),
                    dice: vec![DiceGroup {
                        count: 1,
                        sides: 20,
                    }],
                    modifier: 0,
                    mode: RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                dice: vec![RolledDie {
                    sides: 20,
                    value: 17,
                    kept: true,
                }],
                total: 17,
            },
            foresight_index: None,
            modifier: 0,
            total: 17,
        },
        learned_recipe: Some(recipe),
    }))
}

#[test]
fn memories_journal_displays_a_recipe_learned_by_potion_deconstruction() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = storyforge_content::load_campaign(&pack).expect("the Academy campaign loads");
    let recipe = id("ww.recipe.memory-potion");
    let mut state = GameState::new(campaign.manifest.entry_scene.clone());
    let mut world = WorldState::new(
        campaign.world.locations[0].id.clone(),
        campaign.world.locations[0].can_rest,
        Vec::new(),
    );
    world.clock.total_minutes = 15;
    state.world = Some(world);
    state.known_recipes.insert(recipe.clone());
    state.event_log.push(deconstruction_event(recipe));
    let mut character = CharacterAggregate::new(
        campaign.ruleset.manifest.id.clone(),
        campaign.ruleset.fingerprint.clone(),
    );
    character.features.insert(id("ww.feature.feat.keen-mind"));
    state.character = Some(character);

    let engine = GameEngine::new_with_crafting_rules(
        state,
        42,
        campaign
            .ruleset
            .inventory_rules()
            .expect("the campaign inventory rules load"),
        campaign.ruleset.catalog.clone(),
        campaign.loot_rules().expect("the campaign loot rules load"),
        MagicRules::default(),
        campaign
            .crafting_rules()
            .expect("the campaign crafting rules load"),
    );
    let app = App {
        engine,
        campaign: Some(campaign),
        journal_tab: JournalTab::Memories,
        ..App::default()
    };

    let journal = memory_journal(&app);

    assert!(journal.contains("Learned recipe · Memory Potion"));
    assert!(journal.contains("Requires"));
    assert!(journal.contains("Galanthus Nivalis"));
}
