//! Terminal casting and save/resume checks for Charm and Phantasmal Killer.

use std::path::Path;

use storyforge_core::{CombatTarget, ContentId, GameEvent, SpellEffectApplication};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, load_campaign};
use super::srd_2024_spellbook_progression::level_fifteen_fixture_spell_with_target_hp;

fn cast_fixture_spell(source: &str, spell_name: &str) -> (App, std::path::PathBuf) {
    let spell_id = format!("srd2024.spell.{spell_name}");
    let (mut app, save_dir) = level_fifteen_fixture_spell_with_target_hp(source, &spell_id, 1_000);
    let spell = ContentId::new(spell_id).expect("valid spell ID");
    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("the test spell is available in the spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    app.update(UiAction::Confirm);
    assert!(!app.spellbook_casting(), "{:?}", app.creation_message);
    (app, save_dir)
}

fn cast_for_spell<'a>(app: &'a App, spell: &ContentId) -> &'a storyforge_core::TargetedSpellCast {
    app.engine
        .state()
        .event_log
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|event| {
                    matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                        if resolution.spell == *spell)
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("the test spell cast is recorded")
}

#[test]
fn charm_spells_grant_target_save_advantage_and_resume_the_charm() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    for spell_name in ["charm-person", "charm-monster"] {
        let condition = ContentId::new("srd2024.condition.charmed").expect("valid condition ID");
        let (app, save_dir) = cast_fixture_spell("srd2024.spell.sunburst", spell_name);
        let spell = ContentId::new(format!("srd2024.spell.{spell_name}")).expect("valid spell ID");
        let cast = cast_for_spell(&app, &spell);
        assert!(matches!(
            cast.applications.as_slice(),
            [SpellEffectApplication::SavingThrow {
                roll_mode: storyforge_core::RollMode::Advantage,
                success: false,
                effects,
                ..
            }] if matches!(effects.as_slice(), [SpellEffectApplication::ConditionsChanged {
                condition: applied,
                current,
                ..
            }] if applied == &condition && current.iter().any(|active| {
                active.target == CombatTarget::Enemy && active.condition == condition
            }))
        ));

        app.persist_save().expect("the charm is saved");
        let mut resume_campaign = load_campaign(&pack).expect("the campaign reloads");
        resume_campaign.root.clone_from(&save_dir);
        let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
            .expect("the charmed opponent resumes");
        assert!(
            resumed
                .engine
                .state()
                .combat
                .as_ref()
                .is_some_and(|combat| {
                    combat.conditions.iter().any(|active| {
                        active.target == CombatTarget::Enemy && active.condition == condition
                    })
                })
        );

        std::fs::remove_dir_all(save_dir).expect("the temporary save is removed");
    }
}

#[test]
fn positive_spell_damage_ends_charm_and_save_resume_keeps_it_ended() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let charmed = ContentId::new("srd2024.condition.charmed").expect("valid condition ID");
    let fire_bolt = ContentId::new("srd2024.spell.fire-bolt").expect("valid spell ID");
    let (mut app, save_dir) = cast_fixture_spell("srd2024.spell.sunburst", "charm-person");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == fire_bolt)
        .expect("Fire Bolt is available in the spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    app.update(UiAction::Confirm);
    assert!(!app.spellbook_casting(), "{:?}", app.creation_message);
    assert!(
        !app.engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .any(|active| { active.target == CombatTarget::Enemy && active.condition == charmed })
    );

    app.persist_save().expect("the post-damage state is saved");
    let mut resume_campaign = load_campaign(&pack).expect("the campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the post-damage state resumes");
    assert!(
        !resumed
            .engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .any(|active| { active.target == CombatTarget::Enemy && active.condition == charmed })
    );

    std::fs::remove_dir_all(save_dir).expect("the temporary save is removed");
}

#[test]
fn phantasmal_killer_applies_damage_and_a_save_ended_frightened_condition() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let condition =
        ContentId::new("srd2024.condition.phantasmal-killer").expect("valid condition ID");
    let (app, save_dir) = cast_fixture_spell("srd2024.spell.sunburst", "phantasmal-killer");
    let spell = ContentId::new("srd2024.spell.phantasmal-killer").expect("valid spell ID");
    let cast = cast_for_spell(&app, &spell);
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::SavingThrow {
            success: false,
            effects,
            ..
        }] if matches!(effects.as_slice(), [
            SpellEffectApplication::Damage { damage_type, roll, .. },
            SpellEffectApplication::ConditionsChanged { condition: applied, current, .. }
        ] if damage_type.as_str() == "srd2024.damage.psychic"
            && roll.request.dice == [storyforge_core::DiceGroup { count: 4, sides: 10 }]
            && applied == &condition
            && current.iter().any(|active| {
                active.target == CombatTarget::Enemy
                    && active.condition == condition
                    && active.ends_on_save.as_ref().is_some_and(|ability| {
                        ability.as_str() == "core.ability.wisdom"
                    })
            }))
    ));
    app.persist_save()
        .expect("the Phantasmal Killer condition is saved");
    let mut resume_campaign = load_campaign(&pack).expect("the campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Phantasmal Killer condition resumes");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat.conditions.iter().any(|active| {
                    active.target == CombatTarget::Enemy
                        && active.condition == condition
                        && active.save_timing == storyforge_core::ConditionSaveTiming::EndOfTurn
                })
            })
    );

    std::fs::remove_dir_all(save_dir).expect("the temporary save is removed");
}
