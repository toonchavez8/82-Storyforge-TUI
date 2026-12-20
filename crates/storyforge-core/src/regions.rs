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

impl RegionRules {
    /// Returns the authored regional catalog.
    #[must_use]
    pub const fn catalog(&self) -> &RegionalCatalog {
        &self.catalog
    }

    /// Derives control using the region's bounded influence policy.
    #[must_use]
    pub fn control(&self, state: &GameState, region: &ContentId) -> Option<RegionControl> {
        let definition = self.region(region)?;
        let influence = state
            .regions
            .influence
            .get(region)
            .unwrap_or(&definition.initial_influence);
        let mut ranked: Vec<_> = influence.iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let Some((leader, score)) = ranked.first() else {
            return Some(RegionControl::Uncontrolled);
        };
        if **score < definition.policy.minimum_control {
            return Some(RegionControl::Uncontrolled);
        }
        if let Some((_, runner_up)) = ranked.get(1) {
            let lead = i32::from(**score) - i32::from(**runner_up);
            if lead == 0 || lead < i32::from(definition.policy.required_lead) {
                return Some(RegionControl::Contested);
            }
        }
        Some(RegionControl::Controlled((*leader).clone()))
    }

    /// Looks up an authored region.
    #[must_use]
    pub fn region(&self, id: &ContentId) -> Option<&RegionDefinition> {
        self.catalog.regions.iter().find(|region| &region.id == id)
    }

    /// Tests control and reputation against an authored access condition.
    #[must_use]
    pub fn has_access(&self, state: &GameState, region: &ContentId, access: &RegionAccess) -> bool {
        let Some(control) = self.control(state, region) else {
            return false;
        };
        let matches = match (&access.control, control) {
            (ControlRequirement::Any, _)
            | (ControlRequirement::Uncontrolled, RegionControl::Uncontrolled)
            | (ControlRequirement::Contested, RegionControl::Contested) => true,
            (ControlRequirement::Controlled(required), RegionControl::Controlled(actual)) => {
                required == &actual
            }
            _ => false,
        };
        matches
            && access.standing.as_ref().is_none_or(|standing| {
                (standing.minimum..=standing.maximum)
                    .contains(&FactionRules::reputation(state, &standing.faction))
            })
    }

    /// Returns active effects in stable identifier order.
    #[must_use]
    pub fn active_effects<'a>(
        &'a self,
        state: &GameState,
        region: &ContentId,
    ) -> Vec<&'a RegionEffect> {
        let Some(definition) = self.region(region) else {
            return Vec::new();
        };
        let mut effects: Vec<_> = definition
            .effects
            .iter()
            .filter(|effect| self.has_access(state, region, &effect.access))
            .collect();
        effects.sort_by(|a, b| a.id.cmp(&b.id));
        effects
    }

    /// Returns the region containing a world location.
    #[must_use]
    pub fn region_at(&self, location: &ContentId) -> Option<&RegionDefinition> {
        self.catalog
            .regions
            .iter()
            .find(|region| region.locations.contains(location))
    }

    /// Returns skill modifiers at the player's current location in stable order.
    #[must_use]
    pub fn skill_modifiers(&self, state: &GameState, skill: &ContentId) -> Vec<RegionalModifier> {
        let Some(region) = state
            .world
            .as_ref()
            .and_then(|world| self.region_at(&world.current_location))
        else {
            return Vec::new();
        };
        self.active_effects(state, &region.id)
            .into_iter()
            .filter_map(|effect| {
                let RegionEffectKind::Skill {
                    skill: target,
                    amount,
                } = &effect.kind
                else {
                    return None;
                };
                (target == skill).then(|| RegionalModifier {
                    source: effect.id.clone(),
                    description: effect.description.clone(),
                    amount: i16::from(*amount),
                })
            })
            .collect()
    }

    /// Returns whether a region-gated mission can begin. Ungated quests remain available.
    #[must_use]
    pub fn mission_available(&self, state: &GameState, quest: &ContentId) -> bool {
        let mut gated = false;
        for region in &self.catalog.regions {
            for effect in &region.effects {
                if matches!(&effect.kind, RegionEffectKind::Mission { quest: target } if target == quest)
                {
                    gated = true;
                    if self.has_access(state, &region.id, &effect.access) {
                        return true;
                    }
                }
            }
        }
        !gated
    }

    /// Returns the combined shop price adjustment in basis points.
    #[must_use]
    pub fn shop_adjustment(&self, state: &GameState, shop: &ContentId) -> i16 {
        let mut amount = 0_i32;
        for region in &self.catalog.regions {
            for effect in self.active_effects(state, &region.id) {
                if let RegionEffectKind::ShopPrice {
                    shop: target,
                    basis_points,
                } = &effect.kind
                    && target == shop
                {
                    amount = amount.saturating_add(i32::from(*basis_points));
                }
            }
        }
        i16::try_from(amount.clamp(-9000, 20000)).unwrap_or(0)
    }

    /// Calculates route danger, access, and duration from active effects and assets.
    #[must_use]
    pub fn travel_view(
        &self,
        state: &GameState,
        route_id: &ContentId,
    ) -> Option<RegionalTravelView> {
        let route = self
            .catalog
            .routes
            .iter()
            .find(|route| &route.route == route_id)?;
        let mut danger = i32::from(route.danger);
        let mut percent = 100_i32;
        let mut permissions = BTreeSet::new();
        let mut blocked = None;
        let mut sources = Vec::new();
        for effect in self.active_effects(state, &route.region) {
            let amount = match &effect.kind {
                RegionEffectKind::TravelTime {
                    tag,
                    percent: delta,
                } if route.tags.contains(tag) => {
                    percent = percent.saturating_add(i32::from(*delta));
                    *delta
                }
                RegionEffectKind::Danger { tag, amount } if route.tags.contains(tag) => {
                    danger = danger.saturating_add(i32::from(*amount));
                    i16::from(*amount)
                }
                RegionEffectKind::Permission { permission } => {
                    permissions.insert(permission.clone());
                    0
                }
                RegionEffectKind::BlockRoute { tag } if route.tags.contains(tag) => {
                    blocked = Some(effect.description.clone());
                    0
                }
                _ => continue,
            };
            sources.push(RegionalModifier {
                source: effect.id.clone(),
                description: effect.description.clone(),
                amount,
            });
        }
        for asset in &self.catalog.assets {
            if state.regions.assets.contains(&asset.id)
                && self.has_access(state, &asset.region, &asset.access)
                && !asset.route_tags.is_disjoint(&route.tags)
            {
                percent = percent.saturating_add(i32::from(asset.travel_percent));
                if let Some(permission) = &asset.permission {
                    permissions.insert(permission.clone());
                }
                sources.push(RegionalModifier {
                    source: asset.id.clone(),
                    description: "Travel asset".into(),
                    amount: asset.travel_percent,
                });
            }
        }
        if blocked.is_none()
            && route
                .required_permission
                .as_ref()
                .is_some_and(|permission| !permissions.contains(permission))
        {
            blocked = Some("A travel permission is required.".into());
        }
        Some(RegionalTravelView {
            base_danger: route.danger,
            danger: u8::try_from(danger.clamp(0, 10)).unwrap_or(0),
            time_percent: u16::try_from(percent.clamp(10, 300)).unwrap_or(100),
            blocked,
            sources,
        })
    }

    /// Builds and validates the regional catalog against known factions.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid policies, references, or duplicate IDs.
    #[expect(
        clippy::too_many_lines,
        reason = "catalog validation keeps cross-references together"
    )]
    pub fn new(mut catalog: RegionalCatalog, factions: &FactionRules) -> Result<Self, String> {
        let known_faction = |id: &ContentId| factions.factions().any(|faction| &faction.id == id);
        let mut regions = BTreeSet::new();
        let mut locations = BTreeSet::new();
        let mut effects = BTreeSet::new();
        let access_valid = |access: &RegionAccess| {
            let control_valid = match &access.control {
                ControlRequirement::Controlled(id) => known_faction(id),
                _ => true,
            };
            control_valid
                && access.standing.as_ref().is_none_or(|standing| {
                    known_faction(&standing.faction)
                        && -100 <= standing.minimum
                        && standing.minimum <= standing.maximum
                        && standing.maximum <= 100
                })
        };
        for region in &mut catalog.regions {
            let policy = region.policy;
            if !regions.insert(region.id.clone())
                || region.name.trim().is_empty()
                || region.locations.is_empty()
                || region
                    .locations
                    .iter()
                    .any(|id| !locations.insert(id.clone()))
                || policy.minimum_influence >= policy.maximum_influence
                || !(policy.minimum_influence..=policy.maximum_influence)
                    .contains(&policy.minimum_control)
                || policy.required_lead == 0
                || region.initial_influence.is_empty()
                || region.initial_influence.iter().any(|(faction, value)| {
                    !known_faction(faction)
                        || !(policy.minimum_influence..=policy.maximum_influence).contains(value)
                })
            {
                return Err(format!("invalid region `{}`", region.id));
            }
            region.effects.sort_by(|a, b| a.id.cmp(&b.id));
            for effect in &region.effects {
                let valid_kind = match &effect.kind {
                    RegionEffectKind::Skill { amount, .. }
                    | RegionEffectKind::Danger { amount, .. } => {
                        *amount != 0 && (-10..=10).contains(amount)
                    }
                    RegionEffectKind::ShopPrice { basis_points, .. } => {
                        *basis_points != 0 && (-9000..=20000).contains(basis_points)
                    }
                    RegionEffectKind::TravelTime { percent, .. } => {
                        *percent != 0 && (-90..=200).contains(percent)
                    }
                    RegionEffectKind::Permission { .. }
                    | RegionEffectKind::BlockRoute { .. }
                    | RegionEffectKind::Mission { .. } => true,
                };
                if !effects.insert(effect.id.clone())
                    || effect.description.trim().is_empty()
                    || !access_valid(&effect.access)
                    || !valid_kind
                {
                    return Err(format!("invalid regional effect `{}`", effect.id));
                }
            }
        }
        let mut actions = BTreeSet::new();
        let mut tags = BTreeSet::new();
        for action in &catalog.actions {
            let mut changes = BTreeSet::new();
            if !actions.insert(action.id.clone())
                || action.label.trim().is_empty()
                || action.influence.iter().any(|change| {
                    change.amount == 0
                        || !known_faction(&change.faction)
                        || !changes.insert((&change.region, &change.faction))
                        || !catalog.regions.iter().any(|region| {
                            region.id == change.region
                                && region.initial_influence.contains_key(&change.faction)
                        })
                })
            {
                return Err(format!("invalid regional action `{}`", action.id));
            }
            tags.insert(action.source_tag.clone());
        }
        let mut reactions = BTreeSet::new();
        for reaction in &catalog.reactions {
            if !reactions.insert(reaction.id.clone())
                || !tags.contains(&reaction.source_tag)
                || !known_faction(&reaction.faction)
                || reaction.amount == 0
                || !(-200..=200).contains(&reaction.amount)
                || factions.actions().any(|action| action.id == reaction.id)
            {
                return Err(format!("invalid faction reaction `{}`", reaction.id));
            }
        }
        let mut incomes = BTreeSet::new();
        for income in &catalog.incomes {
            if !incomes.insert(income.id.clone())
                || !regions.contains(&income.region)
                || !access_valid(&income.access)
                || income.period_days == 0
                || income.amount <= 0
                || income.cap < income.amount
            {
                return Err(format!("invalid regional income `{}`", income.id));
            }
        }
        let mut assets = BTreeSet::new();
        for asset in &catalog.assets {
            if !assets.insert(asset.id.clone())
                || !regions.contains(&asset.region)
                || !access_valid(&asset.access)
                || asset.route_tags.is_empty()
                || !(-90..=200).contains(&asset.travel_percent)
            {
                return Err(format!("invalid travel asset `{}`", asset.id));
            }
        }
        let mut routes = BTreeSet::new();
        for route in &catalog.routes {
            if !routes.insert(route.route.clone()) || !regions.contains(&route.region) || route.danger > 10
                || route.fallback_route.as_ref() == Some(&route.route)
                || (route.essential && route.fallback_route.is_none()
                    && (route.required_permission.is_some() || catalog.regions.iter().any(|region|
                        region.id == route.region && region.effects.iter().any(|effect| matches!(
                            &effect.kind, RegionEffectKind::BlockRoute { tag } if route.tags.contains(tag)
                        )))))
            {
                return Err(format!("invalid regional route `{}`", route.route));
            }
        }
        for route in &catalog.routes {
            if route
                .fallback_route
                .as_ref()
                .is_some_and(|id| !routes.contains(id))
            {
                return Err(format!("unknown fallback for route `{}`", route.route));
            }
        }
        Ok(Self { catalog })
    }

    fn income(&self, id: &ContentId) -> Option<&RegionIncome> {
        self.catalog.incomes.iter().find(|entry| &entry.id == id)
    }

    fn income_sync(
        &self,
        state: &GameState,
        income: &RegionIncome,
    ) -> Result<Option<RegionEvent>, String> {
        let day = state
            .world
            .as_ref()
            .ok_or("regional income requires a world clock")?
            .clock
            .total_minutes
            / 1440;
        let active = self.has_access(state, &income.region, &income.access);
        let previous = state.regions.incomes.get(&income.id).cloned();
        let mut current = previous.clone().unwrap_or(IncomeState {
            last_day: 0,
            unclaimed: 0,
            active,
        });
        if current.last_day > day || !(0..=income.cap).contains(&current.unclaimed) {
            return Err("invalid saved regional income".into());
        }
        if current.active {
            let periods = (day - current.last_day) / u64::from(income.period_days);
            let earned = i128::from(income.amount) * i128::from(periods);
            current.unclaimed =
                i64::try_from((i128::from(current.unclaimed) + earned).min(i128::from(income.cap)))
                    .map_err(|_| "regional income overflow")?;
            current.last_day += periods * u64::from(income.period_days);
        }
        if current.active != active || !active {
            current.last_day = day;
            current.active = active;
        }
        let unchanged = previous
            .as_ref()
            .map_or(current.last_day == 0 && current.unclaimed == 0, |old| {
                old == &current
            });
        Ok((!unchanged).then(|| RegionEvent::IncomeSynced {
            source: income.id.clone(),
            previous,
            current,
        }))
    }

    fn action_event(
        &self,
        state: &GameState,
        factions: &FactionRules,
        id: &ContentId,
    ) -> Result<RegionEvent, String> {
        let action = self
            .catalog
            .actions
            .iter()
            .find(|entry| &entry.id == id)
            .ok_or("unknown regional action")?;
        if state.active_scene != action.scene
            || state.regions.completed.contains(id)
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
        {
            return Err("regional action is unavailable here or already completed".into());
        }
        let mut influence = Vec::new();
        for delta in &action.influence {
            let region = self.region(&delta.region).ok_or("unknown region")?;
            let values = state
                .regions
                .influence
                .get(&region.id)
                .unwrap_or(&region.initial_influence);
            let previous = *values
                .get(&delta.faction)
                .ok_or("unknown regional faction")?;
            let current = previous.saturating_add(delta.amount).clamp(
                region.policy.minimum_influence,
                region.policy.maximum_influence,
            );
            influence.push(InfluenceChange {
                region: delta.region.clone(),
                faction: delta.faction.clone(),
                previous,
                current,
                requested: delta.amount,
            });
        }
        let mut projected = state.clone();
        let mut responses: Vec<_> = self
            .catalog
            .reactions
            .iter()
            .filter(|reaction| reaction.source_tag == action.source_tag)
            .collect();
        responses.sort_by(|a, b| a.id.cmp(&b.id));
        let mut reactions = Vec::new();
        for reaction in responses {
            let event = factions.plan_reputation_change(
                &projected,
                &reaction.faction,
                &reaction.id,
                reaction.amount,
            )?;
            FactionRules::apply(&mut projected, &event);
            reactions.push(event);
        }
        Ok(RegionEvent::ActionResolved {
            action: id.clone(),
            source_tag: action.source_tag.clone(),
            influence,
            reactions,
        })
    }

    fn claim_event(&self, state: &GameState, id: &ContentId) -> Result<RegionEvent, String> {
        let income = self.income(id).ok_or("unknown regional income")?;
        if income.claim_location.as_ref().is_some_and(|location| {
            state
                .world
                .as_ref()
                .is_none_or(|world| world.journey.is_some() || &world.current_location != location)
        }) || !self.has_access(state, &income.region, &income.access)
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
        {
            return Err("regional income is unavailable here".into());
        }
        let amount = state
            .regions
            .incomes
            .get(id)
            .map_or(0, |entry| entry.unclaimed);
        if amount <= 0
            || state
                .money
                .checked_add(Money::new(amount).map_err(|error| error.to_string())?)
                .is_err()
        {
            return Err("no regional income can be claimed".into());
        }
        Ok(RegionEvent::IncomeClaimed {
            source: id.clone(),
            amount,
        })
    }

    fn asset_event(&self, state: &GameState, id: &ContentId) -> Result<RegionEvent, String> {
        let asset = self
            .catalog
            .assets
            .iter()
            .find(|entry| &entry.id == id)
            .ok_or("unknown travel asset")?;
        if state.regions.assets.contains(id)
            || !self.has_access(state, &asset.region, &asset.access)
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
        {
            return Err("travel asset is unavailable".into());
        }
        Ok(RegionEvent::AssetGranted { asset: id.clone() })
    }

    fn apply_unchecked(&self, state: &mut GameState, event: &RegionEvent) -> Result<(), String> {
        match event {
            RegionEvent::ActionResolved {
                action,
                influence,
                reactions,
                ..
            } => {
                for change in influence {
                    let initial = &self
                        .region(&change.region)
                        .ok_or("unknown region")?
                        .initial_influence;
                    state
                        .regions
                        .influence
                        .entry(change.region.clone())
                        .or_insert_with(|| initial.clone())
                        .insert(change.faction.clone(), change.current);
                }
                for reaction in reactions {
                    FactionRules::apply(state, reaction);
                }
                state.regions.completed.insert(action.clone());
            }
            RegionEvent::IncomeSynced {
                source, current, ..
            } => {
                state
                    .regions
                    .incomes
                    .insert(source.clone(), current.clone());
            }
            RegionEvent::IncomeClaimed { source, amount } => {
                let next = state
                    .money
                    .checked_add(Money::new(*amount).map_err(|error| error.to_string())?)
                    .map_err(|error| error.to_string())?;
                state
                    .regions
                    .incomes
                    .get_mut(source)
                    .ok_or("missing income cursor")?
                    .unclaimed = 0;
                state.money = next;
            }
            RegionEvent::AssetGranted { asset } => {
                state.regions.assets.insert(asset.clone());
            }
        }
        Ok(())
    }

    pub(crate) fn sync(&self, state: &GameState) -> Result<Vec<RegionEvent>, String> {
        let mut events = Vec::new();
        for income in &self.catalog.incomes {
            if let Some(event) = self.income_sync(state, income)? {
                events.push(event);
            }
        }
        Ok(events)
    }

    /// Plans a regional command, including income accrued before eligibility changes.
    ///
    /// # Errors
    /// Returns the reason the requested action is unavailable.
    pub fn plan(
        &self,
        state: &GameState,
        factions: &FactionRules,
        command: &RegionCommand,
    ) -> Result<Vec<RegionEvent>, String> {
        let mut projected = state.clone();
        let mut events = self.sync(&projected)?;
        for event in &events {
            self.apply_unchecked(&mut projected, event)?;
        }
        let event = match command {
            RegionCommand::ApplyAction { action } => {
                self.action_event(&projected, factions, action)?
            }
            RegionCommand::ClaimIncome { source } => self.claim_event(&projected, source)?,
            RegionCommand::RequestAsset { asset } => self.asset_event(&projected, asset)?,
        };
        self.apply_unchecked(&mut projected, &event)?;
        events.push(event);
        events.extend(self.sync(&projected)?);
        Ok(events)
    }

    pub(crate) fn apply(
        &self,
        state: &mut GameState,
        factions: &FactionRules,
        event: &RegionEvent,
    ) -> bool {
        let expected = match event {
            RegionEvent::ActionResolved { action, .. } => {
                self.action_event(state, factions, action).map(Some)
            }
            RegionEvent::IncomeSynced { source, .. } => self
                .income(source)
                .ok_or_else(|| "unknown income".into())
                .and_then(|income| self.income_sync(state, income)),
            RegionEvent::IncomeClaimed { source, .. } => self.claim_event(state, source).map(Some),
            RegionEvent::AssetGranted { asset } => self.asset_event(state, asset).map(Some),
        };
        expected.as_ref() == Ok(&Some(event.clone())) && self.apply_unchecked(state, event).is_ok()
    }
}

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
