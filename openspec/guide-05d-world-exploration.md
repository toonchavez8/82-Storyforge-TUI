# Guide 05d: world exploration and time

## Scope

Phase 5 adds the smallest content-driven world layer without moving gameplay
rules into the TUI. Campaign data defines locations, directed routes, route
distance, event candidates, rest permissions, and absolute-time schedule hooks.
The core reducer owns selection, clock advancement, event triggering, arrival,
and rest recovery.

## Runtime Contract

- `WorldState` is part of `GameState` and is serialized with the existing save
  payload.
- `StartTravel` validates the current location and route distance, then selects
  one candidate from each populated event slot using the authoritative RNG.
- Selected events are stored in `JourneyState.planned_events`; resuming a save
  never rerolls an already selected journey.
- `AdvanceJourney` advances one hour, fires the planned event for that segment,
  crosses any newly eligible schedule hooks, and completes arrival at the final
  segment.
- `Rest` is rejected during travel or at a location without `can_rest`; a valid
  rest advances eight hours, fires schedule hooks, and restores the character's
  calculated maximum HP.
- Travel events and schedule hooks may set flags or enter validated scenes.

## Content Contract

`campaigns/<pack>/world.ron` contains:

- `starting_location`
- `locations` with `id`, `title`, `description`, and `can_rest`
- `routes` with `from`, `to`, `distance`, and `event_slots`
- `schedules` with an absolute `at_minute` and optional flag/scene effects

Validation rejects missing route locations, invalid distances, and missing scene
targets before the TUI starts.

## TUI Contract

- `m` opens the map and focuses route actions.
- `Up/Down` selects a route and `Enter` starts it.
- `n` advances an active journey by one hour.
- `r` rests when the current location permits it.
- `q` persists the current checkpoint and exits.

The manual playtest is intentionally short: start the academy pack, finish
creation, travel one hour, quit, relaunch, verify the journey resumes, finish
the route, and rest at a rest-enabled destination.
