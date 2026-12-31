//! Typed UI navigation state shared by input routing and rendering.
//!
//! These identifiers remain in the application layer. They select screens,
//! journal views, identity fields, and dashboard panels without changing the
//! serializable gameplay state owned by `storyforge-core`.

/// Top-level screens the player can navigate between.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    /// Campaign selection and loading screen.
    StartMenu,

    /// Interactive story view.
    #[default]
    Story,

    /// Quest and event journal.
    Journal,

    /// World map.
    Map,

    /// Scheduled classes and attendance actions.
    School,

    /// Known calendar activities and NPC schedules.
    Planner,

    /// Gatherable resources at the current location.
    Resources,

    /// Location-bound rune sequence puzzles.
    Puzzles,

    /// Exam preparation, final checks, and results.
    Exams,

    /// Cohort rankings and their source ledger.
    Cohorts,

    /// NPC relationships and remembered conversations.
    Relationships,
    /// Faction ranks, leadership, and reputation history.
    Factions,
    /// Regional control, consequences, and claims.
    Regions,
    /// Party membership, approval, and companion duel controls.
    Companions,
    /// Companion goals, assignments, and return summaries.
    CompanionPlanner,
    /// Arc progress, pressures, and transition decisions.
    Campaign,
    /// Information-gathering opportunities and recorded testimony.
    Investigations,

    /// Choose and preview time spent waiting at the current location.
    Wait,

    /// Dismissible conditions carried in the world timeline.
    WorldConditions,

    /// Help and keyboard shortcuts.
    Help,

    /// Character creation flow.
    Creation,

    /// Missing ruleset-authorized recipe choices.
    RecipeChoices,

    /// Written ciphers created or discovered during play.
    Ciphers,

    /// Appearance and aquatic transformation controls.
    MetamorphMagic,
    /// Describe an active appearance-changing spell.
    ConditionAppearance,

    /// Learned recipe list and craft preview.
    Crafting,

    /// Starting kit and runtime inventory.
    Inventory,

    /// Campaign-authored runtime shop.
    Shop,

    /// Ruleset-driven known and prepared spell list.
    Spellbook,

    /// Ruleset-driven class spell progression choices.
    LevelUp,

    /// Spell selection for a prepared caster's long rest.
    LongRest,

    /// Spell-slot recovery selection during a short rest.
    ShortRest,
}

/// The journal section selected in the terminal.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JournalTab {
    #[default]
    Main,
    Side,
    Companion,
    Faction,
    Class,
    Completed,
    Secrets,
    Memories,
}

impl JournalTab {
    pub(crate) const ALL: [Self; 8] = [
        Self::Main,
        Self::Side,
        Self::Companion,
        Self::Faction,
        Self::Class,
        Self::Completed,
        Self::Secrets,
        Self::Memories,
    ];

    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::Side => "Side",
            Self::Companion => "Companion",
            Self::Faction => "Faction",
            Self::Class => "Class",
            Self::Completed => "Completed",
            Self::Secrets => "Secrets",
            Self::Memories => "Memories",
        }
    }

    pub(crate) fn shows(
        self,
        category: storyforge_core::QuestCategory,
        state: storyforge_core::QuestState,
    ) -> bool {
        use storyforge_core::{QuestCategory, QuestState};

        let tab = match state {
            QuestState::Hidden => return false,
            QuestState::Completed => Self::Completed,
            _ => match category {
                QuestCategory::Main => Self::Main,
                QuestCategory::Side => Self::Side,
                QuestCategory::Companion => Self::Companion,
                QuestCategory::Faction => Self::Faction,
                QuestCategory::Class => Self::Class,
            },
        };
        self == tab
    }
}

/// The editable field in the identity form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IdentityField {
    /// Character name field.
    #[default]
    Name,
    /// Character pronouns field.
    Pronouns,
    /// Optional starting age field.
    Age,
}

/// Dashboard panel that currently receives keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    /// Main narrative panel.
    #[default]
    Story,

    /// Action list or choice list.
    Actions,

    /// Character summary panel.
    Character,

    /// Quest tracker panel.
    Quest,

    /// Event or combat log.
    Log,

    /// Inventory sidebar.
    Inventory,
}
