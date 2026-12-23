//! Format character values and resolve content titles for display.

use super::super::{
    CharacterAggregate, DerivedCharacter, GameState, ProficiencyDomain, equipment_slot_title,
};

pub(in crate::ui) fn inventory_lines(
    items: &[storyforge_core::ContentId],
    catalog: &storyforge_core::RulesetCatalog,
) -> Vec<String> {
    if items.is_empty() {
        return vec!["  None recorded.".to_owned()];
    }

    let mut grouped = Vec::<(storyforge_core::ContentId, usize)>::new();
    for item in items {
        if let Some(index) = grouped.iter().position(|(candidate, _)| candidate == item) {
            grouped[index].1 += 1;
        } else {
            grouped.push((item.clone(), 1));
        }
    }

    grouped
        .into_iter()
        .map(|(item, quantity)| {
            let title = content_title(&item, catalog);
            if quantity == 1 {
                format!("  - {title}")
            } else {
                format!("  - {quantity} × {title}")
            }
        })
        .collect()
}

pub(in crate::ui) fn character_inventory_lines(
    character: &CharacterAggregate,
    state: &GameState,
    catalog: &storyforge_core::RulesetCatalog,
) -> Vec<String> {
    let mut lines = if character.inventory.is_empty() {
        Vec::new()
    } else {
        inventory_lines(&character.inventory, catalog)
    };
    for (item, quantity) in state.inventory.stacks() {
        let title = content_title(item, catalog);
        lines.push(if *quantity == 1 {
            format!("  - {title}")
        } else {
            format!("  - {quantity} × {title}")
        });
    }
    for instance in state.inventory.unique_items().values() {
        let title = instance
            .custom_name
            .clone()
            .unwrap_or_else(|| content_title(&instance.definition_id, catalog));
        let equipped_slot = if state
            .equipment
            .equipped_in(storyforge_core::EquipmentSlot::OffhandWeapon)
            == Some(instance.instance_id)
        {
            Some(storyforge_core::EquipmentSlot::OffhandWeapon)
        } else {
            catalog
                .items
                .iter()
                .find(|item| item.id == instance.definition_id)
                .and_then(|item| item.inventory.as_ref())
                .and_then(|profile| profile.equipment_slot)
                .filter(|slot| state.equipment.equipped_in(*slot) == Some(instance.instance_id))
        };
        let mut details = Vec::new();
        if let Some(slot) = equipped_slot {
            details.push(format!("equipped: {}", equipment_slot_title(slot)));
        }
        if state
            .equipment
            .attuned_items()
            .contains(&instance.instance_id)
        {
            details.push("attuned".to_owned());
        }
        lines.push(if details.is_empty() {
            format!("  - {title}")
        } else {
            format!("  - {title} ({})", details.join(", "))
        });
    }
    if lines.is_empty() {
        lines.push("  None recorded.".to_owned());
    }
    lines
}

pub(in crate::ui) fn appearance_display(
    character: &CharacterAggregate,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> String {
    let mut appearance = character
        .transformed_appearance
        .clone()
        .unwrap_or_else(|| "Original".to_owned());
    for (condition, description) in state.appearance_conditions(catalog) {
        let title = catalog
            .conditions
            .iter()
            .find(|entry| entry.id == condition)
            .map_or(condition.as_str(), |entry| entry.title.as_str());
        appearance.push_str(" · ");
        appearance.push_str(description.as_deref().unwrap_or(title));
    }
    appearance
}

pub(in crate::ui) fn resolve_source(
    source: &str,
    character: &CharacterAggregate,
    derived: &DerivedCharacter,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> String {
    if source == "identity.name" {
        return character.identity.name.clone();
    }
    if source == "identity.pronouns" {
        return character.identity.pronouns.clone();
    }
    if source == "identity.age" {
        return character
            .age
            .current_years(catalog.aging_year_days)
            .map_or_else(
                || {
                    if character.age.temporary_years() == 0 {
                        "Unknown".into()
                    } else {
                        format!(
                            "Unknown + {} magical years",
                            character.age.temporary_years()
                        )
                    }
                },
                |years| years.to_string(),
            );
    }
    if source == "identity.appearance" {
        return appearance_display(character, catalog, state);
    }
    if source == "identity.size" {
        return format!("{:?}", derived.size);
    }
    if source == "capacity.carry" || source == "capacity.push_drag_lift" {
        return derived.carrying.map_or_else(
            || "Not configured".to_owned(),
            |limits| {
                let half_pounds = if source == "capacity.carry" {
                    limits.carry_half_pounds
                } else {
                    limits.push_drag_lift_half_pounds
                };
                if half_pounds % 2 == 0 {
                    format!("{} lb", half_pounds / 2)
                } else {
                    format!("{}.5 lb", half_pounds / 2)
                }
            },
        );
    }
    if source == "knowledge.north_and_daylight" {
        return direction_knowledge_display(derived.direction_knowledge);
    }
    if source == "movement.swimming_speed" {
        return derived
            .swimming_speed
            .map_or_else(|| "None".to_owned(), |speed| format!("{speed} ft"));
    }
    if source == "progression.experience" {
        let next_threshold = character
            .total_level()
            .checked_add(1)
            .and_then(|level| catalog.experience.threshold_for_level(level));
        return next_threshold.map_or_else(
            || format!("{} XP", character.experience),
            |threshold| format!("{} / {threshold} XP", character.experience),
        );
    }
    if let Some(category) = source.strip_prefix("choices.") {
        let Ok(category) = storyforge_core::ContentId::new(category) else {
            return "-".to_owned();
        };
        return character
            .selections
            .get(&category)
            .map(|values| {
                values
                    .iter()
                    .map(|value| content_title(value, catalog))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "-".to_owned());
    }
    if let Some(key) = source.strip_prefix("extensions.") {
        return character
            .extensions
            .get(key)
            .map_or_else(|| "-".to_owned(), format_rule_value);
    }
    if let Some(key) = source.strip_prefix("derived.")
        && let Ok(id) = storyforge_core::ContentId::new(key)
    {
        return derived
            .values
            .get(&id)
            .map_or_else(|| "-".to_owned(), ToString::to_string);
    }
    "-".to_owned()
}

pub(in crate::ui) fn direction_knowledge_display(
    knowledge: Option<storyforge_core::DirectionKnowledge>,
) -> String {
    knowledge.map_or_else(
        || "-".to_owned(),
        |knowledge| {
            let timing = knowledge.next_solar_event.map_or_else(
                || "solar times not configured".to_owned(),
                |timing| {
                    let event = match timing.event {
                        storyforge_core::SolarEvent::Sunrise => "sunrise",
                        storyforge_core::SolarEvent::Sunset => "sunset",
                    };
                    format!(
                        "{}h {:02}m until {event}",
                        timing.minutes_until / 60,
                        timing.minutes_until % 60
                    )
                },
            );
            format!("North known, {timing}")
        },
    )
}

pub(in crate::ui) fn id(value: &str) -> storyforge_core::ContentId {
    storyforge_core::ContentId::new(value).expect("built-in derived ID should be valid")
}

pub(in crate::ui) fn derived_value(derived: &DerivedCharacter, value: &str) -> i32 {
    derived.values.get(&id(value)).copied().unwrap_or(0)
}

pub(in crate::ui) fn content_title(
    id: &storyforge_core::ContentId,
    catalog: &storyforge_core::RulesetCatalog,
) -> String {
    catalog
        .items
        .iter()
        .find(|item| &item.id == id)
        .map(|item| item.title.clone())
        .or_else(|| {
            catalog
                .options
                .iter()
                .find(|option| &option.id == id)
                .map(|option| option.title.clone())
        })
        .or_else(|| {
            catalog
                .features
                .iter()
                .find(|feature| &feature.id == id)
                .map(|feature| feature.title.clone())
        })
        .or_else(|| {
            catalog
                .classes
                .iter()
                .find(|class| &class.id == id)
                .map(|class| class.title.clone())
        })
        .unwrap_or_else(|| id.to_string())
}

pub(in crate::ui) fn proficiency_title(
    domain: ProficiencyDomain,
    id: &storyforge_core::ContentId,
    catalog: &storyforge_core::RulesetCatalog,
) -> String {
    if domain == ProficiencyDomain::Language {
        let language = id.as_str().rsplit('.').next().unwrap_or(id.as_str());
        return language
            .split('-')
            .map(|word| {
                let mut characters = word.chars();
                characters.next().map_or_else(String::new, |first| {
                    format!(
                        "{}{}",
                        first.to_uppercase().collect::<String>(),
                        characters.as_str()
                    )
                })
            })
            .collect::<Vec<_>>()
            .join(" ");
    }
    if domain == ProficiencyDomain::Tool {
        return catalog
            .items
            .iter()
            .find(|item| &item.id == id)
            .map_or_else(|| id.to_string(), |item| item.title.clone());
    }
    let grants_proficiency = |effects: &[storyforge_core::AtomicEffect]| {
        effects.iter().any(|effect| {
            matches!(effect, storyforge_core::AtomicEffect::GrantProficiency { domain: effect_domain, id: effect_id } if *effect_domain == domain && effect_id == id)
        })
    };
    catalog
        .features
        .iter()
        .find(|feature| grants_proficiency(&feature.effects))
        .map(|feature| feature.title.clone())
        .or_else(|| {
            catalog
                .options
                .iter()
                .find(|option| grants_proficiency(&option.effects))
                .map(|option| option.title.clone())
        })
        .unwrap_or_else(|| id.to_string())
}

pub(in crate::ui) fn format_rule_value(value: &storyforge_core::RuleValue) -> String {
    match value {
        storyforge_core::RuleValue::Text(value) => value.clone(),
        storyforge_core::RuleValue::Integer(value) => value.to_string(),
        storyforge_core::RuleValue::Boolean(value) => value.to_string(),
        storyforge_core::RuleValue::Id(value) => value.to_string(),
        storyforge_core::RuleValue::List(values) => values
            .iter()
            .map(format_rule_value)
            .collect::<Vec<_>>()
            .join(", "),
    }
}
