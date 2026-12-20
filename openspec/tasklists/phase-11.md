# Phase 11 tasklist: ASCII, animation, and accessibility

- [x] Add ASCII border mode.
- [x] Add no-color semantic fallbacks.
- [x] Add reduced-motion and instant-text settings.
- [x] Add safe timed animation.
- [x] Add transcript mode.
- [x] Add art validation and snapshot coverage.

## Accessibility and presentation — 2026-12-20

Settings live in the user's configuration directory and apply to every pack.
The terminal supports true color, ANSI palettes, no color, ASCII glyphs, reduced
motion, instant text, optional hints, and combat confirmation. An active reveal
consumes its skip key. Idle input blocks until the next event.

The art loader checks file references, dimensions, frame timing, bounded loops,
ASCII fallbacks, and public attribution. Scene tags can provide reduced prose
or an unconditional skip choice. The campaign notice appears before play.

The public three-watch route completed in transcript mode through the council
ending. The binary playthrough test checks the ending and absence of terminal
escape sequences. Reviewed layout snapshots cover 80x24, 120x36, reduced motion,
and the resize warning. See the [play steps](../../campaigns/arc-demo/README.md).
The second-terminal manual check remains to be performed on an available terminal.
