# Phase 05 tasklist: world exploration and time

- [x] Add locations and routes.
- [x] Add travel distance and event slots.
- [x] Add deterministic journey selection.
- [x] Add clocks, schedules, rest, and story hooks.
- [x] Add interrupted-travel save tests.

## Implementation Notes

- `storyforge-core` owns `WorldState`, `JourneyState`, `WorldClock`, and the
  `StartTravel`, `AdvanceJourney`, and `Rest` command reducers.
- `world.ron` owns locations, directed routes, event slots, and absolute-time
  schedule hooks. Validation rejects missing locations/scenes and invalid route
  distances before play.
- Event candidates are selected once when travel starts and the resulting
  `planned_events` list is serialized in the save aggregate.
- The map screen uses `m`, `Up/Down`, and `Enter` for route selection. During a
  journey, `n` advances one hour; `r` rests when the current location permits it.
