use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    BattlefieldActor, CombatCondition, CombatObjectiveDefinition, CombatState, CombatTarget,
    ContentId, Cover, GameEvent,
};

/// Opponent actions that an authored boss phase can allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BossAction {
    /// Advance the encounter's timed objective.
    AdvanceObjective,
    /// Make a basic attack.
    BasicAttack,
    /// Cast the opponent's authored spell.
    CastSpell,
    /// Move toward an authored tactical zone.
    MoveToZone,
    /// Escape from an authored exit zone.
    Escape,
    /// Demand the player's surrender.
    DemandSurrender,
    /// Disable a protected interaction.
    DisableTarget,
}

impl BossAction {
    const ALL: [Self; 7] = [
        Self::AdvanceObjective,
        Self::BasicAttack,
        Self::CastSpell,
        Self::MoveToZone,
        Self::Escape,
        Self::DemandSurrender,
        Self::DisableTarget,
    ];
}

/// Changes to the opponent's available actions on entering a boss phase.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossActionChanges {
    /// Actions made available after entering the phase.
    #[serde(default)]
    pub add: Vec<BossAction>,
    /// Actions removed after entering the phase.
    #[serde(default)]
    pub remove: Vec<BossAction>,
}

impl BossActionChanges {
    fn is_valid(&self) -> bool {
        let add: BTreeSet<_> = self.add.iter().collect();
        let remove: BTreeSet<_> = self.remove.iter().collect();
        (!add.is_empty() || !remove.is_empty())
            && add.len() == self.add.len()
            && remove.len() == self.remove.len()
            && add.is_disjoint(&remove)
    }
}

/// An explicit effect applied once when a boss enters a phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossEntryEffect {
    /// Restore this many hit points, up to the encounter's starting maximum.
    RestoreHitPoints(u16),
    /// Remove all instances of this condition from the opponent on entry.
    ClearCondition(ContentId),
    /// Apply a ruleset condition to the opponent for the specified rounds.
    ApplyCondition {
        /// Ruleset condition identifier.
        condition: ContentId,
        /// Duration in combat rounds.
        rounds: u16,
    },
    /// Apply up to eight typed effects in order when the phase begins.
    Sequence(Vec<BossEntryEffect>),
}

impl BossEntryEffect {
    pub(crate) fn effects(&self) -> &[Self] {
        match self {
            Self::Sequence(effects) => effects,
            effect => std::slice::from_ref(effect),
        }
    }

    fn is_valid(&self) -> bool {
        match self {
            Self::RestoreHitPoints(amount) => (1..=1000).contains(amount),
            Self::ClearCondition(_) => true,
            Self::ApplyCondition { rounds, .. } => (1..=1000).contains(rounds),
            Self::Sequence(effects) => {
                (1..=8).contains(&effects.len())
                    && effects
                        .iter()
                        .all(|effect| !matches!(effect, Self::Sequence(_)) && effect.is_valid())
            }
        }
    }
}

/// A condition that starts a boss phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossPhaseTrigger {
    /// Enter when the opponent's hit points reach this percentage or lower.
    HitPointsAtMostPercent(u8),
    /// Enter when the named encounter objective is complete.
    ObjectiveCompleted(ContentId),
}

/// One boss phase. Its effects last until the next phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossPhaseDefinition {
    /// Stable encounter-local identifier.
    pub id: ContentId,
    /// Name displayed in the combat panel.
    pub title: String,
    /// Lower values enter first when multiple prioritized phases are ready.
    /// Omit this on every phase to retain authored list order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i16>,
    /// Condition for entering this phase.
    pub when: BossPhaseTrigger,
    /// Optional replacement for the opponent's basic attack bonus.
    pub attack_bonus: Option<i8>,
    /// Optional cover protecting the opponent during this phase.
    pub cover: Option<Cover>,
    /// Optional actions available to the opponent's AI during this phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<Vec<BossAction>>,
    /// Changes to the previous action set, applied after any replacement in `actions`.
    /// A boss using changes retains its action set across phases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_changes: Option<BossActionChanges>,
    /// Optional effect applied once on entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_effect: Option<BossEntryEffect>,
    /// Optional public description of the opponent's current intent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
    /// Optional ASCII art rows replacing the default opponent art.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub art: Vec<String>,
}

/// One-time phases for a duel opponent, ordered by list or explicit priority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossDefinition {
    /// Phases entered in order after the initial encounter state.
    pub phases: Vec<BossPhaseDefinition>,
}

impl BossDefinition {
    pub(crate) fn is_valid(&self, objectives: &[CombatObjectiveDefinition]) -> bool {
        let mut ids = BTreeSet::new();
        !self.phases.is_empty()
            && (self.phases.iter().all(|phase| phase.priority.is_some())
                || self.phases.iter().all(|phase| phase.priority.is_none()))
            && self.phases.iter().all(|phase| {
                ids.insert(&phase.id)
                    && !phase.title.trim().is_empty()
                    && phase.actions.as_ref().is_none_or(|actions| {
                        !actions.is_empty()
                            && actions.iter().collect::<BTreeSet<_>>().len() == actions.len()
                    })
                    && phase
                        .action_changes
                        .as_ref()
                        .is_none_or(BossActionChanges::is_valid)
                    && phase
                        .entry_effect
                        .as_ref()
                        .is_none_or(BossEntryEffect::is_valid)
                    && phase
                        .intent
                        .as_ref()
                        .is_none_or(|intent| !intent.trim().is_empty())
                    && phase.art.len() <= 8
                    && phase.art.iter().all(|line| {
                        line.len() <= 24
                            && line
                                .bytes()
                                .all(|byte| byte.is_ascii_graphic() || byte == b' ')
                    })
                    && match &phase.when {
                        BossPhaseTrigger::HitPointsAtMostPercent(percent) => {
                            (1..100).contains(percent)
                        }
                        BossPhaseTrigger::ObjectiveCompleted(id) => {
                            objectives.iter().any(|objective| objective.id == *id)
                        }
                    }
            })
    }
}

impl CombatState {
    /// Returns effective cover, including a boss phase's protection.
    #[must_use]
    pub fn cover_against(&self, target: CombatTarget) -> Cover {
        let (from, to) = match target {
            CombatTarget::Player => (BattlefieldActor::Opponent, BattlefieldActor::Player),
            CombatTarget::Enemy => (BattlefieldActor::Player, BattlefieldActor::Opponent),
            CombatTarget::AdditionalOpponent(id) => (
                BattlefieldActor::Player,
                BattlefieldActor::AdditionalOpponent(id),
            ),
            CombatTarget::Ally(id) => (BattlefieldActor::Opponent, BattlefieldActor::Ally(id)),
        };
        self.cover_between_actors(&from, &to)
    }

    /// Returns cover from one battlefield actor to another, including boss phases.
    #[must_use]
    pub fn cover_between_actors(&self, from: &BattlefieldActor, to: &BattlefieldActor) -> Cover {
        let zone_cover = self
            .zone_visibility(from, to)
            .map_or(
                Cover::None,
                |(visible, cover)| {
                    if visible { cover } else { Cover::Full }
                },
            );
        if *to == BattlefieldActor::Opponent
            && let Some(cover) = self.active_boss_phase().and_then(|phase| phase.cover)
        {
            return cover.max(zone_cover);
        }
        self.battlefield
            .as_ref()
            .map_or(Cover::None, |field| field.cover_between(from, to))
            .max(zone_cover)
    }

    fn boss_definition(&self) -> Option<&BossDefinition> {
        self.setup
            .battlefield
            .as_ref()?
            .tactics
            .as_ref()?
            .boss
            .as_ref()
    }

    /// Returns the active phase, if the encounter has entered one.
    #[must_use]
    pub fn active_boss_phase(&self) -> Option<&BossPhaseDefinition> {
        let id = self.battlefield.as_ref()?.boss_phase.as_ref()?;
        self.boss_definition()?
            .phases
            .iter()
            .find(|phase| phase.id == *id)
    }

    pub(crate) fn boss_allows(&self, action: BossAction) -> bool {
        if let Some(actions) = self
            .battlefield
            .as_ref()
            .and_then(|field| field.boss_actions.as_ref())
        {
            return actions.contains(&action);
        }
        self.active_boss_phase()
            .and_then(|phase| phase.actions.as_ref())
            .is_none_or(|actions| actions.contains(&action))
    }

    pub(crate) fn apply_boss_condition(&mut self, condition: &CombatCondition) {
        self.conditions.retain(|active| {
            active.target != CombatTarget::Enemy || active.condition != condition.condition
        });
        self.conditions.push(condition.clone());
    }

    pub(crate) fn next_boss_phase(&self, hp: i32) -> Option<&BossPhaseDefinition> {
        let field = self.battlefield.as_ref()?;
        let phases = &self.boss_definition()?.phases;
        let ready = |phase: &BossPhaseDefinition| {
            hp > 0
                && match &phase.when {
                    BossPhaseTrigger::HitPointsAtMostPercent(percent) => {
                        i64::from(hp) * 100 <= i64::from(self.setup.enemy_hp) * i64::from(*percent)
                    }
                    BossPhaseTrigger::ObjectiveCompleted(id) => {
                        field.completed_objectives.contains(id)
                    }
                }
        };
        if phases.first()?.priority.is_some() {
            return phases
                .iter()
                .filter(|phase| {
                    field.boss_phase.as_ref() != Some(&phase.id)
                        && !field.entered_boss_phases.contains(&phase.id)
                        && ready(phase)
                })
                .min_by_key(|phase| (phase.priority, &phase.id));
        }
        let index = match &field.boss_phase {
            Some(id) => phases
                .iter()
                .position(|phase| phase.id == *id)?
                .checked_add(1)?,
            None => 0,
        };
        let phase = phases.get(index)?;
        ready(phase).then_some(phase)
    }

    pub(crate) fn record_boss_phase(&mut self, phase: ContentId) {
        let actions = self.boss_definition().and_then(|boss| {
            if !boss
                .phases
                .iter()
                .any(|entry| entry.action_changes.is_some())
            {
                return None;
            }
            let entry = boss.phases.iter().find(|entry| entry.id == phase)?;
            let mut actions: BTreeSet<_> = self
                .battlefield
                .as_ref()
                .and_then(|field| field.boss_actions.clone())
                .unwrap_or_else(|| {
                    self.active_boss_phase()
                        .and_then(|active| active.actions.as_ref())
                        .map_or_else(
                            || BossAction::ALL.into_iter().collect(),
                            |active| active.iter().copied().collect(),
                        )
                });
            if let Some(replacement) = &entry.actions {
                actions = replacement.iter().copied().collect();
            }
            if let Some(changes) = &entry.action_changes {
                for action in &changes.remove {
                    actions.remove(action);
                }
                actions.extend(changes.add.iter().copied());
            }
            Some(actions)
        });
        let prioritized = self.boss_definition().is_some_and(|boss| {
            boss.phases
                .iter()
                .any(|entry| entry.id == phase && entry.priority.is_some())
        });
        if let Some(field) = self.battlefield.as_mut() {
            field.boss_actions = actions;
            if prioritized {
                field.entered_boss_phases.insert(phase.clone());
            }
            field.boss_phase = Some(phase);
        }
    }
}

/// Enters at most one phase per event batch.
pub(crate) fn advance_boss(events: &mut Vec<GameEvent>, combat: &mut CombatState) {
    if events
        .iter()
        .any(|event| matches!(event, GameEvent::CombatBossPhaseChanged { .. }))
    {
        return;
    }
    let hp = events
        .iter()
        .rev()
        .find_map(|event| match event {
            GameEvent::CombatDamageApplied {
                target: CombatTarget::Enemy,
                remaining_hp,
                ..
            } => Some(*remaining_hp),
            _ => None,
        })
        .unwrap_or(combat.enemy_hp)
        .min(combat.enemy_hp);
    let Some(next) = combat.next_boss_phase(hp).map(|phase| phase.id.clone()) else {
        return;
    };
    if let Some(field) = combat.battlefield.as_ref() {
        events.push(GameEvent::CombatBossPhaseChanged {
            previous: field.boss_phase.clone(),
            current: next.clone(),
        });
    }
    combat.record_boss_phase(next);
    append_boss_entry_effects(events, combat, hp);
}

/// Applies the active phase's entry effects in authored order.
pub(crate) fn append_boss_entry_effects(
    events: &mut Vec<GameEvent>,
    combat: &mut CombatState,
    mut hp: i32,
) {
    let Some(phase) = combat.active_boss_phase() else {
        return;
    };
    let id = phase.id.clone();
    let effects = phase
        .entry_effect
        .as_ref()
        .map_or_else(Vec::new, |effect| effect.effects().to_vec());
    for effect in effects {
        match effect {
            BossEntryEffect::RestoreHitPoints(amount) => {
                let current_hp = hp
                    .saturating_add(i32::from(amount))
                    .min(combat.setup.enemy_hp);
                if current_hp > hp {
                    events.push(GameEvent::CombatBossHealed {
                        phase: id.clone(),
                        previous_hp: hp,
                        current_hp,
                    });
                    hp = current_hp;
                    combat.enemy_hp = current_hp;
                }
            }
            BossEntryEffect::ClearCondition(condition) => {
                combat.conditions.retain(|active| {
                    active.target != CombatTarget::Enemy || active.condition != condition
                });
                events.push(GameEvent::CombatBossConditionCleared {
                    phase: id.clone(),
                    condition,
                });
            }
            BossEntryEffect::ApplyCondition { condition, rounds } => {
                let condition = CombatCondition {
                    appearance_description: None,
                    target: CombatTarget::Enemy,
                    condition,
                    source_spell: None,
                    source_spell_level: None,
                    concentration_slot_level: None,
                    rounds_remaining: rounds,
                    ends_on_save: None,
                    save_timing: crate::ConditionSaveTiming::default(),
                    save_dc: None,
                    pending_damage: None,
                    sustained_cast: None,
                };
                combat.apply_boss_condition(&condition);
                events.push(GameEvent::CombatBossConditionApplied {
                    phase: id.clone(),
                    condition,
                });
            }
            BossEntryEffect::Sequence(_) => {}
        }
    }
}
