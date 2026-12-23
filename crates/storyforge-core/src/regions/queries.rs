//! Query regional control, access, and travel modifiers.

use super::{
    BTreeSet, ContentId, ControlRequirement, FactionRules, GameState, RegionAccess, RegionControl,
    RegionDefinition, RegionEffect, RegionEffectKind, RegionRules, RegionalCatalog,
    RegionalModifier, RegionalTravelView,
};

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
}
