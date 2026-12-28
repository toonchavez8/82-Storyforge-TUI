//! Text for the Great Weapon Fighting damage-die chooser.

use crate::app::PendingWeaponDamageRerolls;

pub(super) fn weapon_reroll_story_text(pending: &PendingWeaponDamageRerolls) -> String {
    pending.text()
}

pub(super) fn weapon_reroll_actions_text(pending: &PendingWeaponDamageRerolls) -> String {
    let mut lines = vec![String::new()];
    for (index, action) in pending.actions().iter().enumerate() {
        let marker = if index == pending.cursor { ">" } else { " " };
        lines.push(format!("{marker} {action}"));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Toggle or resolve  [Esc] Cancel".into(),
    ]);
    lines.join("\n")
}
