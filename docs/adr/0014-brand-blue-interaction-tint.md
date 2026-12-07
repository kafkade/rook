# ADR 0014: Brand-blue interaction tint

Status: Accepted. Date: 2026-12-06.

## Context

The approved Route markers direction (`DESIGN.md`) paired adaptive navy/slate
surfaces with an amber interaction tint. The rook brand (`brand/`) then made
Flexoki blue-600 `#205EA6` rook's colour, with blue-200 `#92BFDB` for the dark
appearance, so the app icon was blue while nothing inside the app was. #106
asked for a decision. The maintainer compared five options rendered on the
active-workout screen in light and dark: keep amber, brand blue, a deeper blue,
blue markers with amber actions, and brand blue on the kafkade paper and night
neutrals.

## Decision

- The interaction tint (`RookColor.accent`) is the brand blue: `#205EA6` in
  light and `#92BFDB` in dark, matching the app icon. It covers the global
  tint, prominent and bordered actions, rest actions, exercise progress,
  completed-set markers, and Progress chart marks.
- The on-accent colours are unchanged: white on blue-600 (6.5 : 1) and the dark
  canvas `#101D30` on blue-200 (8.6 : 1), both above WCAG AA for text and
  controls.
- Everything else in Route markers stays: adaptive navy/slate canvas and
  surfaces, secondary and track colours, native controls, SF and Dynamic Type,
  and explicit completion states.

## Consequences

- One colour for the icon and the app. The interface is calmer and more
  monochrome than with amber, because the tint and the surfaces are both cool.
- Light-mode tinted text on the canvas (`#EDF2F7`) is 5.8 : 1, lower than
  amber's 6.9 : 1 but above AA; on the white surface it is 6.5 : 1.
- `DESIGN.md` and `.impeccable/design.json` record the new tint. Earlier
  simulator captures in `.impeccable/review/` show amber and are historical.
