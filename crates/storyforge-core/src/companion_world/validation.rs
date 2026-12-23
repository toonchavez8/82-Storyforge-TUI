//! Catalog validation and world configuration.

use super::{
    BTreeSet, CompanionWorldCatalog, CompanionWorldEffect, CompanionWorldRules, DowntimeKind,
    LivingWorldDefinition,
};

impl CompanionWorldRules {
    /// Returns the authored catalog.
    #[must_use]
    pub const fn catalog(&self) -> &CompanionWorldCatalog {
        &self.catalog
    }

    /// Validates goals, activities, travel links, and arc rules.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid definitions or unknown companions.
    pub fn new(
        catalog: CompanionWorldCatalog,
        companions: &crate::CompanionRules,
    ) -> Result<Self, String> {
        let valid_effects = |effects: &[CompanionWorldEffect]| {
            effects.iter().all(|effect| match effect {
                CompanionWorldEffect::Flag { key, .. } => !key.trim().is_empty(),
                CompanionWorldEffect::Stress(amount) => {
                    *amount != 0 && (-100..=100).contains(amount)
                }
                CompanionWorldEffect::Loyalty(amount) => {
                    *amount != 0 && (-10..=10).contains(amount)
                }
                CompanionWorldEffect::Money(amount) => (1..=10_000).contains(amount),
                CompanionWorldEffect::Rumor { .. } => true,
            })
        };
        let mut goals = BTreeSet::new();
        let mut stages = BTreeSet::new();
        let mut choices = BTreeSet::new();
        for goal in &catalog.goals {
            if !goals.insert(goal.id.clone())
                || companions.definition(&goal.actor).is_none()
                || goal.title.trim().is_empty()
                || goal.stages.is_empty()
                || !valid_effects(&goal.completion)
                || !valid_effects(&goal.failure)
            {
                return Err(format!("invalid companion goal `{}`", goal.id));
            }
            for stage in &goal.stages {
                if !stages.insert(stage.id.clone())
                    || stage.text.trim().is_empty()
                    || stage.required == 0
                    || stage.tags.is_empty()
                    || stage.help_scene.is_some() == stage.choices.is_empty()
                    || stage.choices.iter().any(|choice| {
                        choice.label.trim().is_empty() || !choices.insert(choice.id.clone())
                    })
                    || !valid_effects(&stage.success)
                    || !valid_effects(&stage.failure)
                {
                    return Err(format!("invalid companion goal stage `{}`", stage.id));
                }
            }
        }
        let mut activities = BTreeSet::new();
        for activity in &catalog.activities {
            if !activities.insert(activity.id.clone())
                || activity.title.trim().is_empty()
                || !(1..=10_080).contains(&activity.minutes)
                || !(1..=52).contains(&activity.weekly_limit)
                || activity
                    .actors
                    .iter()
                    .any(|actor| companions.definition(actor).is_none())
                || activity.check.is_some_and(|check| {
                    !(1..=30).contains(&check.difficulty) || !(-100..=100).contains(&check.modifier)
                })
                || !(-100..=100).contains(&activity.interruption_stress)
                || (activity.risky && activity.conditions.is_empty())
                || (activity.kind == DowntimeKind::PursueGoal && activity.tags.is_empty())
                || !valid_effects(&activity.success)
                || !valid_effects(&activity.failure)
            {
                return Err(format!("invalid downtime activity `{}`", activity.id));
            }
        }
        let mut links = BTreeSet::new();
        for link in &catalog.travel {
            let endpoints = if link.from < link.to {
                (&link.from, &link.to)
            } else {
                (&link.to, &link.from)
            };
            if link.from == link.to || link.minutes == 0 || !links.insert(endpoints) {
                return Err("invalid companion travel link".into());
            }
        }
        let mut arcs = BTreeSet::new();
        for rule in &catalog.arc_rules {
            if !goals.contains(&rule.goal)
                || rule.from == rule.to
                || !valid_effects(&rule.effects)
                || !arcs.insert((&rule.goal, &rule.from, &rule.to))
            {
                return Err(format!("invalid arc rule for goal `{}`", rule.goal));
            }
        }
        Ok(Self {
            catalog,
            world: LivingWorldDefinition::default(),
        })
    }

    pub(crate) fn set_world(&mut self, world: &LivingWorldDefinition) {
        self.world.clone_from(world);
    }
}
