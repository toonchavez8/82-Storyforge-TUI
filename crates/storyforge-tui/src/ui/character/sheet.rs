//! Compose the configured character sheet on a scrollable canvas.

use ratatui::widgets::Widget;

use super::super::{
    Buffer, CharacterAggregate, CharacterSheetDefinition, DerivedCharacter, GameState, Paragraph,
    Rect, SheetFieldKind, Theme, derive_character_in_state,
};
use super::{
    SheetPanel, active_condition_labels, render_abilities_subpanel, render_equipment_subpanel,
    render_field_subpanel, render_identity_subpanel, render_spell_slots_subpanel,
};

pub(in crate::ui) fn render_sheet_canvas(
    canvas: &mut Buffer,
    width: u16,
    character: &CharacterAggregate,
    sheet: &CharacterSheetDefinition,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
    theme: Theme,
) -> u16 {
    let Ok(derived) = derive_character_in_state(character, catalog, state) else {
        Paragraph::new("Unable to derive this character from the active ruleset.")
            .render(Rect::new(0, 0, width, 3), canvas);
        return 3;
    };
    let active_conditions = active_condition_labels(state, catalog);
    let context = SheetRenderContext {
        width,
        character,
        sheet,
        catalog,
        state,
        player_hp: state.player_character.as_ref().map(|player| player.hp),
        scene_conditions: &state.scene_conditions,
        active_conditions,
        derived: &derived,
        theme,
    };
    let mut y = 0;
    y = render_identity_subpanel(canvas, y, &context);
    y = render_equipment_subpanel(canvas, y, &context);
    y = render_abilities_subpanel(canvas, y, &context);
    if sheet.sections.iter().any(|section| {
        section
            .fields
            .iter()
            .any(|field| field.kind == SheetFieldKind::Languages)
    }) {
        y = render_field_subpanel(canvas, y, "Languages", SheetPanel::Languages, &context);
    }
    y = render_spell_slots_subpanel(canvas, y, &context);
    y = render_field_subpanel(canvas, y, "Traits & Features", SheetPanel::Traits, &context);
    y = render_field_subpanel(canvas, y, "Background", SheetPanel::Background, &context);
    render_field_subpanel(canvas, y, "School Life", SheetPanel::SchoolLife, &context)
}

pub(in crate::ui) struct SheetRenderContext<'a> {
    pub(super) width: u16,
    pub(super) character: &'a CharacterAggregate,
    pub(super) sheet: &'a CharacterSheetDefinition,
    pub(super) catalog: &'a storyforge_core::RulesetCatalog,
    pub(super) state: &'a GameState,
    pub(super) player_hp: Option<i32>,
    pub(super) scene_conditions: &'a std::collections::BTreeMap<storyforge_core::ContentId, String>,
    pub(super) active_conditions: Vec<String>,
    pub(super) derived: &'a DerivedCharacter,
    pub(super) theme: Theme,
}
