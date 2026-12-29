use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

/// A semantic action the user can ask the UI to perform.
///
/// Converting raw key events into these actions keeps the event loop small and
/// makes the update logic easy to read and test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    /// Move up inside the currently focused panel.
    MoveUp,

    /// Move down inside the currently focused panel.
    MoveDown,

    /// Move left inside the currently focused panel, or fall back to the
    /// previous panel if the panel has no horizontal layout.
    MoveLeft,

    /// Move right inside the currently focused panel, or fall back to the next
    /// panel if the panel has no horizontal layout.
    MoveRight,

    /// Move focus to the next panel in the dashboard layout.
    FocusNext,

    /// Move focus to the previous panel in the dashboard layout.
    FocusPrevious,

    /// Open or close the inventory sidebar.
    ToggleInventory,

    /// Open or close the dice tray overlay.
    ToggleDiceTray,

    /// Open missing ruleset-authorized recipe choices.
    OpenDeferredRecipes,

    /// Open the active character's transformation controls.
    OpenMetamorphMagic,
    /// Describe an active appearance-changing spell.
    OpenConditionAppearance,

    /// Open written ciphers.
    OpenCiphers,

    /// Open the known-recipe crafting screen.
    OpenCrafting,

    /// Open the full inventory and starting-kit screen.
    OpenInventory,

    /// Preview identification of the selected magic consumable.
    IdentifyMagicItem,

    /// Open the runtime shop screen.
    OpenShop,

    /// Open the known and prepared spell list.
    OpenSpellbook,

    /// Begin casting the selected known spell from the spellbook.
    CastSpell,

    /// Begin casting the selected known ritual spell without a slot.
    CastRitual,

    /// Add or remove the current creature from an upcast spell's target list.
    ToggleSpellTarget,

    /// Open Metamagic choices for the staged spellbook cast.
    OpenMetamagicSelection,

    /// Cycle the staged spell cast's Fierce Spell level increase.
    CycleFierceSpellIncrease,

    /// Cycle the staged area spell's empty center point.
    CycleAreaCenter,

    /// Choose the previous condition for a one-condition cure effect.
    CycleConditionCurePrevious,

    /// Choose the next condition for a one-condition cure effect.
    CycleConditionCureNext,

    /// Open Flexible Casting conversions in the spellbook.
    FlexibleCasting,

    /// Open the class level-up selection screen.
    OpenLevelUp,

    /// Move between modes on the active shop or level-up screen.
    CycleSelectionMode,

    /// Remove a staged choice from the active selection workflow.
    RemoveSelection,

    /// Perform the action bound to the current screen's context menu.
    ContextAction,
    /// Equip the selected light melee weapon in the off hand.
    EquipOffhandWeapon,

    /// Use the numbered Foresight roll on the selected scene check.
    UseForesight(u8),
    /// Use the numbered Foresight roll on the visible opponent's contest check.
    UseOpponentForesight(u8),

    /// Switch to the next color theme.
    NextTheme,

    Confirm,
    Back,
    OpenCharacter,
    OpenJournal,
    OpenMap,
    /// Advance the active journey by one segment.
    AdvanceJourney,
    /// Open the wait preview at the current map location.
    Wait,
    /// Open the scheduled class list.
    OpenSchool,
    /// Open the known calendar and NPC schedule planner.
    OpenPlanner,
    /// Open resources that can be gathered at the current location.
    OpenResources,

    /// Open the campaign puzzle screen.
    OpenPuzzles,
    /// Open exam preparation and results.
    OpenExams,
    /// Open the cohort standings and point ledger.
    OpenCohorts,
    /// Open NPC relationships and memories.
    OpenRelationships,
    /// Open faction reputation and leadership.
    OpenFactions,
    /// Open regional control, income, and travel permissions.
    OpenRegions,
    /// Open companion management and duel controls.
    OpenCompanions,
    /// Open companion goals and downtime planning.
    OpenCompanionPlanner,
    /// Open campaign arc progress and decisions.
    OpenCampaign,
    /// Open information-gathering opportunities and testimony.
    OpenInvestigations,
    /// Request an authorized excuse for the selected class.
    ExcuseClass,
    /// Rest at the current location.
    Rest,
    /// Take a one-hour short rest at the current location.
    ShortRest,
    /// Use Magical Adrenaline as a duel bonus action.
    UseMagicalAdrenaline,
    /// Use Tactical Mind on the latest failed ability check.
    UseTacticalMind,
    /// Activate Action Surge in the current duel.
    UseActionSurge,
    OpenHelp,
    Quit,
    None,
}

/// Converts a crossterm key event into the UI action it represents.
///
/// Release and repeat events map to `None` so the app only acts once per
/// physical key press.
impl From<KeyEvent> for UiAction {
    fn from(key: KeyEvent) -> Self {
        if key.kind != KeyEventKind::Press {
            return Self::None;
        }

        match key.code {
            //Arrow keys and WASD keys for movement inside the currently focused panel.
            KeyCode::Up | KeyCode::Char('w') => Self::MoveUp,
            KeyCode::Down | KeyCode::Char('s') => Self::MoveDown,
            KeyCode::Left | KeyCode::Char('a') => Self::MoveLeft,
            KeyCode::Right | KeyCode::Char('d') => Self::MoveRight,

            //j/k movement move focus to the next/previous panel in the dashboard layout.
            KeyCode::Char('j') => Self::FocusNext,
            KeyCode::Char('k') => Self::FocusPrevious,

            // i key toggles inventory normally and the creation details drawer during setup.
            KeyCode::Char('i') => Self::ToggleInventory,

            KeyCode::Char('E') => Self::OpenDeferredRecipes,
            KeyCode::Char('A') => Self::OpenMetamorphMagic,
            KeyCode::Char('L') => Self::OpenConditionAppearance,
            KeyCode::Char('C') => Self::OpenCiphers,

            // b opens recipe preview and confirmation.
            KeyCode::Char('b') => Self::OpenCrafting,

            // Shift+i opens the full inventory screen; lowercase i keeps the compact sidebar.
            KeyCode::Char('I') => Self::OpenInventory,
            KeyCode::Char('Y') => Self::IdentifyMagicItem,
            KeyCode::Char('B') => Self::EquipOffhandWeapon,

            // Shift+s opens runtime commerce; Tab changes the active selection mode.
            KeyCode::Char('S') => Self::OpenShop,
            KeyCode::Char('p') => Self::OpenSpellbook,
            KeyCode::Char('z') => Self::CastSpell,
            KeyCode::Char('y') => Self::CastRitual,
            KeyCode::Char(' ') => Self::ToggleSpellTarget,
            KeyCode::Char('f') => Self::FlexibleCasting,
            KeyCode::Char('g') => Self::OpenMetamagicSelection,
            KeyCode::Char('h') => Self::CycleFierceSpellIncrease,
            KeyCode::Char('o') => Self::CycleAreaCenter,
            KeyCode::Char('[') => Self::CycleConditionCurePrevious,
            KeyCode::Char(']') => Self::CycleConditionCureNext,
            KeyCode::Char('u') => Self::OpenLevelUp,
            KeyCode::Tab => Self::CycleSelectionMode,
            KeyCode::Backspace => Self::RemoveSelection,

            // x performs the screen-specific contextual action.
            KeyCode::Char('x') => Self::ContextAction,
            KeyCode::Char('1') => Self::UseForesight(0),
            KeyCode::Char('2') => Self::UseForesight(1),
            KeyCode::Char('3') => Self::UseForesight(2),
            KeyCode::Char('4') => Self::UseOpponentForesight(0),
            KeyCode::Char('5') => Self::UseOpponentForesight(1),
            KeyCode::Char('6') => Self::UseOpponentForesight(2),

            // v keeps the dice tray discoverable without colliding with movement keys.
            KeyCode::Char('v') => Self::ToggleDiceTray,

            // t key to cycle to the next color theme
            KeyCode::Char('t') => Self::NextTheme,

            KeyCode::Enter => Self::Confirm,
            KeyCode::Esc => Self::Back,
            KeyCode::Char('c') => Self::OpenCharacter,
            KeyCode::Char('l') => Self::OpenJournal,
            KeyCode::Char('m') => Self::OpenMap,
            KeyCode::Char('n') => Self::AdvanceJourney,
            KeyCode::Char('W') => Self::Wait,
            KeyCode::Char('K') => Self::OpenSchool,
            KeyCode::Char('D') => Self::OpenPlanner,
            KeyCode::Char('J') => Self::OpenResources,
            KeyCode::Char('P') => Self::OpenPuzzles,
            KeyCode::Char('X') => Self::OpenExams,
            KeyCode::Char('H') => Self::OpenCohorts,
            KeyCode::Char('O') => Self::OpenRelationships,
            KeyCode::Char('F') => Self::OpenFactions,
            KeyCode::Char('N') => Self::OpenRegions,
            KeyCode::Char('U') => Self::OpenCompanions,
            KeyCode::Char('Z') => Self::OpenCompanionPlanner,
            KeyCode::Char('G') => Self::OpenCampaign,
            KeyCode::Char('V') => Self::OpenInvestigations,
            KeyCode::Char('e') => Self::ExcuseClass,
            KeyCode::Char('r') => Self::Rest,
            KeyCode::Char('R') => Self::ShortRest,
            KeyCode::Char('M') => Self::UseMagicalAdrenaline,
            KeyCode::Char('T') => Self::UseTacticalMind,
            KeyCode::Char('Q') => Self::UseActionSurge,
            KeyCode::Char('?') => Self::OpenHelp,
            KeyCode::Char('q') => Self::Quit,
            _ => Self::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::UiAction;

    #[test]
    fn arrow_keys_should_map_to_directional_movement() {
        let up = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        let down = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        let left = KeyEvent::new(KeyCode::Left, KeyModifiers::NONE);
        let right = KeyEvent::new(KeyCode::Right, KeyModifiers::NONE);

        assert_eq!(UiAction::from(up), UiAction::MoveUp);
        assert_eq!(UiAction::from(down), UiAction::MoveDown);
        assert_eq!(UiAction::from(left), UiAction::MoveLeft);
        assert_eq!(UiAction::from(right), UiAction::MoveRight);
    }

    #[test]
    fn wasd_keys_should_map_to_directional_movement() {
        let up = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE);
        let down = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE);
        let left = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE);
        let right = KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(up), UiAction::MoveUp);
        assert_eq!(UiAction::from(down), UiAction::MoveDown);
        assert_eq!(UiAction::from(left), UiAction::MoveLeft);
        assert_eq!(UiAction::from(right), UiAction::MoveRight);
    }

    #[test]
    fn uppercase_r_should_map_to_short_rest() {
        let short_rest = KeyEvent::new(KeyCode::Char('R'), KeyModifiers::SHIFT);

        assert_eq!(UiAction::from(short_rest), UiAction::ShortRest);
    }

    #[test]
    fn uppercase_w_should_wait_on_the_map() {
        let wait = KeyEvent::new(KeyCode::Char('W'), KeyModifiers::SHIFT);
        assert_eq!(UiAction::from(wait), UiAction::Wait);
    }

    #[test]
    fn uppercase_m_should_map_to_magical_adrenaline() {
        let key = KeyEvent::new(KeyCode::Char('M'), KeyModifiers::SHIFT);

        assert_eq!(UiAction::from(key), UiAction::UseMagicalAdrenaline);
    }

    #[test]
    fn j_and_k_should_move_focus() {
        let next = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
        let previous = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(next), UiAction::FocusNext);
        assert_eq!(UiAction::from(previous), UiAction::FocusPrevious);
    }

    #[test]
    fn i_should_toggle_inventory() {
        let key = KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::ToggleInventory);
    }

    #[test]
    fn b_should_open_crafting() {
        let key = KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::OpenCrafting);
    }

    #[test]
    fn uppercase_i_should_open_the_inventory_screen() {
        let key = KeyEvent::new(KeyCode::Char('I'), KeyModifiers::SHIFT);

        assert_eq!(UiAction::from(key), UiAction::OpenInventory);
    }

    #[test]
    fn uppercase_s_should_open_the_shop_screen() {
        let key = KeyEvent::new(KeyCode::Char('S'), KeyModifiers::SHIFT);

        assert_eq!(UiAction::from(key), UiAction::OpenShop);
    }

    #[test]
    fn p_should_open_the_spellbook() {
        let key = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::OpenSpellbook);
    }

    #[test]
    fn z_should_start_spell_casting() {
        let key = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::CastSpell);
    }

    #[test]
    fn y_should_start_ritual_casting() {
        let key = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::CastRitual);
    }

    #[test]
    fn o_should_cycle_an_area_spell_center() {
        let key = KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::CycleAreaCenter);
    }

    #[test]
    fn f_should_open_flexible_casting() {
        let key = KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::FlexibleCasting);
    }

    #[test]
    fn g_should_open_cast_metamagic_selection() {
        let key = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::OpenMetamagicSelection);
    }

    #[test]
    fn h_should_cycle_fierce_spell_increase() {
        let key = KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE);
        assert_eq!(UiAction::from(key), UiAction::CycleFierceSpellIncrease);
    }

    #[test]
    fn tab_should_cycle_the_active_selection_mode() {
        let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::CycleSelectionMode);
    }

    #[test]
    fn u_should_open_level_up() {
        let key = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::OpenLevelUp);
    }

    #[test]
    fn backspace_should_remove_a_staged_selection() {
        let key = KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::RemoveSelection);
    }

    #[test]
    fn x_should_select_the_contextual_action() {
        let key = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::ContextAction);
    }

    #[test]
    fn v_should_toggle_dice_tray() {
        let key = KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::ToggleDiceTray);
    }

    #[test]
    fn t_should_cycle_to_the_next_theme() {
        let key = KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::NextTheme);
    }

    #[test]
    fn l_should_open_journal() {
        let key = KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE);

        assert_eq!(UiAction::from(key), UiAction::OpenJournal);
    }
}
