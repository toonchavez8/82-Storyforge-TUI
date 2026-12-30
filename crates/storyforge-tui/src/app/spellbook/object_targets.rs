//! Object choices and object-centered spellbook previews.

use super::super::{
    App, ContentId, SpellCastResolution, SpellEffect,
    spell_effect_allows_optional_held_object_target, spell_effect_contains_held_object_drop,
    spell_effect_requires_held_object_target,
};

impl App {
    pub(in crate::app) fn spellbook_has_held_object_target(&self) -> bool {
        self.spellbook_cast_pending
            && self.spellbook_cast_preview().is_ok_and(|resolution| {
                resolution.effects.iter().any(|effect| {
                    spell_effect_requires_held_object_target(effect)
                        || spell_effect_allows_optional_held_object_target(effect)
                })
            })
    }

    pub(in crate::app) fn cycle_spellbook_drop_object(&mut self, direction: isize) {
        let Ok(resolution) = self.spellbook_cast_preview() else {
            return;
        };
        let is_unattended_object_target = resolution.effects.iter().any(|effect| {
            matches!(
                effect,
                SpellEffect::CreateCombatArea {
                    allow_unattended_object_target: true,
                    ..
                }
            )
        });
        let optional_object = resolution
            .effects
            .iter()
            .any(spell_effect_allows_optional_held_object_target);
        let choices = if is_unattended_object_target {
            self.spellbook_unattended_object_choices()
        } else {
            self.engine
                .state()
                .combat
                .as_ref()
                .map_or_else(Vec::new, |combat| {
                    combat
                        .enemy_held_objects
                        .iter()
                        .map(|object| (object.id.clone(), object.title.clone(), None))
                        .collect()
                })
        };
        if choices.is_empty() && !optional_object {
            self.creation_message = Some(if is_unattended_object_target {
                "No uncovered unattended object has a modeled position in range.".to_owned()
            } else {
                "The opponent is not holding an object to target.".to_owned()
            });
            return;
        }

        let mut ids = Vec::with_capacity(choices.len() + 1);
        ids.push(None);
        ids.extend(choices.iter().map(|(id, _, _)| Some(id.clone())));
        let current = self
            .spellbook_cast_held_object
            .as_ref()
            .and_then(|selected| ids.iter().position(|id| id.as_ref() == Some(selected)))
            .unwrap_or_default();
        let next = if direction < 0 {
            current.checked_sub(1).unwrap_or(ids.len() - 1)
        } else {
            (current + 1) % ids.len()
        };
        self.spellbook_cast_held_object.clone_from(&ids[next]);

        if is_unattended_object_target {
            self.spellbook_cast_area_center_feet_from_player = self
                .spellbook_cast_held_object
                .as_ref()
                .and_then(|selected| {
                    choices
                        .iter()
                        .find(|(id, _, _)| id == selected)
                        .and_then(|(_, _, center)| *center)
                })
                .or_else(|| self.default_spellbook_area_center());
        }
        self.creation_message = None;
    }

    pub(in crate::app) fn spellbook_held_object_target_summary(
        &self,
        resolution: &SpellCastResolution,
    ) -> String {
        let is_unattended_object_target = resolution.effects.iter().any(|effect| {
            matches!(
                effect,
                SpellEffect::CreateCombatArea {
                    allow_unattended_object_target: true,
                    ..
                }
            )
        });
        if is_unattended_object_target {
            let selected = self.spellbook_cast_held_object.as_ref().and_then(|id| {
                self.spellbook_unattended_object_choices()
                    .into_iter()
                    .find(|(object_id, _, _)| object_id == id)
            });
            return selected.map_or_else(
                || {
                    if self.spellbook_unattended_object_choices().is_empty() {
                        "Darkness center: point; no uncovered unattended object is available."
                            .to_owned()
                    } else {
                        "Darkness center: point. Use [ / ] to choose an uncovered unattended object."
                            .to_owned()
                    }
                },
                |(_, title, center)| {
                    format!(
                        "Darkness center: {title} at {} feet. Opaque coverings block object-centered Darkness; use [ / ] to choose a point or object.",
                        center.unwrap_or_default()
                    )
                },
            );
        }

        let objects = self
            .engine
            .state()
            .combat
            .as_ref()
            .map_or(&[][..], |combat| combat.enemy_held_objects.as_slice());
        let is_drop = resolution
            .effects
            .iter()
            .any(spell_effect_contains_held_object_drop);
        let is_optional_knockback = resolution
            .effects
            .iter()
            .any(spell_effect_allows_optional_held_object_target);
        if objects.is_empty() {
            return if is_drop {
                "The opponent is not holding an object to drop.".to_owned()
            } else if is_optional_knockback {
                "Depulso target: creature (no held object is available).".to_owned()
            } else {
                "The opponent is not holding an object to protect.".to_owned()
            };
        }
        let selected = self
            .spellbook_cast_held_object
            .as_ref()
            .and_then(|id| objects.iter().find(|object| object.id == *id));
        let object_text = selected.map_or_else(
            || {
                if is_optional_knockback {
                    "creature (default); use [ / ] to choose an object".to_owned()
                } else if objects.len() == 1 {
                    objects[0].title.clone()
                } else {
                    "Choose a held object with [ or ]".to_owned()
                }
            },
            |object| object.title.clone(),
        );
        if !is_drop {
            if is_optional_knockback {
                return if selected.is_some() {
                    format!(
                        "Depulso target: {object_text}; Strength +8 vs. holder Strength (Athletics), with Advantage if Medium or smaller. Use [ / ] to choose creature or held object."
                    )
                } else {
                    format!("Depulso target: {object_text}.")
                };
            }
            return format!(
                "Protect: {object_text}; Advantage against nonmagical Disarm for 100 duel rounds. Use [ / ] to choose the object."
            );
        }
        let direction_text = self.spellbook_cast_drop_direction.map_or_else(
            || "random direction (d8)".to_owned(),
            |direction| format!("{direction:?}"),
        );
        if self.spellbook_cast_slot.is_some_and(|level| level >= 3) {
            format!(
                "Drop: {object_text}; {direction_text}. Use [ / ] to choose the object and Tab to change direction."
            )
        } else {
            format!("Drop: {object_text}; {direction_text}.")
        }
    }

    fn spellbook_unattended_object_choices(&self) -> Vec<(ContentId, String, Option<u16>)> {
        let Some(combat) = self.engine.state().combat.as_ref() else {
            return Vec::new();
        };
        let Some(range) = self.spellbook_point_range() else {
            return Vec::new();
        };
        combat
            .dropped_objects
            .iter()
            .filter(|object| !object.blocked_by_opaque_covering)
            .filter_map(|object| {
                let center = combat.unattended_object_position_feet(&object.object.id)?;
                let center = u16::try_from(center).ok()?;
                (center <= range).then(|| {
                    (
                        object.object.id.clone(),
                        object.object.title.clone(),
                        Some(center),
                    )
                })
            })
            .collect()
    }

    fn default_spellbook_area_center(&self) -> Option<u16> {
        let range = self.spellbook_point_range()?;
        Some(
            self.engine
                .state()
                .combat
                .as_ref()
                .and_then(|combat| combat.setup.opponent)
                .map_or(0, |opponent| opponent.distance_feet.min(range) / 5 * 5),
        )
    }
}
