//! Exercises the public three-arc fixture across saves and ending families.

use std::path::Path;

use storyforge_content::{load_campaign, validate_campaign};
use storyforge_core::{
    Ability, AbilityScores, CampaignCommand, CampaignRules, CastingStyle, ContentId,
    FactionCommand, FactionRules, GameCommand, GameEngine, GameEvent, GameState, PlayerCharacter,
    SceneChoiceSelection, SocialRules, SpellSlotState, SpellcastingState,
};

fn id(value: &str) -> ContentId {
    ContentId::new(value).unwrap()
}

fn character() -> PlayerCharacter {
    PlayerCharacter {
        name: "Mira".into(),
        pronouns: "they".into(),
        level: 1,
        experience: 0,
        abilities: AbilityScores {
            strength: 10,
            dexterity: 10,
            constitution: 10,
            intelligence: 10,
            wisdom: 10,
            charisma: 10,
        },
        background: id("test.background"),
        casting_style: CastingStyle::Intellect,
        study_interest: id("test.study"),
        affiliation: id("test.affiliation"),
        equipment_package: id("test.equipment"),
        wand: id("test.wand"),
        companion: id("test.companion"),
        traits: Vec::new(),
        skill_proficiencies: Vec::new(),
        hp: 10,
        spellcasting: SpellcastingState {
            casting_ability: Ability::Intelligence,
            known_cantrips: Vec::new(),
            known_spells: Vec::new(),
            prepared_spells: Vec::new(),
            slots: [SpellSlotState {
                remaining: 0,
                maximum: 0,
            }; 9],
        },
    }
}

fn campaign_command(engine: &mut GameEngine, command: CampaignCommand) -> Vec<GameEvent> {
    engine.dispatch(GameCommand::Campaign(Box::new(command)))
}

fn succeeded(events: &[GameEvent]) {
    assert!(
        !events.is_empty() && !matches!(events[0], GameEvent::CommandRejected { .. }),
        "{events:?}"
    );
}

fn resume(state: &GameState, rules: &CampaignRules, social: &SocialRules) -> GameEngine {
    let serialized = ron::to_string(state).unwrap();
    let restored: GameState = ron::from_str(&serialized).unwrap();
    rules.validate_saved_packs(&restored).unwrap();
    GameEngine::new(restored, 42)
        .with_campaign_rules(rules.clone())
        .with_social_rules(social.clone())
}

#[test]
fn wizard_can_select_required_spells_at_each_demo_level() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/arc-demo");
    let campaign = load_campaign(&root).unwrap();
    let catalog = &campaign.ruleset.catalog;
    let profile = catalog
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id == id("srd2014.class.wizard"))
        .unwrap();
    for level in 1..=3 {
        let row = profile
            .class_progression
            .iter()
            .find(|row| row.class_level == level)
            .unwrap();
        let maximum_spell_level = row
            .slot_maxima
            .iter()
            .rposition(|slots| *slots > 0)
            .unwrap()
            + 1;
        let available = profile
            .spell_grants
            .iter()
            .flat_map(|grant| &grant.spells)
            .filter(|spell_id| {
                catalog.spells.iter().any(|spell| {
                    spell.id == **spell_id
                        && spell.level > 0
                        && usize::from(spell.level) <= maximum_spell_level
                })
            })
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            available.len() >= usize::from(row.spells_known),
            "level {level}"
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the playthrough verifies one continuous three-arc route"
)]
fn three_arcs_preserve_decisions_factions_and_all_ending_families() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/arc-demo");
    let campaign = load_campaign(&root).unwrap();
    let diagnostics = validate_campaign(&campaign);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let rules = campaign.campaign_rules().unwrap();
    let social = campaign.social_rules().unwrap();
    let mut state = GameState::new(id("arc.scene.reconstruction"));
    state.player_character = Some(character());
    let mut engine = GameEngine::new(state, 42)
        .with_campaign_rules(rules.clone())
        .with_social_rules(social.clone());

    let locked = engine.dispatch(GameCommand::ChooseSceneChoice {
        choice: Box::new(SceneChoiceSelection {
            choice_id: "shortcut".into(),
            hidden: false,
            disabled: false,
            condition: None,
            combat: None,
            target: Some(id("arc.scene.fracture")),
            effects: Vec::new(),
            check: None,
        }),
    });
    assert!(matches!(locked[0], GameEvent::CommandRejected { .. }));
    assert_eq!(engine.state().active_scene, id("arc.scene.reconstruction"));
    succeeded(
        &engine.dispatch(GameCommand::Faction(Box::new(FactionCommand::Apply {
            action: id("arc.action.supply"),
        }))),
    );
    succeeded(&campaign_command(
        &mut engine,
        CampaignCommand::RecordDecision {
            decision: id("arc.decision.charter"),
        },
    ));
    succeeded(&campaign_command(
        &mut engine,
        CampaignCommand::BeginTransition,
    ));
    assert!(matches!(
        campaign_command(&mut engine, CampaignCommand::ConfirmTransition)[0],
        GameEvent::CommandRejected { .. }
    ));
    succeeded(&campaign_command(
        &mut engine,
        CampaignCommand::CancelTransition,
    ));

    let mut state = engine.state().clone();
    state.player_character.as_mut().unwrap().level = 2;
    engine = resume(&state, &rules, &social);
    succeeded(&campaign_command(
        &mut engine,
        CampaignCommand::BeginTransition,
    ));
    engine = resume(engine.state(), &rules, &social);
    succeeded(&campaign_command(
        &mut engine,
        CampaignCommand::ConfirmTransition,
    ));
    assert_eq!(engine.state().active_scene, id("arc.scene.fracture"));
    assert_eq!(
        engine.state().factions.leaders[&id("arc.faction.watch")],
        id("arc.group.reform")
    );
    assert_eq!(
        FactionRules::reputation(engine.state(), &id("arc.faction.watch")),
        20
    );
    succeeded(&campaign_command(
        &mut engine,
        CampaignCommand::RecordDecision {
            decision: id("arc.decision.alliance"),
        },
    ));
    let mut state = engine.state().clone();
    state.player_character.as_mut().unwrap().level = 3;
    engine = resume(&state, &rules, &social);
    succeeded(&campaign_command(
        &mut engine,
        CampaignCommand::BeginTransition,
    ));
    succeeded(&campaign_command(
        &mut engine,
        CampaignCommand::ConfirmTransition,
    ));
    assert_eq!(engine.state().active_scene, id("arc.scene.convergence"));

    for (decision, ending, scene) in [
        (
            "arc.decision.council",
            "arc.ending.council",
            "arc.scene.council",
        ),
        (
            "arc.decision.independent",
            "arc.ending.independent",
            "arc.scene.independent",
        ),
        (
            "arc.decision.reconcile",
            "arc.ending.reconcile",
            "arc.scene.reconcile",
        ),
    ] {
        let mut branch = resume(engine.state(), &rules, &social);
        succeeded(&campaign_command(
            &mut branch,
            CampaignCommand::RecordDecision {
                decision: id(decision),
            },
        ));
        succeeded(&campaign_command(
            &mut branch,
            CampaignCommand::EvaluateEndings,
        ));
        assert_eq!(
            branch.state().campaign.as_ref().unwrap().ending_candidates,
            vec![id(ending)]
        );
        succeeded(&campaign_command(
            &mut branch,
            CampaignCommand::ChooseEnding { ending: id(ending) },
        ));
        assert_eq!(branch.state().active_scene, id(scene));
        let restored = resume(branch.state(), &rules, &social);
        let progress = restored.state().campaign.as_ref().unwrap();
        assert_eq!(progress.completed_arcs.len(), 3);
        assert_eq!(progress.pack_fingerprints.len(), 3);
        assert_eq!(progress.ending.as_ref().unwrap().ending, id(ending));
    }

    let mut changed = campaign.progression.unwrap();
    changed.location_packs[0].fingerprint.push_str("-changed");
    assert_eq!(
        CampaignRules::new(changed)
            .unwrap()
            .validate_saved_packs(engine.state()),
        Err(id("arc.pack.school"))
    );
}
