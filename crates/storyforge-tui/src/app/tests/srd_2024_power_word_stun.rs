//! Power Word Stun's HP branches through the spellbook and save replay.

use std::path::Path;

use storyforge_core::{CombatTarget, ContentId, GameEvent, SpellEffectApplication};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, load_campaign};

const SPELL_ID: &str = "srd2024.spell.power-word-stun";
const SOURCE_SPELL_ID: &str = "srd2024.spell.sunburst";

#[test]
fn standalone_power_word_stun_release_accepts_exact_predecessor() {
    let ruleset_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2024-srd");
    let ruleset =
        storyforge_content::load_ruleset(&ruleset_path).expect("the standalone 2024 SRD loads");
    assert_eq!(ruleset.manifest.version, "0.1.59");
    assert_eq!(
        ruleset.fingerprint,
        "b04d65264bc5114c2aa39b833038721de4c09abad69a1975f42967129eb480d5"
    );
    let previous = super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), &ruleset)
        .expect("the standalone release has exact migration history");
    assert_eq!(
        previous.last(),
        Some(&(
            "0.1.58",
            "53679eda1f8da3b794a91cb283bd5500816fdc78e7f31d2f8d1a8c2597e5093f"
        ))
    );
}

#[test]
fn power_word_stun_preview_explains_both_hp_branches() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let app = App::load_new_pack(&pack).expect("the Wizard campaign loads");
    let campaign = app.campaign.as_ref().expect("the campaign remains loaded");
    let spell = campaign
        .ruleset
        .catalog
        .spells
        .iter()
        .find(|spell| spell.id.as_str() == SPELL_ID)
        .expect("Power Word Stun is in the spell catalog");
    let preview = super::super::spell_effect_preview_with_catalog(
        &spell.effects[0],
        &campaign.ruleset.catalog,
    );

    assert!(preview.contains("150 HP or fewer"));
    assert!(preview.contains("Stunned"));
    assert!(preview.to_lowercase().contains("constitution save"));
    assert!(!preview.contains("65535"));
    assert!(preview.contains("Speed 0"));
}

#[expect(
    clippy::too_many_lines,
    reason = "one end-to-end fixture covers both the cast snapshot and saved resume"
)]
fn cast_power_word_stun(target_hit_points: i32) {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let (mut app, save_dir) =
        super::srd_2024_spellbook_progression::level_fifteen_fixture_spell_with_target_hp(
            SOURCE_SPELL_ID,
            SPELL_ID,
            target_hit_points,
        );
    let spell = ContentId::new(SPELL_ID).expect("valid Power Word Stun ID");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Power Word Stun appears in the prepared spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, Some(8));
    app.update(UiAction::Confirm);
    assert!(!app.spellbook_casting(), "{:?}", app.creation_message);

    let cast = app
        .engine
        .state()
        .event_log
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|event| {
                    matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                        if resolution.spell == spell)
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("the level-eight cast is recorded");
    let at_or_below = target_hit_points <= 150;
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::ConditionalConditionByTargetHitPoints {
            target: CombatTarget::Enemy,
            target_hit_points: recorded_hit_points,
            threshold: 150,
            at_or_below: recorded_branch,
            application,
        }] if *recorded_hit_points == target_hit_points
            && *recorded_branch == at_or_below
            && matches!(application.as_ref(), SpellEffectApplication::ConditionsChanged {
                target: CombatTarget::Enemy,
                condition,
                current,
                ..
            } if condition.as_str() == if at_or_below {
                "srd2024.condition.stunned"
            } else {
                "srd2024.condition.power-word-stun-speed-zero"
            } && current.iter().any(|active| active.condition == *condition))
    ));

    let combat = app
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the duel remains active");
    assert_eq!(combat.enemy_hp, target_hit_points);
    assert_eq!(
        combat
            .setup
            .opponent
            .as_ref()
            .expect("the Echo has a position")
            .distance_feet,
        30,
        "neither condition branch lets the Echo move during its response"
    );
    if at_or_below {
        assert!(combat.conditions.iter().any(|condition| {
            condition.target == CombatTarget::Enemy
                && condition.condition.as_str() == "srd2024.condition.stunned"
                && condition
                    .ends_on_save
                    .as_ref()
                    .is_some_and(|ability| ability.as_str() == "core.ability.constitution")
                && condition.rounds_remaining > 0
        }));
    }
    assert_eq!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard remains active")
            .spellcasting
            .slots[&8]
            .current,
        0
    );
    app.persist_save()
        .expect("the Power Word Stun cast is saved");

    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the saved Power Word Stun cast resumes");
    assert_eq!(
        resumed
            .engine
            .state()
            .character
            .as_ref()
            .expect("the resumed Wizard remains active")
            .spellcasting
            .slots[&8]
            .current,
        0
    );
    if at_or_below {
        assert!(
            resumed
                .engine
                .state()
                .combat
                .as_ref()
                .is_some_and(|combat| {
                    combat.conditions.iter().any(|condition| {
                        condition.target == CombatTarget::Enemy
                            && condition.condition.as_str() == "srd2024.condition.stunned"
                            && condition.rounds_remaining > 0
                    })
                })
        );
    }

    std::fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}

#[test]
fn power_word_stun_replays_the_stunned_branch_at_150_hit_points() {
    cast_power_word_stun(150);
}

#[test]
fn power_word_stun_replays_the_speed_zero_branch_above_150_hit_points() {
    cast_power_word_stun(151);
}
