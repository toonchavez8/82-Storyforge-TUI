//! Integration tests for core character math helpers.

use storyforge_core::{ability_modifier, proficiency_bonus};

#[test]
fn ability_modifiers_round_down_for_odd_scores() {
    let cases = [(8, -1), (9, -1), (10, 0), (11, 0), (12, 1), (18, 4)];

    for (score, expected) in cases {
        assert_eq!(ability_modifier(score), expected, "score {score}");
    }
}

#[test]
fn proficiency_changes_at_level_boundaries() {
    let cases = [
        (1, 2),
        (4, 2),
        (5, 3),
        (8, 3),
        (9, 4),
        (12, 4),
        (13, 5),
        (16, 5),
        (17, 6),
        (20, 6),
    ];

    for (level, expected) in cases {
        assert_eq!(proficiency_bonus(level), expected, "level {level}");
    }
}
