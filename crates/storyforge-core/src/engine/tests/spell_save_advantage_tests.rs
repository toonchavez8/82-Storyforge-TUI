//! Source-configured save advantage for spells targeting an active opponent.

use super::*;

#[test]
fn fighting_opponents_have_advantage_only_against_configured_spells() {
    let spell_id = ContentId::new("test.spell.charm").expect("valid spell ID");
    let mut catalog = super::spell_catalog(spell_id.clone());
    catalog.spells[0]
        .casting
        .save_advantage_if_target_fighting_caster = true;

    let mut state = GameState::new(ContentId::new("test.scene.duel").expect("valid scene ID"));
    assert!(
        !super::super::spell_save_advantage_if_target_fighting_caster(
            &state,
            &catalog,
            &spell_id,
            CombatTarget::Enemy,
        )
    );

    state.combat = Some(CombatState::from_setup(super::duel_setup()));
    assert!(
        super::super::spell_save_advantage_if_target_fighting_caster(
            &state,
            &catalog,
            &spell_id,
            CombatTarget::Enemy,
        )
    );
    assert!(
        super::super::spell_save_advantage_if_target_fighting_caster(
            &state,
            &catalog,
            &spell_id,
            CombatTarget::AdditionalOpponent(crate::OpponentId(7)),
        )
    );
    assert!(
        !super::super::spell_save_advantage_if_target_fighting_caster(
            &state,
            &catalog,
            &spell_id,
            CombatTarget::Player,
        )
    );

    catalog.spells[0]
        .casting
        .save_advantage_if_target_fighting_caster = false;
    assert!(
        !super::super::spell_save_advantage_if_target_fighting_caster(
            &state,
            &catalog,
            &spell_id,
            CombatTarget::Enemy,
        )
    );
}
