//! Regional control, faction reactions, and game-day income.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{ContentId, FactionEvent, FactionRules, GameState, Money};

/// Rules for deciding who controls a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlPolicy {
    /// Minimum influence needed to control the region.
    pub minimum_control: i16,
    /// Minimum lead over the next faction.
    pub required_lead: u16,
    /// Lowest allowed influence.
    pub minimum_influence: i16,
    /// Highest allowed influence.
    pub maximum_influence: i16,
}

/// Derived control of a region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionControl {
    /// No faction meets the minimum.
    Uncontrolled,
    /// Leading factions are too close to establish control.
    Contested,
    /// One faction meets the policy.
    Controlled(ContentId),
}

/// Conditions under which a regional benefit or penalty applies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlRequirement {
    /// Applies regardless of control.
    Any,
    /// Applies only while no faction controls the region.
    Uncontrolled,
    /// Applies only during contested control.
    Contested,
    /// Applies only while this faction controls the region.
    Controlled(ContentId),
}

/// Optional player standing required for a regional benefit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingRequirement {
    /// Faction whose reputation is checked.
    pub faction: ContentId,
    /// Inclusive minimum reputation.
    pub minimum: i16,
    /// Inclusive maximum reputation.
    pub maximum: i16,
}

/// Control and standing required to use a benefit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionAccess {
    /// Required control.
    pub control: ControlRequirement,
    /// Optional player standing.
    #[serde(default)]
    pub standing: Option<StandingRequirement>,
}

/// A typed, visible regional effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionEffectKind {
    /// Apply a skill modifier in this region.
    Skill {
        /// Named skill.
        skill: ContentId,
        /// Signed modifier.
        amount: i8,
    },
    /// Adjust a shop's faction price multiplier.
    ShopPrice {
        /// Affected shop.
        shop: ContentId,
        /// Signed change in basis points.
        basis_points: i16,
    },
    /// Adjust travel time for routes with this tag.
    TravelTime {
        /// Route tag.
        tag: ContentId,
        /// Signed percentage change.
        percent: i16,
    },
    /// Adjust danger for routes with this tag.
    Danger {
        /// Route tag.
        tag: ContentId,
        /// Signed danger change.
        amount: i8,
    },
    /// Grant a route permission.
    Permission {
        /// Permission identifier.
        permission: ContentId,
    },
    /// Block routes with this tag.
    BlockRoute {
        /// Route tag.
        tag: ContentId,
    },
    /// Unlock a quest while the effect is active.
    Mission {
        /// Authored quest.
        quest: ContentId,
    },
}

/// One authored regional effect and its player-facing explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionEffect {
    /// Stable effect identifier.
    pub id: ContentId,
    /// Conditions for the effect.
    pub access: RegionAccess,
    /// Applied behavior.
    pub kind: RegionEffectKind,
    /// Explanation shown in the regional panel.
    pub description: String,
}

/// Authored control policy and benefits for one region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionDefinition {
    /// Stable region identifier.
    pub id: ContentId,
    /// Display name.
    pub name: String,
    /// Locations belonging to this region.
    pub locations: BTreeSet<ContentId>,
    /// Control thresholds and influence bounds.
    pub policy: ControlPolicy,
    /// Starting influence for each faction.
    pub initial_influence: BTreeMap<ContentId, i16>,
    /// Effects evaluated in stable ID order.
    pub effects: Vec<RegionEffect>,
}

/// An authored influence change within an action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfluenceDelta {
    /// Region affected.
    pub region: ContentId,
    /// Faction gaining or losing influence.
    pub faction: ContentId,
    /// Requested signed change.
    pub amount: i16,
}

/// A once-only world action with an explicit event tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionalAction {
    /// Stable action identifier.
    pub id: ContentId,
    /// Scene where the action is available.
    pub scene: ContentId,
    /// Player-facing action label.
    pub label: String,
    /// Tag matched by faction reactions.
    pub source_tag: ContentId,
    /// Direct influence changes.
    #[serde(default)]
    pub influence: Vec<InfluenceDelta>,
}

/// An independent faction response to a tagged action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionReaction {
    /// Stable reason recorded in the faction ledger.
    pub id: ContentId,
    /// Event tag this faction responds to.
    pub source_tag: ContentId,
    /// Faction whose player reputation changes.
    pub faction: ContentId,
    /// Requested reputation change.
    pub amount: i16,
}

/// Game-day income while a region meets its access conditions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionIncome {
    /// Stable income source.
    pub id: ContentId,
    /// Region supplying the income.
    pub region: ContentId,
    /// Conditions for earning income.
    pub access: RegionAccess,
    /// Currency per period.
    pub amount: i64,
    /// Length of a period in game days.
    pub period_days: u16,
    /// Maximum stored currency.
    pub cap: i64,
    /// Optional place where the player may claim income.
    #[serde(default)]
    pub claim_location: Option<ContentId>,
}

/// A permit or mount that changes travel on matching routes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TravelAsset {
    /// Stable asset identifier.
    pub id: ContentId,
    /// Region granting access.
    pub region: ContentId,
    /// Required control and standing.
    pub access: RegionAccess,
    /// Route tags supported by the asset.
    pub route_tags: BTreeSet<ContentId>,
    /// Signed percentage change to travel time.
    pub travel_percent: i16,
    /// Permission supplied while the asset is held.
    #[serde(default)]
    pub permission: Option<ContentId>,
}

/// Regional policy for a campaign route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionalRoute {
    /// Campaign route identifier.
    pub route: ContentId,
    /// Region whose effects apply.
    pub region: ContentId,
    /// Tags used by effects and travel assets.
    pub tags: BTreeSet<ContentId>,
    /// Base danger from zero through ten.
    pub danger: u8,
    /// Permission required to use the route.
    #[serde(default)]
    pub required_permission: Option<ContentId>,
    /// Whether the main story depends on this route.
    #[serde(default)]
    pub essential: bool,
    /// Alternative route when this route is blocked.
    #[serde(default)]
    pub fallback_route: Option<ContentId>,
}

/// Optional regional content stored with the faction catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionalCatalog {
    /// Regions and their policies.
    #[serde(default)]
    pub regions: Vec<RegionDefinition>,
    /// Once-only player actions.
    #[serde(default)]
    pub actions: Vec<RegionalAction>,
    /// Responses to tagged actions.
    #[serde(default)]
    pub reactions: Vec<FactionReaction>,
    /// Passive income sources.
    #[serde(default)]
    pub incomes: Vec<RegionIncome>,
    /// Travel permits and mounts.
    #[serde(default)]
    pub assets: Vec<TravelAsset>,
    /// Route policies.
    #[serde(default)]
    pub routes: Vec<RegionalRoute>,
}

/// Persisted income cursor and unclaimed balance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomeState {
    /// Last full period boundary, in zero-based game days.
    pub last_day: u64,
    /// Currency available to claim.
    pub unclaimed: i64,
    /// Whether the source was eligible after the last update.
    pub active: bool,
}

/// Persistent regional progress. Derived control is calculated from influence.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionalState {
    /// Changed influence maps, keyed by region.
    pub influence: BTreeMap<ContentId, BTreeMap<ContentId, i16>>,
    /// Actions already resolved.
    pub completed: BTreeSet<ContentId>,
    /// Income cursors and balances.
    pub incomes: BTreeMap<ContentId, IncomeState>,
    /// Granted travel assets.
    pub assets: BTreeSet<ContentId>,
}

impl RegionalState {
    /// Returns whether an older save can omit regional progress.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.influence.is_empty()
            && self.completed.is_empty()
            && self.incomes.is_empty()
            && self.assets.is_empty()
    }
}

/// Player intent for regional systems.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionCommand {
    /// Resolve a tagged, once-only action.
    ApplyAction {
        /// Action identifier.
        action: ContentId,
    },
    /// Collect an eligible income source.
    ClaimIncome {
        /// Income identifier.
        source: ContentId,
    },
    /// Request an eligible travel asset.
    RequestAsset {
        /// Asset identifier.
        asset: ContentId,
    },
}

/// One clamped influence change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfluenceChange {
    /// Region affected.
    pub region: ContentId,
    /// Faction affected.
    pub faction: ContentId,
    /// Previous influence.
    pub previous: i16,
    /// New influence after clamping.
    pub current: i16,
    /// Requested change.
    pub requested: i16,
}

/// A replayable regional transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionEvent {
    /// An action changed influence and faction reputations.
    ActionResolved {
        /// Action identifier.
        action: ContentId,
        /// Explicit source tag.
        source_tag: ContentId,
        /// Clamped influence changes.
        influence: Vec<InfluenceChange>,
        /// Independent faction reactions.
        reactions: Vec<FactionEvent>,
    },
    /// An income cursor advanced or changed eligibility.
    IncomeSynced {
        /// Income source.
        source: ContentId,
        /// Previous saved cursor.
        previous: Option<IncomeState>,
        /// Updated cursor.
        current: IncomeState,
    },
    /// Income was transferred to the player.
    IncomeClaimed {
        /// Income source.
        source: ContentId,
        /// Amount transferred.
        amount: i64,
    },
    /// A travel asset was granted.
    AssetGranted {
        /// Granted asset.
        asset: ContentId,
    },
}

/// Validated regional content and deterministic calculations.
#[derive(Debug, Clone, Default)]
pub struct RegionRules {
    catalog: RegionalCatalog,
}

/// A source shown alongside a regional modifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionalModifier {
    /// Effect or asset identifier.
    pub source: ContentId,
    /// Player-facing explanation.
    pub description: String,
    /// Signed change in the units of the affected rule.
    pub amount: i16,
}

/// The regional consequences of taking a route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionalTravelView {
    /// Authored danger before modifiers.
    pub base_danger: u8,
    /// Final danger, bounded from zero through ten.
    pub danger: u8,
    /// Final travel time as a percentage of the base duration.
    pub time_percent: u16,
    /// Reason the route cannot be used.
    pub blocked: Option<String>,
    /// Explanations for the applied modifiers.
    pub sources: Vec<RegionalModifier>,
}

mod actions;
mod application;
mod income;
mod queries;
mod validation;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FactionDefinition, ReputationRank, WorldState};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> (RegionRules, FactionRules, GameState) {
        let a = id("test.faction.archive");
        let b = id("test.faction.watch");
        let factions = [a.clone(), b.clone()]
            .into_iter()
            .map(|faction| FactionDefinition {
                id: faction.clone(),
                name: faction.to_string(),
                ranks: vec![ReputationRank {
                    id: "base".into(),
                    minimum: -100,
                    name: "Base".into(),
                }],
                groups: vec![],
                initial_leader: None,
                allies: vec![],
                rivals: vec![],
                one_sided: BTreeSet::new(),
                known_goals: vec![],
                quests: vec![],
            })
            .collect();
        let factions = FactionRules::new(factions, vec![]).unwrap();
        let region = id("test.region.district");
        let access = RegionAccess {
            control: ControlRequirement::Controlled(a.clone()),
            standing: Some(StandingRequirement {
                faction: a.clone(),
                minimum: 20,
                maximum: 100,
            }),
        };
        let catalog = RegionalCatalog {
            regions: vec![RegionDefinition {
                id: region.clone(),
                name: "District".into(),
                locations: [id("test.location.hall")].into(),
                policy: ControlPolicy {
                    minimum_control: 40,
                    required_lead: 15,
                    minimum_influence: -100,
                    maximum_influence: 100,
                },
                initial_influence: [(a.clone(), 42), (b.clone(), 35)].into(),
                effects: vec![RegionEffect {
                    id: id("test.effect.research"),
                    access: access.clone(),
                    kind: RegionEffectKind::Skill {
                        skill: id("test.skill.research"),
                        amount: 2,
                    },
                    description: "Archive support".into(),
                }],
            }],
            actions: vec![RegionalAction {
                id: id("test.action.protect"),
                scene: id("test.scene.hall"),
                label: "Protect the records".into(),
                source_tag: id("test.tag.protect"),
                influence: vec![InfluenceDelta {
                    region: region.clone(),
                    faction: a.clone(),
                    amount: 20,
                }],
            }],
            reactions: vec![
                FactionReaction {
                    id: id("test.reaction.archive"),
                    source_tag: id("test.tag.protect"),
                    faction: a,
                    amount: 20,
                },
                FactionReaction {
                    id: id("test.reaction.watch"),
                    source_tag: id("test.tag.protect"),
                    faction: b,
                    amount: -10,
                },
            ],
            incomes: vec![RegionIncome {
                id: id("test.income.archive"),
                region,
                access,
                amount: 5,
                period_days: 2,
                cap: 12,
                claim_location: Some(id("test.location.hall")),
            }],
            ..Default::default()
        };
        let rules = RegionRules::new(catalog, &factions).unwrap();
        let mut state = GameState::new(id("test.scene.hall"));
        state.world = Some(WorldState::new(id("test.location.hall"), true, vec![]));
        (rules, factions, state)
    }

    #[test]
    fn control_reactions_and_capped_income_survive_resume() {
        let (rules, factions, mut state) = fixture();
        let region = id("test.region.district");
        assert_eq!(
            rules.control(&state, &region),
            Some(RegionControl::Contested)
        );
        let command = RegionCommand::ApplyAction {
            action: id("test.action.protect"),
        };
        let events = rules.plan(&state, &factions, &command).unwrap();
        for event in &events {
            assert!(rules.apply(&mut state, &factions, event));
        }
        assert_eq!(
            rules.control(&state, &region),
            Some(RegionControl::Controlled(id("test.faction.archive")))
        );
        assert_eq!(
            FactionRules::reputation(&state, &id("test.faction.archive")),
            20
        );
        assert_eq!(
            FactionRules::reputation(&state, &id("test.faction.watch")),
            -10
        );
        assert_eq!(
            rules.skill_modifiers(&state, &id("test.skill.research"))[0].amount,
            2
        );
        assert!(rules.plan(&state, &factions, &command).is_err());
        let encoded = ron::to_string(&state).unwrap();
        let mut resumed: GameState = ron::from_str(&encoded).unwrap();
        resumed.world.as_mut().unwrap().clock.total_minutes = 7 * 1440;
        let claim = RegionCommand::ClaimIncome {
            source: id("test.income.archive"),
        };
        let events = rules.plan(&resumed, &factions, &claim).unwrap();
        for event in &events {
            assert!(rules.apply(&mut resumed, &factions, event));
        }
        assert_eq!(i64::from(resumed.money), 12);
        assert!(rules.plan(&resumed, &factions, &claim).is_err());
        assert!(!rules.apply(&mut resumed, &factions, &events[0]));
    }
}
