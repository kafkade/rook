# rook active workout

Mode: Operate. Platform: native iPhone, SwiftUI.
User job: record a set between efforts, rest, and resume without losing place.
Evidence: optional user-created routine; actual locally stored history.
The browser comparison is illustrative, not native-rendering evidence.

## Direction contract

THESIS: Route markers. Show completed work and the next editable set clearly;
reject decorative motivation, rings, and dense dashboard chrome.

OWN-WORLD: Adaptive slate/navy surfaces, brand-blue interaction tint, native
SF text with tabular values, compact comparisons, and generous touch targets.

STORY: The user records their own effort, sees where they are, and returns
after rest. History informs inputs without issuing training prescriptions.

FIRST VIEWPORT: Native inline workout navigation with Close and Finish;
routine title and completion count; small completed-set route markers;
rest deadline centered between −15 and +15 with Skip rest below (#23), or
the paused block with Resume when paused from the toolbar (#25); exercise
title and editable set rows
tailored to the exercise's measure (load/reps, ± load, reps, time, distance
with a unit menu) beside previous values. A workout remains resumable after dismissal.
A workout started empty shows its time-of-day title and one invitation to
add the first exercise; headers carry note and ellipsis actions (move,
remove with confirmation), and Add exercise follows the last exercise (#22).

FORM: User-pinned Route markers from the visual comparison, overriding the
earlier hand. Seed key 66b9029c. Inline comparison charts are deferred;
basic progress lives in its separate view.

FINISH: Fresh review found one light-mode exercise-footer contrast defect.
Its recaptured verdict is ship for the resolved fix, not a new whole-surface
audit. General-purpose agents substituted for the unavailable named finish
reviewer and documenter. DESIGN.md and .impeccable/design.json record the built
native system; the original programmatic icon carries embedded provenance.
Rest v2, pause, and the Lock Screen Live Activity (#23–#25) follow user-picked
mockups B, R1, P2, and L1; captured in light, dark, accessibility XXXL, the
Dynamic Island, and the simulator Lock Screen.
Native tests pass. The keyboard-edit frame warning, physical-device testing,
and VoiceOver verification remain documented limitations.
The #20 measure rows were captured in light, dark, and accessibility XXXL; the
review found picker results defaulting carries to km and a checkmark
outgrowing its fixed circle at large text, both fixed and recaptured.
The plate calculator (#27, spec 003) follows user-picked mockup B: barbell
rows show a drawn-sleeve per-side summary under the row that opens the
calculator. The calculator sheet and plates-and-bars settings follow the
approved sheet mockup, with Done only (accepted with plan 003). Built and
captured in light, dark, and accessibility XXXL; the sheet, unreachable
state, and Plates and bars pass the accessibility audit at both sizes, and
the workout screen with plate lines at the largest size.
The warm-up generator (#28, spec 004) follows user-picked mockup A: the
exercise's ••• menu offers "Add warm-ups" (or "Redo warm-ups") with its target
as the subtitle, between Rest timer and Move up, and adds W rows with plate
lines at once. Settings › Warm-ups follows the rendered scheme mockup. The
exercise title now uses the explicit secondary role (the header gray measured
3.3:1 in the audit).
Personal records (#29, spec 005) follow user-picked mockup A: a completed set
that sets a record gets one quiet line under its plate line (summit mark,
"Record" in primary, record names in secondary; never the tint, since it isn't
tappable). VoiceOver reads it as the completion button's value ("Completed.
Record: …") because the line alone failed the audit's hit-area check. History
detail shows the same line; Progress › Records follows the approved records
list mockup. Passes the accessibility audit at both sizes.
