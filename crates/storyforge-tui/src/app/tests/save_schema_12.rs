//! Additive combat prompt compatibility for save schema 12.

use storyforge_core::{CombatTarget, ContentId, GameEvent, GameState, TargetedSpellCast};

use super::super::{
    PREVIOUS_SAVE_SCHEMA_VERSION, SAVE_SCHEMA_VERSION, SCHEMA_ELEVEN_SAVE_SCHEMA_VERSION,
};

#[test]
fn schema_twelve_targeted_spell_event_defaults_to_one_target_and_upgrades() {
    let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
    let mut game = GameState::new(scene);
    game.event_log
        .push(GameEvent::TargetedSpellCast(Box::new(TargetedSpellCast {
            target: CombatTarget::Player,
            additional_targets: Vec::new(),
            area_center_feet_from_player: None,
            condition_to_remove: None,
            held_object_target: None,
            object_drop_direction: None,
            magic_events: Vec::new(),
            applications: Vec::new(),
        })));
    let mut old = super::save_envelope(game, "matching-content-fingerprint");
    old.schema_version = PREVIOUS_SAVE_SCHEMA_VERSION;
    let text = ron::ser::to_string(&old).expect("schema-12 save should serialize");
    assert!(!text.contains("additional_targets:"));

    let (migrated, did_migrate) = super::decode_save(
        &text,
        "academy-demo",
        "matching-content-fingerprint",
        "storyforge.wands-wizards",
        "1.4-storyforge.4",
        "ruleset-fingerprint",
    )
    .expect("schema-12 targeted spell event should deserialize and migrate");

    assert!(did_migrate);
    assert_eq!(migrated.schema_version, SAVE_SCHEMA_VERSION);
    assert!(matches!(
        migrated.payload.game.event_log.as_slice(),
        [GameEvent::TargetedSpellCast(cast)] if cast.additional_targets.is_empty()
    ));
}

#[test]
fn schema_eleven_saves_still_upgrade_to_schema_thirteen() {
    let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
    let game = GameState::new(scene);
    let mut old = super::save_envelope(game, "matching-content-fingerprint");
    old.schema_version = SCHEMA_ELEVEN_SAVE_SCHEMA_VERSION;
    let text = ron::ser::to_string(&old).expect("schema-11 save should serialize");

    let (migrated, did_migrate) = super::decode_save(
        &text,
        "academy-demo",
        "matching-content-fingerprint",
        "storyforge.wands-wizards",
        "1.4-storyforge.4",
        "ruleset-fingerprint",
    )
    .expect("schema-11 save should remain readable");

    assert!(did_migrate);
    assert_eq!(migrated.schema_version, SAVE_SCHEMA_VERSION);
}
