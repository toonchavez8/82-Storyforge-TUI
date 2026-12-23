//! Plan regional actions, claims, and asset requests.

use super::{ContentId, FactionRules, GameState, InfluenceChange, Money, RegionEvent, RegionRules};

impl RegionRules {
    pub(super) fn action_event(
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

    pub(super) fn claim_event(
        &self,
        state: &GameState,
        id: &ContentId,
    ) -> Result<RegionEvent, String> {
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

    pub(super) fn asset_event(
        &self,
        state: &GameState,
        id: &ContentId,
    ) -> Result<RegionEvent, String> {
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
}
