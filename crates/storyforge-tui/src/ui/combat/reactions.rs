//! Render pending combat and spell reaction choices.

use super::super::{App, CombatTarget};

pub(in crate::ui) fn render_pending_additional_opponent_foresight(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingAdditionalOpponentForesight,
    mut lines: Vec<String>,
) -> String {
    let name = combat
        .setup
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == pending.attacker)
        .map_or_else(
            || format!("opponent {}", pending.attacker.0),
            |opponent| opponent.name.clone(),
        );
    lines.extend([
        String::new(),
        format!("FORESIGHT: {name} is about to attack."),
        "Choose a recorded d20, or let the attack roll normally.".to_owned(),
        "[1-3] Use stored roll  [Enter/Esc] Roll normally".to_owned(),
    ]);
    for (index, value) in app.engine.state().foresight_rolls.iter().enumerate() {
        lines.push(format!("Foresight {} = {value}", index + 1));
    }
    lines.join("\n")
}

pub(in crate::ui) fn render_pending_additional_opponent_condition_foresight(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingAdditionalOpponentConditionForesight,
    mut lines: Vec<String>,
) -> String {
    let opponent = combat
        .setup
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == pending.attacker)
        .map_or_else(
            || format!("opponent {}", pending.attacker.0),
            |opponent| opponent.name.clone(),
        );
    let condition = app
        .campaign
        .as_ref()
        .map(|campaign| &campaign.ruleset.catalog)
        .into_iter()
        .flat_map(|ruleset| ruleset.conditions.iter())
        .find(|condition| condition.id == pending.condition)
        .map_or(pending.condition.as_str(), |condition| {
            condition.title.as_str()
        });
    let ability = app
        .campaign
        .as_ref()
        .map(|campaign| &campaign.ruleset.catalog)
        .into_iter()
        .flat_map(|ruleset| ruleset.abilities.iter())
        .find(|ability| ability.id == pending.ability)
        .map_or(pending.ability.as_str(), |ability| ability.title.as_str());
    lines.extend([
        format!("FORESIGHT: {opponent} is making a {condition} save."),
        format!("{ability} vs DC {}.", pending.dc),
        "[1-3] Use stored d20  [Enter/Esc] Roll normally".to_owned(),
    ]);
    for (index, value) in app.engine.state().foresight_rolls.iter().enumerate() {
        lines.push(format!("Foresight {} = {value}", index + 1));
    }
    lines.join("\n")
}

/// Keeps the terminal prompt and transcript choices aligned for Protection.
pub(in crate::ui) fn protection_reaction_choices(
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingProtectionAttack,
) -> Vec<String> {
    let target_name = match pending.target {
        CombatTarget::Ally(id) => combat
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.allies.iter().find(|ally| ally.id == id))
            .map_or_else(|| format!("ally {}", id.0), |ally| ally.name.clone()),
        _ => "the ally".to_owned(),
    };
    vec![
        format!("Use Protection for {target_name} (impose disadvantage)"),
        format!("Let {} attack {target_name}", combat.setup.enemy_name),
    ]
}

pub(in crate::ui) fn render_pending_protection_reaction(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingProtectionAttack,
    mut lines: Vec<String>,
) -> String {
    let choices = protection_reaction_choices(combat, pending);
    let selected = app.engine.state().selected_choice % choices.len();
    lines.extend([
        String::new(),
        format!(
            "REACTION: {} attacks an ally within 5 feet.",
            combat.setup.enemy_name
        ),
        "Protection requires a shield and spends your reaction.".to_owned(),
    ]);
    for (index, choice) in choices.iter().enumerate() {
        lines.push(format!(
            "{} {choice}",
            if index == selected { ">" } else { " " }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Let attack proceed".to_owned(),
    ]);
    lines.join("\n")
}

pub(in crate::ui) fn render_pending_hostile_spell_reaction(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingEnemySpell,
    mut lines: Vec<String>,
) -> String {
    let options = app.pending_hostile_spell_options();
    lines.push(String::new());
    lines.push(hostile_spell_reaction_title(app, combat, pending));
    if let Some(options) = options.as_ref() {
        lines.push(format!(
            "Spell Deflection costs {} Sorcery Points.",
            options.cost
        ));
        if options.has_saving_throw {
            lines.push("You automatically succeed on your saving throw.".to_owned());
        } else {
            lines.push("Without redirection, the spell has no effect on you.".to_owned());
        }
    }
    let choices = hostile_spell_reaction_choices(app, combat);
    let selected = app.engine.state().selected_choice % choices.len();
    for (index, choice) in choices.iter().enumerate() {
        lines.push(format!(
            "{} {choice}",
            if index == selected { ">" } else { " " }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Allow spell".to_owned(),
    ]);
    lines.join("\n")
}

pub(in crate::ui) fn hostile_spell_reaction_title(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingEnemySpell,
) -> String {
    let spell_title = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == pending.action.spell)
        })
        .map_or_else(
            || pending.action.spell.to_string(),
            |spell| spell.title.clone(),
        );
    format!("REACTION: {} casts {spell_title}.", combat.setup.enemy_name)
}

/// Keeps the numbered transcript choices in the same order as the reaction menu.
pub(in crate::ui) fn hostile_spell_reaction_choices(
    app: &App,
    combat: &storyforge_core::CombatState,
) -> Vec<String> {
    let mut choices = Vec::new();
    if let Some(options) = app.pending_hostile_spell_options() {
        choices.push("Deflect without redirection".to_owned());
        choices.extend(options.redirect_targets.iter().map(|target| match target {
            CombatTarget::Player => "Redirect to you".to_owned(),
            CombatTarget::Enemy => format!("Redirect to {}", combat.setup.enemy_name),
            CombatTarget::AdditionalOpponent(id) => {
                let name = combat
                    .setup
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == *id)
                    .map_or_else(
                        || format!("opponent {}", id.0),
                        |opponent| opponent.name.clone(),
                    );
                format!("Redirect to {name}")
            }
            CombatTarget::Ally(id) => format!("Redirect to ally {}", id.0),
        }));
    }
    if let Some(options) = app.pending_hostile_spell_interruption_options() {
        let title = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id == options.spell)
            })
            .map_or_else(|| options.spell.to_string(), |spell| spell.title.clone());
        for slot_level in &options.slot_levels {
            choices.push(format!("Cast {title} at level {slot_level}"));
        }
    }
    if let Some(options) = app.pending_targeted_spell_reaction_options() {
        let title = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id == options.spell)
            })
            .map_or_else(|| options.spell.to_string(), |spell| spell.title.clone());
        for slot_level in &options.slot_levels {
            choices.push(format!("Cast {title} at level {slot_level}"));
        }
    }
    if let Some(counter) = app.pending_prepared_counter() {
        choices.push(format!("Use {} (DC {})", counter.title, counter.difficulty));
    }
    choices.push("Allow the spell to resolve".to_owned());
    choices
}

pub(in crate::ui) fn render_pending_hazard_resistance(
    app: &App,
    pending: &storyforge_core::PendingHazardResistance,
    mut lines: Vec<String>,
) -> String {
    let condition = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .conditions
                .iter()
                .find(|definition| definition.id == pending.condition)
        })
        .map_or_else(
            || pending.condition.to_string(),
            |definition| definition.title.clone(),
        );
    let resource = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .resources
                .iter()
                .find(|definition| definition.id == pending.resource)
        })
        .map_or_else(
            || pending.resource.to_string(),
            |definition| definition.title.clone(),
        );
    lines.extend([
        String::new(),
        format!("REACTION: {} applied {condition}.", pending.hazard),
        format!("Use {resource} to resist the condition?"),
    ]);
    for (index, choice) in ["Resist the condition", "Let the condition remain"]
        .iter()
        .enumerate()
    {
        lines.push(format!(
            "{} {choice}",
            if index == app.engine.state().selected_choice % 2 {
                ">"
            } else {
                " "
            }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Let condition remain".to_owned(),
    ]);
    lines.join("\n")
}

pub(in crate::ui) fn render_pending_condition_resistance(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingConditionResistance,
    mut lines: Vec<String>,
) -> String {
    let spell_title = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == pending.source_spell)
        })
        .map_or_else(
            || pending.source_spell.to_string(),
            |spell| spell.title.clone(),
        );
    let (resource_title, uses) = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            let title = campaign
                .ruleset
                .catalog
                .resources
                .iter()
                .find(|resource| resource.id == pending.resource)
                .map_or_else(
                    || pending.resource.to_string(),
                    |resource| resource.title.clone(),
                );
            let uses = app
                .engine
                .state()
                .character
                .as_ref()?
                .resources
                .get(&pending.resource)?
                .current;
            Some((title, uses))
        })
        .unwrap_or_else(|| (pending.resource.to_string(), 0));
    lines.extend([
        String::new(),
        format!(
            "REACTION: {}'s {spell_title} applied a condition.",
            combat.setup.enemy_name
        ),
        format!("{resource_title}: {uses} use(s) available."),
        "Choose one condition to resist:".to_owned(),
    ]);
    let choices = pending
        .conditions
        .iter()
        .map(|condition| {
            app.campaign
                .as_ref()
                .and_then(|campaign| {
                    campaign
                        .ruleset
                        .catalog
                        .conditions
                        .iter()
                        .find(|definition| definition.id == *condition)
                })
                .map_or_else(
                    || condition.to_string(),
                    |definition| definition.title.clone(),
                )
        })
        .chain(std::iter::once("Let the condition remain".to_owned()))
        .collect::<Vec<_>>();
    let selected = app.engine.state().selected_choice % choices.len();
    for (index, choice) in choices.iter().enumerate() {
        lines.push(format!(
            "{} {choice}",
            if index == selected { ">" } else { " " }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Let condition remain".to_owned(),
    ]);
    lines.join("\n")
}

pub(in crate::ui) fn render_pending_combat_reaction(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingEnemyAttack,
    mut lines: Vec<String>,
) -> String {
    let attacker_name = pending
        .attacker_opponent
        .and_then(|id| {
            combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
                .map(|opponent| opponent.name.as_str())
        })
        .unwrap_or(combat.setup.enemy_name.as_str());
    lines.push(String::new());
    lines.push(format!(
        "REACTION: {} hit ({} vs AC {}).",
        attacker_name, pending.roll.total, pending.target_ac
    ));
    lines.push("Available reactions:".to_owned());
    lines.extend(
        app.spellbook_entries()
            .into_iter()
            .map(|spell| format!("  {}", spell.title)),
    );
    lines.extend([
        String::new(),
        "[p] Choose a reaction spell  [Esc] Take the hit".to_owned(),
    ]);
    lines.join("\n")
}
