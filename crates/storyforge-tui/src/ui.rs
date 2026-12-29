use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Constraint, Direction, Layout, Position, Rect},
    style::{Modifier, Style},
    symbols,
    text::{Line, Span, Text},
    widgets::{
        Block, BorderType, Borders, Cell, LineGauge, List, ListItem, ListState, Paragraph, Row,
        Scrollbar, ScrollbarOrientation, ScrollbarState, Table, Wrap,
    },
};

use tui_checkbox::Checkbox;

use storyforge_core::{
    Ability, AbilityScores, CharacterAggregate, CharacterSheetDefinition, CombatAction,
    CombatActor, CombatOutcome, CombatTarget, ContentId, CreationStage, CreationStepKind,
    DerivedCharacter, GameEvent, GameState, ObjectiveState, OptionDetailBlock, PlayerCharacter,
    ProficiencyDomain, QuestState, RecipeDefinition, SheetFieldDefinition, SheetFieldKind,
    SpellDefinition, SpellEffectApplication, SpellPreparation, WorldClock,
    derive_character_in_state,
};

// file imports using crate
use crate::{
    app::{
        App, CipherField, CipherOption, Focus, InventoryEntrySource, JournalTab, LevelUpMode,
        LongRestMode, Screen, ShopMode, ShortRestMode, StartMenuPage,
    },
    layout::{LayoutMode, mode_for},
    theme::Theme,
};

/// Height of the top bar and bottom bar in both compact and standard layouts.
const BAR_HEIGHT: u16 = 3;
/// Minimum height left for the body after the header and footer are drawn.
const MIN_BODY_HEIGHT: u16 = 10;

mod character;
mod cipher;
mod combat;
mod crafting;
mod creation;
mod events;
mod inventory;
mod journal;
mod layout;
mod level_up;
mod map;
mod panels;
mod school;
mod spellbook;
mod story;
mod transcript;
mod weapon_rerolls;
mod world;
#[cfg(test)]
use character::{
    SHEET_CANVAS_HEIGHT, armor_class_badge, character_inventory_lines, inventory_lines,
    proficiency_title, render_sheet_canvas,
};
use character::{
    active_condition_labels, current_hit_points, derived_value, dynamic_field_lines,
    format_rule_value, id, render_character_panel, render_character_sidebar, wallet_amount,
};
use cipher::{
    cipher_labels, render_cipher_actions, render_cipher_screen, render_condition_appearance,
    render_deferred_recipe_actions, render_metamorph_actions, render_world_conditions_actions,
};
use combat::{
    append_combat_condition_status, append_combat_separation_status,
    hostile_spell_reaction_choices, hostile_spell_reaction_title, is_persistent_form,
    protection_reaction_choices, render_combat_action_label, render_combat_battle,
};
#[cfg(test)]
use combat::{combat_player_role_label, opponent_hp_bar, selected_action_line};
#[cfg(test)]
use crafting::{crafting_duration_line, crafting_outcome_lines};
use crafting::{crafting_item_title, render_crafting_actions, render_crafting_preview};
#[cfg(test)]
use creation::creation_option_status;
use creation::{
    ability_title, casting_style_title, render_creation_details_panel, render_creation_story,
};
#[cfg(test)]
use events::{combat_event_line, spell_condition_event_line};
pub(crate) use events::{game_event_line, magical_aging_text, substance_interaction_text};
use inventory::{
    equipment_slot_title, inventory_entry_details, inventory_list_text, shop_entry_details,
    shop_list_text,
};
use journal::{
    journal_text, quest_clock_display, quest_deadline_warnings, quest_time_remaining,
    render_journal_screen, render_log_panel, render_quest_panel,
};
pub(crate) use layout::render;
use layout::{
    PaneRenderOptions, creation_summary, render_dice_tray, render_pane,
    render_pane_with_selected_line, wrapped_line_count,
};
#[cfg(test)]
use layout::{footer_spell_slots, keep_selected_line_visible};
use level_up::{level_up_details_text, render_level_up_screen};
use map::render_world_map;
use panels::{
    character_split, inventory_split, render_inventory_panel, render_inventory_screen,
    render_long_rest_screen, render_shop_screen, render_short_rest_screen, render_spellbook_screen,
};
use school::{
    class_status_title, planner_text, render_exam_actions, render_exam_details,
    render_puzzle_actions, render_puzzle_details, render_school_actions, render_school_details,
    render_wait_actions, render_wait_details, resource_actions, resource_details,
};
use spellbook::{spellbook_entry_details, spellbook_list_text};
use story::{
    foresight_roll_labels, foresight_story_hint, hunted_tracking_text, inspiration_summary,
    inspiration_text, render_actions_panel, render_detail_grid, render_map_actions,
    render_story_panel,
};
pub(crate) use story::{magic_sense_text, visual_observation_text};
pub(crate) use transcript::transcript_view;
use world::{
    companion_action_lines, companion_planner_details, known_rumor_lines, regional_details,
    render_focused_screen, secret_journal_text,
};

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Rect};
    use storyforge_core::{
        Ability, CharacterAggregate, CharacterSheetDefinition, CombatActor, CombatCondition,
        CombatTarget, ConditionDefinition, ContentId, CreationStage, DiceGroup, DiceRoll,
        DiceRollRequest, DuelHostileSpellAction, EquipmentSlot, ExhaustionPenalty,
        ExhaustionPenaltyEffect, ExhaustionRules, GameEvent, GameState, HostileSpellCast,
        HostileSpellcastingSave, Inventory, InventoryItemRules, InventoryRules, ItemDefinition,
        ItemKind, ItemQuality, RollMode, RolledDie, RuleFormula, RulesetCatalog,
        SpellEffectApplication, TimedConditionEndTrigger,
    };

    use super::{
        DerivedCharacter, SHEET_CANVAS_HEIGHT, armor_class_badge, combat_event_line,
        combat_player_role_label, crafting_duration_line, crafting_outcome_lines,
        creation_option_status, footer_spell_slots, game_event_line, inventory_lines,
        keep_selected_line_visible, render_crafting_actions, render_crafting_preview,
        render_sheet_canvas, selected_action_line, spell_condition_event_line,
    };
    use crate::app::{App, Focus, Screen};
    use crate::theme::Theme;

    #[test]
    fn opponent_health_display_hides_exact_hit_points_until_sensed() {
        assert_eq!(super::opponent_hp_bar(7, 12), "HP [########......]");
        let reading = GameEvent::CombatHitPointsSensed { hit_points: 7 };
        assert_eq!(game_event_line(&reading, &[]), "Hit point reading: 7 HP");
    }

    #[test]
    fn draught_indifference_trigger_is_reported_in_the_combat_log() {
        let event = GameEvent::TimedConditionEndedByTrigger {
            condition: ContentId::new("ww.condition.draught-of-peace-indifference").unwrap(),
            trigger: TimedConditionEndTrigger::Attacked,
            cause: Box::new(GameEvent::CombatAttackResolved {
                attacker: CombatActor::Enemy,
                target: Some(CombatTarget::Player),
                total: 8,
                target_ac: 12,
                hit: false,
            }),
        };
        assert_eq!(
            game_event_line(&event, &[]),
            "Draught of Peace indifference ended: you were attacked."
        );
    }

    #[test]
    fn accessibility_layout_snapshots() {
        use crate::accessibility::{AccessibilitySettings, BorderMode, ColorMode};

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = root.join("../../campaigns/arc-demo");
        let snapshot_dir = root.join("tests/snapshots");
        let cases = [
            (
                "compact-unicode",
                80,
                24,
                BorderMode::Unicode,
                ColorMode::TrueColor,
                false,
            ),
            (
                "compact-ascii",
                80,
                24,
                BorderMode::Ascii,
                ColorMode::NoColor,
                false,
            ),
            (
                "standard-color",
                120,
                36,
                BorderMode::Unicode,
                ColorMode::TrueColor,
                false,
            ),
            (
                "standard-no-color",
                120,
                36,
                BorderMode::Unicode,
                ColorMode::NoColor,
                false,
            ),
            (
                "reduced-motion",
                120,
                36,
                BorderMode::Unicode,
                ColorMode::Ansi16,
                true,
            ),
            (
                "too-small",
                40,
                12,
                BorderMode::Ascii,
                ColorMode::NoColor,
                true,
            ),
        ];
        for (name, width, height, border_mode, color_mode, reduced_motion) in cases {
            let mut app = App::load_new_pack(&pack).expect("load public fixture");
            app.screen = Screen::Story;
            app.settings = AccessibilitySettings {
                color_mode,
                border_mode,
                reduced_motion,
                ..AccessibilitySettings::default()
            };
            if reduced_motion {
                app.art_frame = Some(2);
            }
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| super::render(frame, &app)).unwrap();
            let buffer = terminal.backend().buffer();
            if border_mode == BorderMode::Ascii {
                assert!(buffer.content.iter().all(|cell| cell.symbol().is_ascii()));
            }
            if color_mode == ColorMode::NoColor {
                assert!(buffer.content.iter().all(|cell| {
                    cell.fg == ratatui::style::Color::Reset
                        && cell.bg == ratatui::style::Color::Reset
                }));
            }
            let rendered = (0..height)
                .map(|row| {
                    (0..width)
                        .map(|column| buffer[(column, row)].symbol())
                        .collect::<String>()
                        .trim_end()
                        .to_owned()
                })
                .collect::<Vec<_>>()
                .join("\n");
            let snapshot = snapshot_dir.join(format!("{name}.txt"));
            if std::env::var_os("UPDATE_STORYFORGE_SNAPSHOTS").is_some() {
                std::fs::create_dir_all(&snapshot_dir).unwrap();
                std::fs::write(&snapshot, format!("{rendered}\n")).unwrap();
            }
            let expected = std::fs::read_to_string(&snapshot)
                .expect("read reviewed snapshot")
                .replace("\r\n", "\n")
                .trim_end_matches('\n')
                .to_owned();
            assert_eq!(rendered, expected, "{name}");
        }
    }

    #[test]
    fn content_preferences_use_authored_alternatives() {
        use crate::accessibility::ContentPreference;

        let pack =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/arc-demo");
        let mut app = App::load_new_pack(&pack).unwrap();
        let mut scene = app.active_scene().unwrap().clone();
        let tag = ContentId::new("test.tag.fear").unwrap();
        scene.content_tags = vec![tag.clone()];
        scene.reduced_body = Some(vec!["A quiet alternative.".into()]);
        scene.skip_choice = Some("train".into());
        let original = app.scene_body(&scene);
        app.settings
            .content
            .insert(tag.to_string(), ContentPreference::Reduce);
        assert_eq!(app.scene_body(&scene), "A quiet alternative.");
        app.settings
            .content
            .insert(tag.to_string(), ContentPreference::Skip);
        assert!(app.scene_body(&scene).contains("skip action"));
        scene.skip_choice = None;
        scene.reduced_body = None;
        assert_eq!(app.scene_body(&scene), original);
    }

    #[test]
    fn quest_clock_and_remaining_time_use_world_days() {
        assert_eq!(
            super::quest_clock_display(1_440 + 18 * 60),
            "Day 2 at 18:00"
        );
        assert_eq!(
            super::quest_time_remaining(1_440 + 4 * 60 + 1),
            "1 day, 4 hours, 1 minute"
        );
        assert_eq!(super::quest_time_remaining(0), "0 minutes");
    }

    #[test]
    fn selected_action_remains_visible_when_panel_content_overflows() {
        assert_eq!(keep_selected_line_visible(0, 7, 4, 8), 4);
        assert_eq!(keep_selected_line_visible(4, 7, 4, 8), 4);
        assert_eq!(keep_selected_line_visible(4, 1, 4, 8), 1);
        assert_eq!(keep_selected_line_visible(4, 5, 4, 8), 4);
    }

    #[test]
    fn exhaustion_four_displays_the_halved_maximum_hit_points() {
        let rules = ExhaustionRules {
            maximum_level: 6,
            death_level: 6,
            long_rest_recovery_levels: 1,
            long_rest_requires_food_and_drink: true,
            penalties: vec![ExhaustionPenalty {
                minimum_level: 4,
                effect: ExhaustionPenaltyEffect::HalveMaximumHitPoints,
            }],
        };

        let hit_points = super::current_hit_points(
            &std::collections::BTreeMap::new(),
            123,
            Some(70),
            Some(&rules),
            4,
        );

        assert_eq!(hit_points, (61, 61));
    }

    #[test]
    fn combat_role_label_uses_the_ruleset_class_title() {
        let fighter_id = ContentId::new("test.class.fighter").unwrap();
        let mut character = CharacterAggregate::new(
            ContentId::new("test.ruleset").unwrap(),
            "test-fingerprint".to_owned(),
        );
        character.classes.push(storyforge_core::ClassLevel {
            class_id: fighter_id.clone(),
            level: 5,
            hit_die: 10,
        });
        let mut catalog = RulesetCatalog::default();
        catalog.classes.push(storyforge_core::ClassDefinition {
            id: fighter_id,
            title: "Fighter".to_owned(),
            hit_die: 10,
            hit_point_ability: None,
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        });

        assert_eq!(
            combat_player_role_label(Some(&character), Some(&catalog)),
            "PLAYER // FIGHTER"
        );
        assert_eq!(combat_player_role_label(None, None), "PLAYER // CASTER");
        character.classes.push(storyforge_core::ClassLevel {
            class_id: ContentId::new("test.class.wizard").unwrap(),
            level: 1,
            hit_die: 6,
        });
        assert_eq!(
            combat_player_role_label(Some(&character), Some(&catalog)),
            "PLAYER // MULTICLASS"
        );
    }

    #[test]
    fn selected_creation_option_is_kept_visible_when_the_list_overflows() {
        let app = App {
            screen: Screen::Creation,
            ..App::default()
        };
        let content = (1..=26)
            .map(|option| {
                if option == 26 {
                    format!("> {option}. Episkey")
                } else {
                    format!("  {option}. Spell")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        let selected_line = selected_action_line(&app, &content, true).unwrap();
        assert_eq!(selected_line, 25);

        let viewport_height = 9;
        let max_scroll = u16::try_from(content.lines().count() - viewport_height).unwrap();
        let scroll = keep_selected_line_visible(
            0,
            u16::try_from(selected_line).unwrap(),
            u16::try_from(viewport_height).unwrap(),
            max_scroll,
        );

        assert_eq!(scroll, 17);
        assert_eq!(selected_action_line(&app, &content, false), None);
    }

    #[test]
    fn spell_condition_log_uses_ruleset_title_and_round_duration() {
        let condition_id = ContentId::new("ww.condition.slug-vomiting").unwrap();
        let definitions = [ConditionDefinition {
            id: condition_id.clone(),
            title: "Slug-vomiting".to_owned(),
            description: String::new(),
            prevents_actions: false,
            prevents_hostile_actions: false,
            ends_when_harmed_by_player: false,
            attack_rolls_against: None,
            attack_rolls_by: None,
            auto_fail_saves: Vec::new(),
            disadvantage_on_saves: Vec::new(),
            saving_throw_damage_adjustment: None,
            tags: Vec::new(),
            saving_throw_advantage_against: Vec::new(),
            sustained_action: None,
            movement_restriction: None,
            armor_class_modifier: None,
            saving_throw_modifiers: std::collections::BTreeMap::new(),
            movement_trigger: None,
            action_escape_ability: None,
            stabilization_check: None,
        }];
        let current = vec![CombatCondition {
            appearance_description: None,
            target: CombatTarget::Enemy,
            condition: condition_id.clone(),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: 1,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        }];
        let applications = [SpellEffectApplication::ConditionsChanged {
            target: CombatTarget::Enemy,
            condition: condition_id,
            source_spell: None,
            source_spell_level: None,
            previous: Vec::new(),
            current,
            temporary_exhaustion: None,
        }];

        assert_eq!(
            spell_condition_event_line(&applications, &definitions).as_deref(),
            Some("Opponent gained Slug-vomiting (1 round)")
        );
    }

    #[test]
    fn combat_log_describes_movement_spent_dancing_in_place() {
        let line = combat_event_line(&GameEvent::CombatMoved {
            actor: CombatActor::Enemy,
            previous_distance_feet: 60,
            current_distance_feet: 60,
            movement_spent_feet: Some(30),
        });

        assert_eq!(line, "Opponent spent 30 ft dancing in place.");
    }

    #[test]
    fn combat_log_names_stable_additional_opponent_attacks() {
        let line = combat_event_line(&GameEvent::CombatOpponentAttackResolved {
            attacker: storyforge_core::OpponentId(7),
            total: 18,
            target_ac: 15,
            hit: true,
        });

        assert_eq!(line, "Opponent 7 attack 18 vs AC 15 (hit)");
    }

    #[test]
    fn combat_log_describes_a_spell_attack_stopped_by_a_ward() {
        let line = game_event_line(
            &GameEvent::CombatHostileSpellCast(Box::new(HostileSpellCast {
                action: DuelHostileSpellAction {
                    spell: ContentId::new("ww.spell.expelliarmus").unwrap(),
                    cast_level: 1,
                    caster_level: 3,
                    save_dc: 12,
                    spell_attack_bonus: Some(4),
                    spellcasting_ability_modifier: Some(2),
                    directly_targeted: vec![CombatTarget::Player],
                    area_targets: Vec::new(),
                },
                casting_save: None,
                applications: vec![SpellEffectApplication::SpellAttackWardPrevented {
                    target: CombatTarget::Player,
                    condition: ContentId::new("ww.condition.protego").unwrap(),
                    spell_level: 1,
                    proficiency_bonus: 2,
                }],
                condition_resistance: None,
            })),
            &[],
        );

        assert_eq!(
            line,
            "Spell ward stopped opponent's ww.spell.expelliarmus (level 1; threshold 1)"
        );
    }

    #[test]
    fn combat_log_reports_a_cantis_spellcasting_failure() {
        let line = game_event_line(
            &GameEvent::CombatHostileSpellCast(Box::new(HostileSpellCast {
                action: DuelHostileSpellAction {
                    spell: ContentId::new("ww.spell.expelliarmus").unwrap(),
                    cast_level: 1,
                    caster_level: 3,
                    save_dc: 12,
                    spell_attack_bonus: Some(4),
                    spellcasting_ability_modifier: Some(2),
                    directly_targeted: vec![CombatTarget::Player],
                    area_targets: Vec::new(),
                },
                casting_save: Some(HostileSpellcastingSave {
                    condition: ContentId::new("ww.condition.cantis").unwrap(),
                    ability: Ability::Intelligence,
                    roll: DiceRoll {
                        request: DiceRollRequest {
                            label: "Cantis Intelligence save".to_owned(),
                            dice: vec![DiceGroup {
                                count: 1,
                                sides: 20,
                            }],
                            modifier: 0,
                            mode: RollMode::Normal,
                            drop_lowest: 0,
                            drop_highest: 0,
                            d20_floor: None,
                        },
                        dice: vec![RolledDie {
                            sides: 20,
                            value: 3,
                            kept: true,
                        }],
                        total: 3,
                    },
                    dc: 14,
                    penalty_condition: None,
                    penalty_roll: None,
                    success: false,
                }),
                applications: Vec::new(),
                condition_resistance: None,
            })),
            &[],
        );

        assert_eq!(
            line,
            "Opponent failed the INT save to cast a verbal spell; spell wasted"
        );
    }

    #[test]
    fn combat_log_describes_boss_condition_clearing() {
        let line = combat_event_line(&GameEvent::CombatBossConditionCleared {
            phase: ContentId::new("test.boss.clear").unwrap(),
            condition: ContentId::new("test.condition.poisoned").unwrap(),
        });
        assert_eq!(
            line,
            "Phase test.boss.clear cleared test.condition.poisoned from the opponent"
        );
    }

    #[test]
    fn combat_log_describes_action_removing_a_condition() {
        let line = combat_event_line(&GameEvent::CombatConditionRemovedByAction {
            target: CombatTarget::Enemy,
            condition: ContentId::new("ww.condition.obscuro").unwrap(),
            condition_title: "Obscuro Blindfold".to_owned(),
            previous_conditions: Vec::new(),
            remaining_conditions: Vec::new(),
        });

        assert_eq!(
            line,
            "Opponent spent its action to remove Obscuro Blindfold"
        );

        let player_line = combat_event_line(&GameEvent::CombatConditionRemovedByAction {
            target: CombatTarget::Player,
            condition: ContentId::new("ww.condition.obscuro").unwrap(),
            condition_title: "Obscuro Blindfold".to_owned(),
            previous_conditions: Vec::new(),
            remaining_conditions: Vec::new(),
        });
        assert_eq!(
            player_line,
            "You spent your action to remove Obscuro Blindfold"
        );
    }

    #[test]
    fn footer_spell_slots_use_ruleset_derived_remaining_values() {
        let mut derived = DerivedCharacter::default();
        derived.spell_slots.insert(
            1,
            storyforge_core::CharacterResource {
                current: 0,
                maximum: 2,
            },
        );
        derived.spell_slots.insert(
            2,
            storyforge_core::CharacterResource {
                current: 0,
                maximum: 1,
            },
        );

        assert_eq!(
            footer_spell_slots(Some(&derived), None),
            vec![(1, 0, 2), (2, 0, 1)]
        );
    }

    #[test]
    fn selected_trait_exposes_its_selection_order() {
        let mut app = App::default();
        let trait_id = ContentId::new("academy.trait.brave").expect("valid test ID");
        app.creation.stage = CreationStage::Traits;
        app.creation.draft.traits.push(trait_id.clone());

        let status = creation_option_status(&app, 0, &trait_id, 0, 0);

        assert_eq!(status, " [selected 1/2]");
    }

    #[test]
    fn crafting_screen_explains_when_no_recipe_is_known() {
        let app = App::default();

        assert!(render_crafting_actions(&app).contains("No recipes have been learned"));
        assert!(render_crafting_preview(&app).contains("No known recipes are available"));
    }

    #[test]
    fn crafting_preview_explains_the_no_check_standard_result() {
        let preview = storyforge_core::CraftingPreview {
            recipe: storyforge_core::ContentId::new("test.recipe.no-check")
                .expect("test recipe ID is valid"),
            check: None,
            check_modifier: None,
            ingredients: Vec::new(),
            duration_minutes: 0,
            current_minute: Some(0),
            completion_minute: Some(0),
            due_schedules: Vec::new(),
            blocked_reason: None,
            ingredient_quality: None,
            quality_outcome: None,
        };

        assert_eq!(
            crafting_outcome_lines(&App::default(), &preview),
            [
                "Check: None (crafting uses no roll).".to_owned(),
                "Result: standard outcome.".to_owned(),
            ]
        );
        assert_eq!(crafting_duration_line(0), "Duration: Instant");
    }

    #[test]
    fn crafting_preview_explains_the_assessed_quality_matrix_result() {
        let preview = storyforge_core::CraftingPreview {
            recipe: storyforge_core::ContentId::new("test.recipe.potion")
                .expect("test recipe ID is valid"),
            check: None,
            check_modifier: None,
            ingredients: Vec::new(),
            duration_minutes: 0,
            current_minute: None,
            completion_minute: None,
            due_schedules: Vec::new(),
            blocked_reason: None,
            ingredient_quality: Some(storyforge_core::IngredientQuality::Superior),
            quality_outcome: Some(storyforge_core::CraftOutcome::Exceptional),
        };

        assert_eq!(
            crafting_outcome_lines(&App::default(), &preview),
            [
                "Input grade: Superior (DM-assessed).".to_owned(),
                "Result: Exceptional (quality matrix; no roll).".to_owned(),
            ]
        );
    }

    #[test]
    fn cipher_screen_shows_saved_text_and_scroll_controls() {
        let mut state = GameState::new(ContentId::new("test.scene").unwrap());
        let cipher: storyforge_core::WrittenCipher = ron::from_str(
            r#"(id: 1, title: "Gate note", ciphertext: "Encoded", difficulty: 15, plaintext: "Meet at dusk")"#,
        ).unwrap();
        state.ciphers.insert(cipher.id, cipher);
        let app = App {
            engine: storyforge_core::GameEngine::new(state, 0),
            screen: Screen::Ciphers,
            ..App::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| super::render(frame, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        let rendered = (0..buffer.area.height)
            .map(|row| {
                (0..buffer.area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("Gate note"), "{rendered}");
        assert!(rendered.contains("Decipher DC: 15"), "{rendered}");
        assert!(rendered.contains("Original: Meet at dusk"), "{rendered}");
        assert!(rendered.contains("scroll details"), "{rendered}");
    }

    #[test]
    fn inventory_screen_renders_its_empty_state_and_controls() {
        let app = App {
            screen: Screen::Inventory,
            ..App::default()
        };
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("test terminal should build");

        terminal
            .draw(|frame| super::render(frame, &app))
            .expect("inventory frame should render");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        let rendered = (0..area.height)
            .map(|row| {
                (0..area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("Starting Kit & Inventory"));
        assert!(rendered.contains("No starting or carried items."));
        assert!(rendered.contains("Enter"));
        assert!(rendered.contains("unattune"));
    }

    #[test]
    fn shop_screen_renders_location_empty_state_and_controls() {
        let app = App {
            screen: Screen::Shop,
            ..App::default()
        };
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("test terminal should build");

        terminal
            .draw(|frame| super::render(frame, &app))
            .expect("shop frame should render");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        let rendered = (0..area.height)
            .map(|row| {
                (0..area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("Shop - Buy"));
        assert!(rendered.contains("World location is unavailable."));
        assert!(rendered.contains("Tab"));
        assert!(rendered.contains("trade"));
    }

    #[test]
    fn spellbook_screen_renders_empty_state_and_navigation_controls() {
        let app = App {
            screen: Screen::Spellbook,
            ..App::default()
        };
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("test terminal should build");

        terminal
            .draw(|frame| super::render(frame, &app))
            .expect("spellbook frame should render");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        let rendered = (0..area.height)
            .map(|row| {
                (0..area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("Known Spells"));
        assert!(rendered.contains("Create a character"));
        assert!(rendered.contains("select"));
        assert!(rendered.contains("return"));
        assert!(!rendered.contains("prepare/unprepare"));
    }

    #[test]
    fn level_up_screen_shows_why_progression_is_unavailable() {
        let app = App {
            screen: Screen::LevelUp,
            level_up_message: Some("Level 3 adds a Metamagic choice.".to_owned()),
            ..App::default()
        };
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("test terminal should build");

        terminal
            .draw(|frame| super::render(frame, &app))
            .expect("level-up frame should render");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        let rendered = (0..area.height)
            .map(|row| {
                (0..area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("Level-up Unavailable"));
        assert!(rendered.contains("Metamagic"));
        assert!(rendered.contains("Esc"));
    }

    #[test]
    fn armor_class_badge_should_emphasize_the_shield_and_value() {
        let badge = armor_class_badge(17);

        assert!(badge[1].contains("⛨ AC"));
        assert!(badge[2].contains("17"));
        assert_eq!(badge[0].chars().count(), badge[3].chars().count());
    }

    #[test]
    fn equipment_panel_should_resolve_item_names_and_quantities() {
        let parchment = ContentId::new("academy.item.parchment").expect("valid test ID");
        let quill = ContentId::new("academy.item.quill").expect("valid test ID");
        let catalog = RulesetCatalog {
            items: vec![
                ItemDefinition {
                    id: parchment.clone(),
                    title: "Parchment Roll".to_owned(),
                    kind: ItemKind::Equipment,
                    description: String::new(),
                    tags: std::collections::BTreeSet::new(),
                    modifiers: std::collections::BTreeMap::new(),
                    use_effects: std::collections::BTreeMap::new(),
                    inventory: None,
                    armor_proficiency: None,
                    armor_strength_requirement: None,
                    equipped_skill_disadvantage: None,
                    weapon_profile: None,
                },
                ItemDefinition {
                    id: quill.clone(),
                    title: "Quill".to_owned(),
                    kind: ItemKind::Tool,
                    description: String::new(),
                    tags: std::collections::BTreeSet::new(),
                    modifiers: std::collections::BTreeMap::new(),
                    use_effects: std::collections::BTreeMap::new(),
                    inventory: None,
                    armor_proficiency: None,
                    armor_strength_requirement: None,
                    equipped_skill_disadvantage: None,
                    weapon_profile: None,
                },
            ],
            ..RulesetCatalog::default()
        };

        let lines = inventory_lines(&[parchment.clone(), quill, parchment], &catalog);

        assert_eq!(lines, ["  - 2 × Parchment Roll", "  - Quill"]);
    }

    #[test]
    fn configured_sheet_shows_carried_and_equipped_runtime_items() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2014-srd");
        let ruleset = storyforge_content::load_ruleset(&root).unwrap();
        let rules = ruleset.inventory_rules().unwrap();
        let mut character =
            CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
        character
            .inventory
            .push(ContentId::new("srd2014.item.spellbook").unwrap());
        let mut state = GameState::new(ContentId::new("test.scene.start").unwrap());
        state.inventory = Inventory::new(8);
        state.money = storyforge_core::Money::new(15).unwrap();
        state
            .inventory
            .add_stack(ContentId::new("core.item.rations").unwrap(), 2, &rules)
            .unwrap();
        let armor = state
            .inventory
            .add_unique_item(
                ContentId::new("srd2014.item.leather-armor").unwrap(),
                None,
                ItemQuality::Standard,
                Some("Fitted Armor".to_owned()),
                &rules,
            )
            .unwrap();
        state
            .equipment
            .equip(&state.inventory, armor, &rules)
            .unwrap();
        let field = ruleset
            .sheet
            .sections
            .iter()
            .flat_map(|section| &section.fields)
            .find(|field| field.kind == storyforge_core::SheetFieldKind::Inventory)
            .unwrap();
        let lines = super::dynamic_field_lines(
            field,
            &character,
            &DerivedCharacter::default(),
            &ruleset.catalog,
            &state,
        );
        assert!(lines.contains(&"  - Spellbook".to_owned()));
        assert!(lines.contains(&"  Wallet: 15 base units".to_owned()));
        assert!(lines.contains(&"  - 2 × Rations".to_owned()));
        assert!(lines.contains(&"  - Fitted Armor (equipped: Robe)".to_owned()));
        state.equipment.unequip(armor).unwrap();
        let lines = super::character_inventory_lines(&character, &state, &ruleset.catalog);
        assert!(lines.contains(&"  - Fitted Armor".to_owned()));
        assert!(!lines.iter().any(|line| line.contains("equipped:")));
        let sword = ContentId::new("srd2014.item.shortsword").unwrap();
        let first = state
            .inventory
            .add_unique_item(sword.clone(), None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let second = state
            .inventory
            .add_unique_item(sword, None, ItemQuality::Standard, None, &rules)
            .unwrap();
        state
            .equipment
            .equip(&state.inventory, first, &rules)
            .unwrap();
        state
            .equipment
            .equip_offhand_with_character(&state.inventory, second, &rules, None)
            .unwrap();
        let lines = super::character_inventory_lines(&character, &state, &ruleset.catalog);
        assert!(lines.contains(&"  - Shortsword (equipped: Weapon)".to_owned()));
        assert!(lines.contains(&"  - Shortsword (equipped: Off hand)".to_owned()));
        state.money = storyforge_core::Money::new(4).unwrap();
        let saved = ron::ser::to_string(&state).unwrap();
        let resumed: GameState = ron::from_str(&saved).unwrap();
        let lines = super::dynamic_field_lines(
            field,
            &character,
            &DerivedCharacter::default(),
            &ruleset.catalog,
            &resumed,
        );
        assert!(lines.contains(&"  Wallet: 4 base units".to_owned()));
    }

    #[test]
    fn character_sheet_should_include_equipped_item_modifiers() {
        let item_id = ContentId::new("test.item.protective-wand").expect("valid item ID");
        let armor_class = ContentId::new("core.derived.armor_class").expect("valid derived ID");
        let profile = InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Wand),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        let mut modifiers = std::collections::BTreeMap::new();
        modifiers.insert(armor_class, vec![RuleFormula::Constant(2)]);
        let catalog = RulesetCatalog {
            items: vec![ItemDefinition {
                id: item_id.clone(),
                title: "Protective Wand".to_owned(),
                kind: ItemKind::Equipment,
                description: String::new(),
                tags: std::collections::BTreeSet::new(),
                modifiers,
                use_effects: std::collections::BTreeMap::new(),
                inventory: Some(profile.clone()),
                armor_proficiency: None,
                armor_strength_requirement: None,
                equipped_skill_disadvantage: None,
                weapon_profile: None,
            }],
            ..RulesetCatalog::default()
        };
        let mut character = CharacterAggregate::new(
            ContentId::new("test.ruleset").expect("valid ruleset ID"),
            "test-fingerprint".to_owned(),
        );
        character.abilities.insert(
            ContentId::new("core.ability.dexterity").expect("valid ability ID"),
            14,
        );
        let mut inventory_rules = InventoryRules::new();
        inventory_rules
            .insert(item_id.clone(), profile)
            .expect("item profile is valid");
        let mut state = GameState::new(ContentId::new("test.scene.start").expect("valid scene ID"));
        state.inventory = Inventory::new(2);
        let instance = state
            .inventory
            .add_unique_item(item_id, None, ItemQuality::Standard, None, &inventory_rules)
            .expect("wand fits");
        state
            .equipment
            .equip(&state.inventory, instance, &inventory_rules)
            .expect("wand equips");

        let mut canvas = Buffer::empty(Rect::new(0, 0, 80, SHEET_CANVAS_HEIGHT));
        render_sheet_canvas(
            &mut canvas,
            80,
            &character,
            &CharacterSheetDefinition {
                title: "Test Sheet".to_owned(),
                sections: Vec::new(),
            },
            &catalog,
            &state,
            Theme::default(),
        );
        let rendered = canvas
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>();

        assert!(rendered.contains("14"));
    }

    #[test]
    fn configured_languages_field_shows_typed_language_proficiencies() {
        let ruleset_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let ruleset = storyforge_content::load_ruleset(&ruleset_path)
            .expect("the Academy W&W ruleset should load");
        let mut character =
            CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
        let feat = ruleset
            .catalog
            .options
            .iter()
            .find(|option| option.id.as_str() == "ww.feat.goblin-cunning")
            .expect("the House feat choice should define Goblin Cunning");
        storyforge_core::apply_option(&mut character, feat, &ruleset.catalog)
            .expect("the feat should grant its typed proficiency");
        let state = GameState::new(ContentId::new("test.scene.start").unwrap());
        let mut canvas = Buffer::empty(Rect::new(0, 0, 80, SHEET_CANVAS_HEIGHT));
        render_sheet_canvas(
            &mut canvas,
            80,
            &character,
            &ruleset.sheet,
            &ruleset.catalog,
            &state,
            Theme::default(),
        );
        let rendered = canvas
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>();

        assert!(rendered.contains("Languages"));
        let language_panel = rendered
            .split("Languages:")
            .nth(1)
            .and_then(|content| content.split("Spell Slots").next())
            .expect("the configured language panel should render");
        assert!(language_panel.contains("Gobbledegook"));
        assert!(!language_panel.contains("Goblin Cunning"));
        assert_eq!(
            super::proficiency_title(
                storyforge_core::ProficiencyDomain::Language,
                &ContentId::new("ww.language.parseltongue").unwrap(),
                &ruleset.catalog,
            ),
            "Parseltongue"
        );
    }

    #[test]
    fn character_sheet_shows_typed_tool_proficiencies_by_catalog_name() {
        let ruleset_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let ruleset = storyforge_content::load_ruleset(&ruleset_path)
            .expect("the Academy W&W ruleset should load");
        let mut character =
            CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
        let potioneer = ruleset
            .catalog
            .options
            .iter()
            .find(|option| option.id.as_str() == "ww.background.potioneer")
            .expect("the W&W background should define Potioneer");
        storyforge_core::apply_option(&mut character, potioneer, &ruleset.catalog)
            .expect("Potioneer should grant its typed tool proficiency");
        let state = GameState::new(ContentId::new("test.scene.start").unwrap());
        let mut canvas = Buffer::empty(Rect::new(0, 0, 80, SHEET_CANVAS_HEIGHT));
        render_sheet_canvas(
            &mut canvas,
            80,
            &character,
            &ruleset.sheet,
            &ruleset.catalog,
            &state,
            Theme::default(),
        );
        let rendered = canvas
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>();

        let field = ruleset
            .sheet
            .sections
            .iter()
            .flat_map(|section| &section.fields)
            .find(|field| field.kind == storyforge_core::SheetFieldKind::ToolProficiencies)
            .expect("the configured sheet should expose tool proficiencies");
        let derived = storyforge_core::derive_character(&character, &ruleset.catalog).unwrap();
        let lines =
            super::dynamic_field_lines(field, &character, &derived, &ruleset.catalog, &state);
        assert!(lines.iter().any(|line| line.contains("Potioneer's Kit")));
        assert!(rendered.contains("Tool Proficiencies"));
        assert!(rendered.contains("Potioneer's Kit"));
        assert!(!rendered.contains("ww.item.potioneers-kit"));
    }

    #[test]
    fn character_sheet_shows_ruleset_named_world_conditions_and_duration() {
        let ruleset_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let ruleset = storyforge_content::load_ruleset(&ruleset_path)
            .expect("the Academy W&W ruleset should load");
        let condition = ruleset
            .catalog
            .conditions
            .iter()
            .find(|definition| definition.stabilization_check.is_some())
            .expect("the ruleset should define its Ferula stabilization condition");
        let character =
            CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
        let mut state = GameState::new(ContentId::new("test.scene.start").unwrap());
        let mut world = storyforge_core::WorldState::new(
            ContentId::new("test.location.start").unwrap(),
            true,
            Vec::new(),
        );
        world.timed_conditions.push(CombatCondition {
            appearance_description: None,
            target: CombatTarget::Player,
            condition: condition.id.clone(),
            source_spell: Some(ContentId::new("ww.spell.ferula").unwrap()),
            source_spell_level: Some(1),
            concentration_slot_level: None,
            rounds_remaining: 100,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        state.world = Some(world);

        let mut canvas = Buffer::empty(Rect::new(0, 0, 80, SHEET_CANVAS_HEIGHT));
        render_sheet_canvas(
            &mut canvas,
            80,
            &character,
            &ruleset.sheet,
            &ruleset.catalog,
            &state,
            Theme::default(),
        );
        let rendered = canvas
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>();

        assert!(rendered.contains(&condition.title));
        assert!(rendered.contains("100 rounds"));
    }

    #[test]
    fn world_condition_menu_uses_catalog_title_and_marks_the_selection() {
        let pack =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let campaign = storyforge_content::load_campaign(&pack)
            .expect("the Academy campaign and W&W catalog should load");
        let condition = campaign
            .ruleset
            .catalog
            .conditions
            .iter()
            .find(|definition| definition.id.as_str() == "ww.condition.novum-spirare")
            .expect("the W&W catalog should define Novum Spirare");
        let title = condition.title.clone();
        let mut world = storyforge_core::WorldState::new(
            campaign.world.locations[0].id.clone(),
            campaign.world.locations[0].can_rest,
            Vec::new(),
        );
        world.timed_conditions.push(CombatCondition {
            appearance_description: None,
            target: CombatTarget::Player,
            condition: condition.id.clone(),
            source_spell: Some(ContentId::new("ww.spell.novum-spirare").unwrap()),
            source_spell_level: Some(3),
            concentration_slot_level: None,
            rounds_remaining: 14_400,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        let mut state = GameState::new(campaign.manifest.entry_scene.clone());
        state.world = Some(world);
        let app = App {
            engine: storyforge_core::GameEngine::new_with_ruleset(
                state,
                42,
                InventoryRules::default(),
                campaign.ruleset.catalog.clone(),
            ),
            campaign: Some(campaign),
            screen: Screen::WorldConditions,
            focus: Focus::Actions,
            ..App::default()
        };

        let actions = super::render_world_conditions_actions(&app);

        assert!(actions.contains(&format!("Dismiss {title} with an action")));
        assert!(actions.contains("[Enter] Dismiss"));
        assert_eq!(super::selected_action_line(&app, &actions, true), Some(1));
    }
}
