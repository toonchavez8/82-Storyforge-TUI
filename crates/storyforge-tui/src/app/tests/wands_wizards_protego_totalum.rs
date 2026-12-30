//! Spellbook casting and save/resume coverage for Protego Totalum.

use std::{fs, path::Path};

use storyforge_core::{
    CharacterResource, CombatAreaKind, CombatState, CombatTarget, ContentId,
    DuelHostileSpellAction, GameEvent, SpellSlotState,
};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, Screen, campaign_engine, load_campaign};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the terminal integration test follows casting, persistence, and resume together"
)]
fn level_seventeen_willpower_casts_resumes_and_dispels_protego_totalum_from_the_spellbook() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let mut app = App::load_new_pack(&pack).expect("the Academy campaign loads");
    let save_dir = super::temporary_save_dir();
    let mut campaign = app.campaign.take().expect("the campaign remains loaded");
    campaign.root.clone_from(&save_dir);

    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/academy-revelio-cipher.ron");
    let fixture = fs::read_to_string(fixture_path).expect("the W&W fixture is readable");
    let envelope: SaveEnvelope = ron::from_str(&fixture).expect("the W&W fixture parses");
    let mut state = envelope.payload.game;
    let spell = ContentId::new("ww.spell.protego-totalum").expect("valid spell ID");
    let omnifracto = ContentId::new("ww.spell.omnifracto").expect("valid spell ID");
    let character = state
        .character
        .as_mut()
        .expect("the fixture has a character");
    character.classes[0].level = 17;
    character.ruleset_fingerprint = campaign.ruleset.fingerprint.clone();
    character
        .spellcasting
        .known_spells
        .extend([omnifracto.clone(), spell.clone()]);
    character
        .spellcasting
        .prepared_spells
        .extend([omnifracto.clone(), spell.clone()]);
    character.spellcasting.slots.insert(
        5,
        CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    character.spellcasting.slots.insert(
        6,
        CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let player = state
        .player_character
        .as_mut()
        .expect("the fixture has player-facing character data");
    player.level = 17;
    player
        .spellcasting
        .known_spells
        .extend([omnifracto.clone(), spell.clone()]);
    player
        .spellcasting
        .prepared_spells
        .extend([omnifracto.clone(), spell.clone()]);
    player.spellcasting.slots[4] = SpellSlotState {
        remaining: 1,
        maximum: 1,
    };
    player.spellcasting.slots[5] = SpellSlotState {
        remaining: 1,
        maximum: 1,
    };

    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find(|choice| choice.id == "practice-ring")
        .and_then(|choice| choice.combat.clone())
        .expect("the Academy campaign defines a practice duel");
    setup.enemy_hp = 1_000;
    setup.enemy_attack_bonus = i8::MIN;
    setup.victory_target = None;
    setup
        .opponent
        .as_mut()
        .expect("the practice opponent is modeled")
        .distance_feet = 30;
    setup.enemy_spell_action = Some(Box::new(DuelHostileSpellAction {
        spell: ContentId::new("ww.spell.impedimenta").expect("valid hostile spell ID"),
        cast_level: 3,
        caster_level: 17,
        save_dc: 15,
        spell_attack_bonus: None,
        spellcasting_ability_modifier: None,
        directly_targeted: vec![CombatTarget::Player],
        area_targets: Vec::new(),
    }));
    state.combat = Some(CombatState::from_setup(setup));
    app.engine = campaign_engine(state, &campaign).expect("the duel engine initializes");
    app.campaign = Some(campaign);
    app.screen = Screen::Story;

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Protego Totalum appears in the prepared spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_area_center_feet_from_player, None);
    assert!(!app.spellbook_can_cycle_area_center());
    app.update(UiAction::Confirm);
    assert!(
        !app.spellbook_casting(),
        "Protego Totalum should resolve: {:?}",
        app.creation_message
    );
    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.magic_events.iter().any(|event| {
                matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                    if resolution.spell == spell)
            })
            && matches!(cast.applications.as_slice(), [storyforge_core::SpellEffectApplication::CombatAreaCreated {
                area,
                ..
            }] if area.kind == CombatAreaKind::SpellBarrier
                && area.center_feet_from_player == 0
                && area.radius_feet == 10
        )
    )));
    assert!(
        app.engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.setup.enemy_spell_action.is_some())
    );
    assert!(
        app.engine.state().event_log.iter().all(|event| !matches!(
            event,
            GameEvent::CombatHostileSpellCast(cast)
                if cast.action.spell.as_str() == "ww.spell.impedimenta"
        )),
        "the barrier prevents the hostile direct spell from resolving"
    );
    app.persist_save().expect("the barrier cast is saved");

    let mut resume_campaign = load_campaign(&pack).expect("the Academy campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let mut resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the barrier and spellbook cast resume");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat.areas.iter().any(|area| {
                    area.source_spell == spell
                        && area.kind == CombatAreaKind::SpellBarrier
                        && area.center_feet_from_player == 0
                        && area.radius_feet == 10
                        && area.blocks_spell_levels_through == Some(5)
                })
            })
    );

    resumed.update(UiAction::OpenSpellbook);
    resumed.spellbook_selected = resumed
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == omnifracto)
        .expect("Omnifracto appears in the prepared spellbook");
    resumed.update(UiAction::CastSpell);
    assert!(
        resumed.spellbook_casting(),
        "{:?}",
        resumed.creation_message
    );
    assert!(resumed.spellbook_can_cycle_cast_target());
    resumed.update(UiAction::CycleSelectionMode);
    assert_eq!(resumed.spellbook_cast_target, CombatTarget::Player);
    resumed.update(UiAction::Confirm);
    assert!(
        !resumed.spellbook_casting(),
        "Omnifracto should resolve on the barrier's protected creature: {:?}",
        resumed.creation_message
    );
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .expect("the duel remains active")
            .areas
            .iter()
            .all(|area| area.kind != CombatAreaKind::SpellBarrier)
    );
    resumed
        .persist_save()
        .expect("Omnifracto's dispel is saved");

    let mut final_campaign = load_campaign(&pack).expect("the Academy campaign reloads again");
    final_campaign.root.clone_from(&save_dir);
    let final_resume = App::load_campaign_mode(final_campaign, CampaignLaunchMode::Load)
        .expect("Omnifracto's dispel resumes");
    assert!(
        final_resume
            .engine
            .state()
            .combat
            .as_ref()
            .expect("the final duel remains active")
            .areas
            .iter()
            .all(|area| area.kind != CombatAreaKind::SpellBarrier)
    );

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
