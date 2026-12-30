use std::{collections::BTreeSet, path::Path};

use ratatui::{Terminal, backend::TestBackend};
use storyforge_core::{
    Ability, AssignmentStatus, AtomicEffect, CharacterAggregate, CompanionWorldChanges,
    CompanionWorldCommand, CompanionWorldEvent, ContentId, CraftingCheckResult, CreatureDirection,
    CreatureLocation, CreatureSize, CreatureTrackKind, CreatureTracks, DiceGroup, DiceRoll,
    DiceRollRequest, DowntimeAssignment, DowntimeSummary, FeatureDefinition, GameEngine, GameEvent,
    GameState, HuntedTracking, ItemInstance, ItemInstanceId, ItemQuality, MagicRules,
    PotionDeconstructionResolution, ResidenceDefinition, RollMode, RolledDie, SummaryUpdate,
    WorldState,
};

use crate::app::{App, JournalTab};

use super::memory_journal;

fn id(value: &str) -> ContentId {
    ContentId::new(value).expect("valid content ID")
}

fn rendered_journal_text(app: &App) -> String {
    let backend = TestBackend::new(120, 40);
    let mut terminal = Terminal::new(backend).expect("the test terminal initializes");
    terminal
        .draw(|frame| super::render_journal_screen(frame, frame.area(), app))
        .expect("the journal renders");
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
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

#[test]
fn memories_journal_displays_studied_tracks_and_sensed_locations() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = storyforge_content::load_campaign(&pack).expect("the Academy campaign loads");
    let creature = id("ww.creature.mooncalf");
    let scene = campaign.manifest.entry_scene.clone();
    let scene_title = campaign
        .scene(&scene)
        .expect("the entry scene exists")
        .title
        .clone();
    let tracks = CreatureTracks {
        creature: creature.clone(),
        name: "Mooncalf".to_owned(),
        kind: CreatureTrackKind::Beast,
        size: CreatureSize::Medium,
        speed_feet: 20,
    };
    let mut state = GameState::new(scene.clone());
    let mut world = WorldState::new(
        campaign.world.locations[0].id.clone(),
        campaign.world.locations[0].can_rest,
        Vec::new(),
    );
    world.clock.total_minutes = 10;
    state.world = Some(world);
    state.hunted_creature = Some(tracks.clone());
    state.hunted_tracking = Some(HuntedTracking {
        creature: creature.clone(),
        scene: scene.clone(),
        sensed: Some(CreatureLocation {
            direction: CreatureDirection::North,
            distance_feet: 20,
        }),
    });
    state.event_log = vec![
        GameEvent::SceneChoiceResolved {
            choice_id: "study-mooncalf-tracks".to_owned(),
        },
        GameEvent::CreatureTracksStudied {
            tracks: Box::new(tracks),
            previous_hunted: None,
            mark_hunted: true,
        },
        GameEvent::ClockAdvanced { minutes: 10 },
        GameEvent::HuntedCreatureTrackingStarted {
            tracking: Box::new(HuntedTracking {
                creature,
                scene,
                sensed: Some(CreatureLocation {
                    direction: CreatureDirection::North,
                    distance_feet: 20,
                }),
            }),
        },
    ];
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

    assert!(journal.contains("Studied tracks · Mooncalf [Day 1 00:10]"));
    assert!(journal.contains("Beast · Medium · 20 ft"));
    assert!(journal.contains(&format!(
        "Mooncalf sensed north · 20 ft at {scene_title} [Day 1 00:10]"
    )));
    let screen = rendered_journal_text(&app);
    assert!(screen.contains("Studied tracks · Mooncalf"), "{screen}");
    assert!(screen.contains("Mooncalf sensed north"), "{screen}");
}

#[test]
fn memories_journal_displays_a_received_residence_invitation() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = storyforge_content::load_campaign(&pack).expect("the Academy campaign loads");
    let residence_id = id("academy.residence.iren");
    let occupant = id("academy.actor.iren");
    let residence = ResidenceDefinition {
        id: residence_id.clone(),
        occupants: BTreeSet::from([occupant.clone()]),
        invitation_feature: id("ww.feature.feat.vampirism"),
    };
    let mut state = GameState::new(campaign.manifest.entry_scene.clone());
    let mut world = WorldState::new(
        campaign.world.locations[0].id.clone(),
        campaign.world.locations[0].can_rest,
        Vec::new(),
    );
    world.clock.total_minutes = 15;
    state.world = Some(world);
    state
        .residence_invitations
        .insert(residence_id, occupant.clone());
    state.event_log = vec![
        GameEvent::SceneChoiceResolved {
            choice_id: "ask-for-invitation".to_owned(),
        },
        GameEvent::ResidenceInvitationGranted {
            residence: Box::new(residence),
            occupant,
        },
    ];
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
    assert!(
        journal.contains("Residence invitation · Iren [Day 1 00:15]"),
        "{journal}"
    );
    assert!(
        journal.contains("Residence: academy.residence.iren"),
        "{journal}"
    );
    let screen = rendered_journal_text(&app);
    assert!(screen.contains("Residence invitation · Iren"), "{screen}");
}

#[test]
fn memories_journal_displays_the_saved_disguise_inspection_result() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = storyforge_content::load_campaign(&pack).expect("the Academy campaign loads");
    let mut state = GameState::new(campaign.manifest.entry_scene.clone());
    let mut world = WorldState::new(
        campaign.world.locations[0].id.clone(),
        campaign.world.locations[0].can_rest,
        Vec::new(),
    );
    world.clock.total_minutes = 15;
    state.world = Some(world);
    let inspection =
        |observer: &str, name: &str, total: u8, recognized| GameEvent::DisguiseInspected {
            condition: id("ww.condition.crinus-muto"),
            observer: id(observer),
            name: name.to_owned(),
            dc: 14,
            roll: Box::new(DiceRoll {
                request: DiceRollRequest {
                    label: "Investigation".to_owned(),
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
                    value: total,
                    kept: true,
                }],
                total: i16::from(total),
            }),
            recognized,
        };
    state.event_log = vec![
        GameEvent::ClockAdvanced { minutes: 10 },
        inspection("academy.actor.iren", "Iren", 16, true),
        GameEvent::ClockAdvanced { minutes: 5 },
        inspection("academy.actor.rowan", "Rowan", 7, false),
    ];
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
    assert!(
        journal.contains(
            "Disguise inspection · Iren [Day 1 00:10]\nInvestigation 16 vs DC 14 · recognized the disguise"
        ),
        "{journal}"
    );
    assert!(
        journal.contains(
            "Disguise inspection · Rowan [Day 1 00:15]\nInvestigation 7 vs DC 14 · did not recognize the disguise"
        ),
        "{journal}"
    );
    let screen = rendered_journal_text(&app);
    assert!(screen.contains("Disguise inspection · Iren"), "{screen}");
    assert!(screen.contains("recognized the disguise"), "{screen}");
    assert!(
        screen.contains("did not recognize the disguise"),
        "{screen}"
    );
}

#[test]
fn memories_journal_displays_the_latest_active_scene_check() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = storyforge_content::load_campaign(&pack).expect("the Academy campaign loads");
    let entry_scene = id("academy.scene.arrival");
    let destination = id("academy.scene.route-found");
    let roll = DiceRoll {
        request: DiceRollRequest {
            label: "search_route check".to_owned(),
            dice: vec![DiceGroup {
                count: 2,
                sides: 20,
            }],
            modifier: 1,
            mode: RollMode::Advantage,
            drop_lowest: 1,
            drop_highest: 0,
            d20_floor: None,
        },
        dice: vec![
            RolledDie {
                sides: 20,
                value: 16,
                kept: true,
            },
            RolledDie {
                sides: 20,
                value: 4,
                kept: false,
            },
        ],
        total: 17,
    };
    let mut state = GameState::new(destination.clone());
    let mut world = WorldState::new(
        campaign.world.locations[0].id.clone(),
        campaign.world.locations[0].can_rest,
        Vec::new(),
    );
    world.clock.total_minutes = 15;
    state.world = Some(world);
    state.event_log = vec![
        GameEvent::SceneChoiceResolved {
            choice_id: "search_route".to_owned(),
        },
        GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        },
        GameEvent::AbilityCheckRolled {
            ability: Ability::Intelligence,
            dc: 12,
            roll: 16,
            modifier: 1,
            total: 17,
            success: true,
            dice: Some(Box::new(roll)),
        },
        GameEvent::SceneEntered {
            from: entry_scene,
            to: destination,
        },
    ];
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
    assert!(
        journal.contains(
            "Scene check · Search for another route. [Day 1 00:15]\nIntelligence: 16 +1 = 17 vs DC 12 · success"
        ),
        "{journal}"
    );
    let screen = rendered_journal_text(&app);
    assert!(screen.contains("Search for another route."), "{screen}");
    assert!(screen.contains("Intelligence: 16 +1 = 17"), "{screen}");
}

#[test]
fn memories_journal_displays_a_read_companion_return_summary() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/companion-world-demo");
    let mut campaign =
        storyforge_content::load_campaign(&pack).expect("the companion campaign loads");
    let feature = id("test.feature.recall");
    campaign.ruleset.catalog.features.push(FeatureDefinition {
        id: feature.clone(),
        title: "Recall".into(),
        description: String::new(),
        prerequisites: vec![],
        effects: vec![AtomicEffect::RecallSeenScenes { days: 30 }],
    });

    let actor = id("lantern.actor.keeper");
    let activity = id("lantern.downtime.ward");
    let summary = DowntimeSummary {
        assignment: 4,
        actor: actor.clone(),
        activity: activity.clone(),
        success: true,
        roll: Some(14),
        acknowledged: true,
    };
    let mut state = GameState::new(campaign.manifest.entry_scene.clone());
    let mut world = WorldState::new(
        campaign.world.locations[0].id.clone(),
        campaign.world.locations[0].can_rest,
        Vec::new(),
    );
    world.clock.total_minutes = 10;
    state.world = Some(world);
    state.companion_world.assignments.insert(
        4,
        DowntimeAssignment {
            id: 4,
            actor,
            activity,
            location: id("lantern.location.hall"),
            goal: None,
            starts: 0,
            ends: 5,
            return_location: id("lantern.location.hall"),
            arc: None,
            return_at: Some(10),
            interrupted: false,
            status: AssignmentStatus::Completed,
            pending_effects: Vec::new(),
        },
    );
    state.companion_world.summaries.insert(4, summary.clone());
    state
        .event_log
        .push(GameEvent::CompanionWorld(Box::new(CompanionWorldEvent {
            command: CompanionWorldCommand::Acknowledge { assignment: 4 },
            at: 10,
            changes: CompanionWorldChanges {
                summary: Some(SummaryUpdate {
                    previous: Some(DowntimeSummary {
                        acknowledged: false,
                        ..summary
                    }),
                    current: state.companion_world.summaries[&4].clone(),
                }),
                ..Default::default()
            },
        })));
    let mut character = CharacterAggregate::new(
        campaign.ruleset.manifest.id.clone(),
        campaign.ruleset.fingerprint.clone(),
    );
    character.features.insert(feature);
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
    )
    .with_social_rules(campaign.social_rules().expect("the social rules load"));
    let app = App {
        engine,
        campaign: Some(campaign),
        journal_tab: JournalTab::Memories,
        ..App::default()
    };

    let journal = memory_journal(&app);
    assert!(
        journal.contains("Read companion return · Iona · Survey the ward [Day 1 00:10]"),
        "{journal}"
    );
    assert!(journal.contains("Succeeded · d20 14"), "{journal}");
    let screen = rendered_journal_text(&app);
    assert!(screen.contains("Read companion return · Iona"), "{screen}");
    assert!(screen.contains("Succeeded · d20 14"), "{screen}");
}
