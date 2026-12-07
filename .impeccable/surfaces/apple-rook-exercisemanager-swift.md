---
version: 1
slug: "apple-rook-exercisemanager-swift"
primary_target: "apple/Rook/ExerciseManager.swift"
related_targets: ["apple/Rook/ExercisePicker.swift","apple/Rook/RoutineEditor.swift"]
---

# rook exercises

Mode: Operate. Platform: native iPhone, SwiftUI.
User job: keep their own exercise list clean: create, rename, set equipment and
muscles, archive, and merge duplicates without losing logged history.
Entry points: Settings › Exercises (bulk tidy-up) and the routine editor's
Choose exercise picker (create, edit, archive one at a time).
Evidence: the user's own exercises and stored usage; the bundled library is read-only.

## Direction contract

THESIS: Tidy like a native list: select rows, then act from the bottom toolbar.
Refuses card grids, dashboards, and per-row button clutter.

OWN-WORLD: Route markers. Adaptive navy/slate canvas and surface rows, brand-blue
tint, system SF text with tabular counts. Signature move: each exercise row
ends with three small usage route markers that fill at 1, 5, and 10 logged
sessions, beside the session count.

STORY: The user sees which exercises carry history, selects duplicates, and
merges them into one after a preview and a backup recommendation. Archiving
hides an exercise from choosing while its history stays visible.

FIRST VIEWPORT: Inline "Exercises" navigation with Edit/Done and New; search;
"Yours" section of rows (name, equipment · primary muscles, usage markers and
count); "Archived" section with Restore; a read-only "Library" row. In Edit
mode, native selection circles and a bottom toolbar with Archive and Merge N….

FORM: Dealt structure 2 of 3 (list order 6 of 7), chosen by the maintainer.
seed:cec2692c68924b20

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
