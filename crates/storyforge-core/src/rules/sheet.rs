//! Ruleset-configured character sheet definitions.

use super::{ContentId, Deserialize, Serialize};

/// Shared widgets available to ruleset-configured character sheets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SheetFieldKind {
    /// Single text value.
    Text,
    /// Single numeric value.
    Number,
    /// Ability score and modifier grid.
    Abilities,
    /// Saving throw proficiency list.
    SavingThrows,
    /// Skill proficiency list.
    Skills,
    /// Language proficiencies recorded on the character.
    Languages,
    /// Tool and kit proficiencies recorded on the character.
    ToolProficiencies,
    /// Tracked resource.
    Resource,
    /// Selected options or granted features.
    Features,
    /// Inventory and currency.
    Inventory,
    /// Spellcasting statistics and spells.
    Spellcasting,
    /// Familiar or companion statistics.
    Familiar,
    /// Wands & Wizards wand details.
    Wand,
    /// Calendar or class schedule.
    Schedule,
}

/// One field rendered inside a configured sheet section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetFieldDefinition {
    /// Stable field identifier.
    pub id: ContentId,
    /// Field label.
    pub label: String,
    /// Shared renderer.
    pub kind: SheetFieldKind,
    /// Character value path or referenced content ID.
    pub source: String,
}

/// A titled group of character-sheet fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetSectionDefinition {
    /// Stable section identifier.
    pub id: ContentId,
    /// Section title.
    pub title: String,
    /// Ordered fields in this section.
    pub fields: Vec<SheetFieldDefinition>,
}

/// Ruleset-configured character sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterSheetDefinition {
    /// Sheet title.
    pub title: String,
    /// Ordered sheet sections.
    pub sections: Vec<SheetSectionDefinition>,
}
