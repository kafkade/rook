---
name: rook
description: Route markers for a native iPhone workout record.
colors:
  accent-light: "rgb(12.5% 36.9% 65.1%)"
  accent-dark: "rgb(57.3% 74.9% 85.9%)"
  on-accent-light: "rgb(100% 100% 100%)"
  on-accent-dark: "rgb(6.3% 11.4% 18.8%)"
  canvas-light: "rgb(93% 95% 97%)"
  canvas-dark: "rgb(6.3% 11.4% 18.8%)"
  surface-light: "rgb(100% 100% 100%)"
  surface-dark: "rgb(9.8% 16.1% 25.1%)"
  secondary-light: "rgb(31% 38% 47%)"
  secondary-dark: "rgb(70% 77% 85%)"
  track-light: "rgb(76% 81% 87%)"
  track-dark: "rgb(21% 28% 37%)"
  warning-light: "rgb(60.4% 20.4% 7.1%)"
  warning-dark: "rgb(96.5% 72.5% 54.1%)"
typography:
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
    fontWeight: 700
  title2:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
    fontWeight: 700
  title3:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
    fontWeight: 700
  headline:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
  subheadline:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
  caption:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
  footnote:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
  numeric:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
    fontFeature: "'tnum' 1"
spacing:
  tight: "3pt"
  detail: "5pt"
  marker: "6pt"
  row: "8pt"
  section: "12pt"
  privacy: "16pt"
  introduction: "18pt"
components:
  button-primary-light:
    backgroundColor: "{colors.accent-light}"
    textColor: "{colors.on-accent-light}"
  button-primary-dark:
    backgroundColor: "{colors.accent-dark}"
    textColor: "{colors.on-accent-dark}"
  action-bordered-light:
    textColor: "{colors.accent-light}"
  action-bordered-dark:
    textColor: "{colors.accent-dark}"
  numeric-field:
    typography: "{typography.numeric}"
  completion-marker-light:
    backgroundColor: "{colors.accent-light}"
    textColor: "{colors.on-accent-light}"
  completion-marker-dark:
    backgroundColor: "{colors.accent-dark}"
    textColor: "{colors.on-accent-dark}"
  incomplete-marker-light:
    backgroundColor: "{colors.track-light}"
  incomplete-marker-dark:
    backgroundColor: "{colors.track-dark}"
---

<!-- markdownlint-disable MD025 MD026 MD036 -->

# Design System: rook

## Overview

**Creative North Star: "Route markers"**

rook is a native iPhone Operate interface for recording sets between efforts. Route markers makes completed work and the next editable set easy to find through adaptive navy/slate surfaces, the brand-blue interaction tint, and clear completion marks.

Native SF typography, Dynamic Type, lists, controls, and navigation carry the interface. Brand expression stays in adaptive roles and meaningful markers; decorative motivation, rings, and dense dashboard chrome do not belong in the active-workout surface.

**Key Characteristics:**

- Adaptive navy/slate surfaces with the brand-blue interaction tint.
- System SF text styles, tabular training values, and generous touch targets.
- Native list hierarchy and explicit incomplete/completed set markers.

This documents the built SwiftUI implementation, not a proposed redesign. The native source files listed under Components are the implementation authority.

## Colors

The palette pairs cool adaptive surfaces with a brand-blue interaction role, the app icon's colour (ADR 0014); light and dark are role variants, not a generated color ramp.

Frontmatter percentages preserve the UIColor RGB fractions in `apple/Rook/Theme.swift` exactly: each channel is multiplied by 100, alpha remains opaque, and UIColor.white maps to full RGB channels. The suffix selects the native appearance variant. These are serialized descriptions of the native colors, not a stylesheet to replace adaptive UIColor providers.

### Primary

- **Brand-blue interaction — `accent-light` / `accent-dark`:** Flexoki blue-600 `#205EA6` in light and blue-200 `#92BFDB` in dark, as in the app icon. White on blue-600 is 6.5 : 1 and dark text on blue-200 8.6 : 1. Used for global tint, prominent actions, rest actions, exercise progress, completed markers, and separate Progress chart marks.
- **On blue — `on-accent-light` / `on-accent-dark`:** foreground for `rookPrimary()` and completed-set controls. Keep it paired with the matching appearance's accent.

### Neutral

- **Navy/slate canvas — `canvas-light` / `canvas-dark`:** root, list background with hidden default scroll background, and privacy cover.
- **Raised list surface — `surface-light` / `surface-dark`:** routine, workout, history, and form rows. Transparent narrative rows expose the canvas.
- **Secondary slate text — `secondary-light` / `secondary-dark`:** elapsed/count metadata, previous values, explanations, the active-workout exercise titles and footer, and the section headers and footers of the workout detail and history editor. These explicitly use `RookColor.secondary`: the system's default header and footer gray measures about 3.3:1 on the canvas, below 4.5:1 (accessibility audit, 2026-12-11).
- **Incomplete track — `track-light` / `track-dark`:** incomplete completion-button tint, and the bar and collar of the drawn plate sleeve. It is not an extracted specification for the system ProgressView track.

### Warning

- **Unreachable load — `warning-light` / `warning-dark`:** burnt orange `#9A3412` in light and peach `#F6B98A` in dark, about 8.5 : 1 on the surface in both. Used only for a plate load the bar and plates can't make: the row's "Can't make 141 · try 140 or 142.5" line and the calculator's flag, whose row background is the warning at 12% over the surface. Never for errors, destructive actions, or decoration.
- **System primary and status:** ordinary primary text and incomplete-marker foreground remain SwiftUI `Color.primary`; native destructive roles and the chart's `.red` error text remain system-managed. No fixed RGB substitute is defined.

**The Native Foreground Rule.** Keep primary text system-managed and pair each adaptive accent with its matching on-accent foreground.

## Typography

The font-family serialization means Apple's native system SF family. It is not a shipped web font stack. Typography keys describe SwiftUI semantic styles, not a fixed-size type scale; the title weights reflect explicit `.bold()` in source.

- **Title:** `.title.bold()` for the active routine, rest clock, and privacy title; `.title2.bold()` for the routine empty-state invitation; `.title3.bold()` for routine names.
- **Headline:** exercise headings, set labels in the accessibility layout, resume labels, and history routine names.
- **Body:** normal text and numeric editing. The compact set index uses `.body.bold()`.
- **Subheadline:** elapsed/count metadata and history summaries.
- **Caption:** compact column labels and previous-set values.
- **Footnote:** quieter routine, history, and settings explanations.
- **Numeric:** `.monospacedDigit()` overlays the relevant semantic style for weights, repetitions, clocks, counts, and history values; it is tabular SF, not a separate monospace font.
- **Large Title and controls:** native navigation and SF Symbol display moments retain their system styles. Toolbar titles, buttons, and form controls are not assigned a new fixed font.

**The Dynamic Type Rule.** Use semantic SwiftUI text styles and let Dynamic Type change both text and layout instead of freezing a point-size scale.

## Layout

Native `List`, `Form`, `Section`, `TabView`, and `NavigationStack` define the structure. `rookList()` hides the default scroll-content background and applies the canvas and accent; section rows use the surface. Keep system safe areas, list insets, row sizing, and scrolling rather than introducing web containers or breakpoints.

Spacing tokens record actual explicit SwiftUI point measurements, not overrides for platform-default `.padding()` or implicit stack spacing. Section spacing organizes workout summaries and routine content; marker spacing separates per-exercise progress; row spacing organizes compact set rows; detail spacing separates routine/resume labels; tight spacing groups the rest label and clock. Privacy and introduction spacing belong to their corresponding source stacks, not a universal grid.

Explicit workout text-field and completion-control frames provide minimum 44 pt targets; rest and Add set actions also have minimum 44 pt height, and routine menus use minimum 44 pt width and height. Preserve those minima and native controls' own hit areas without treating them as fixed heights.

At accessibility Dynamic Type sizes, workout set rows become labeled vertical groups, previous values remain visible, and the compact column header disappears. `ViewThatFits` moves rest text and actions from a horizontal arrangement to a vertical one when needed. These are content/text-size adaptations, not device-width breakpoints.

## Elevation & Depth

Depth comes from canvas/surface contrast, native list grouping, and system presentations. The supplied sources define no custom shadow, elevation scale, blur, or animated transition. Bars, sheets, full-screen covers, and alerts retain platform geometry and motion; do not infer custom motion tokens from timer updates.

**The Platform Depth Rule.** Let native grouping and presentation establish depth instead of adding custom shadows or web-style glass.

## Shapes

SwiftUI owns button corners, rounded-border text fields, list rows, segmented pickers, steppers, menus, and alerts. There is no app-defined radius scale. Completion uses a filled circle and the SF Symbol `checkmark`; per-exercise completion uses native linear `ProgressView`. Keep these recognizable native forms rather than replacing them with decorative rings or bespoke control silhouettes.

## Components

### Primary button

`rookPrimary()` combines `.borderedProminent`, adaptive accent tint, and matching on-accent foreground. It appears on Create a routine, Start workout, and startup Try again. Start workout expands its label across the available row and is disabled while a workout is already active. Preserve native pressed, disabled, focus, and accessibility behavior; no app hover grammar exists.

### Bordered action

`.buttonStyle(.bordered)` carries secondary actions such as Add an example routine, Restore a backup, +30 sec, and Skip. Global/list tint supplies the adaptive accent; SwiftUI supplies the border, fill, radius, and state treatment. Do not derive a new background or border-color token from that system treatment.

### Numeric field

Workout weight/repetition fields use `.roundedBorder`, centered body text with tabular digits, decimal/number keyboards, and explicit contextual accessibility labels. The reps field is 58 pt wide with an em dash placeholder, so its placeholder never truncates. The Previous cell is one accessibility element as tall as the row, reading the previous value and any effort and note details. List-row actions (Add workout note, Add set, Add exercise) are an icon and a wrapping title, not a truncating `Label`. The native keyboard toolbar provides Done. Previous values come only from matching completed stored sets; absence displays an em dash. Accessibility rows expose weight units and repetition labels separately. Routine-editor numeric fields instead retain trailing-aligned native Form presentation.

### Native navigation and forms

Four native tabs—Routines, History, Progress, Settings—each contain a `NavigationStack` and SF Symbol tab item. The workout opens in a full-screen cover with an inline Workout title and Close/Finish toolbar actions; Close leaves it resumable. Routine editing and backup restore use sheets; detail and backup pages use inline titles. Keep system back/navigation gestures, native presentation motion, and existing dismissal guards, rather than introducing custom navigation chrome.

`RoutineEditor.swift` and `BackupsSettings.swift` retain native text/secure fields, steppers, pickers, toggles, file dialogs, and confirmation alerts. Busy state disables relevant controls. Destructive delete/discard/restore actions keep explicit native confirmation and truthful consequences.

### Route progress and completion

The active-workout summary shows elapsed time, completed/total sets, and one native progress indicator per exercise, with exercise/count accessibility labels. A set's completion mark is a 30 pt circle that scales with Dynamic Type up to 44 pt, inside an unchanged 44 pt hit target: incomplete is a plain track-tinted circle; complete fills accent with an on-accent checkmark sized to the circle. Labels and accessibility values identify the state without relying on color alone. Completion commits the set and starts rest (when Start rest automatically is on).

### Rest timer and pause

The rest block centers the `Rest` label and title-bold tabular clock between 44 pt bordered **−15** and **+15** buttons (VoiceOver: "Subtract/Add 15 seconds"), with a full-width bordered **Skip rest** below. At accessibility sizes the clock leads and the adjustments sit under it. With auto-start off, a full-width bordered **Start rest · 1:30** takes the same slot after a completed set. Each exercise's ··· menu opens with a **Rest timer** submenu (Off, 0:30 … 5:00, checkmark on the current value); the footer reads "Rest 1:30 · …". Pause is a plain `pause` symbol in the navigation bar beside Finish; while paused, the rest slot shows "Workout paused", the frozen active clock (title bold, tabular), and a prominent **Resume**. Pausing ends rest, so the two never show together; the summary's elapsed time excludes paused time.

The rest Live Activity (`apple/RookRestActivity`) uses the dark variants on the navy canvas: "rook · Rest" in secondary slate, a large-title tabular countdown in the dark accent with "Ends 9:42" trailing, and a native linear bar filling toward the deadline. The exercise name replaces "rook" only with the Lock Screen detail opt-in. Stale content reads "Rest finished · Ready for your next set" with a full bar. The Dynamic Island shows a `timer` symbol and countdown (compact), the countdown alone (minimal), and label, countdown, and bar (expanded). It has no buttons. Simulator captures do not replace physical-device Lock Screen verification (#36).

The inline active-workout chart is deferred.

### Progress and the exercise page

Progress (spec 006) is a native inset list: totals, then one row per exercise with its workout count and latest date. Each opens an exercise page with an inline title: a native **Chart** menu picker with full metric names (a plain name when a measure has one metric), a 220 pt Swift Charts chart, a footer naming Epley and what counts, Records, and Workouts. Bests are an accent line with circles, which are dropped above 60 points where they would merge; session and rep totals are accent bars. The value axis starts at zero, and axis text uses the secondary role. At accessibility sizes the chart is 300 pt tall, shows fewer values and only the first and last dates, and its axis text stops growing at the first accessibility size so labels never collide; every value is also in Workouts at full size. Workout rows show the date, the charted value (or "No estimate"), and the workout's name and sets as entered. VoiceOver reads a factual summary, then each point. In History detail, an exercise's section header is an accent link with a chevron and a 44 pt target. History, empty states, and charts use stored completed work, not fabricated history.

### Set markers, effort, and notes

In the active workout the set number is a menu: one tap opens the native choices for set type (Warm-up, Working, Drop set, Failure), effort when the Effort setting is RPE or RIR (or a value was already recorded), and the set note. Working sets keep their ordinal among working sets; other kinds show W, D, or F in the accent color, with the kind spelled out for VoiceOver and at accessibility sizes. Effort and a "Note" marker sit under the previous value in caption secondary text. Workout and exercise notes open the same sheet editor, which shows a character count against the Rust limit; exercise notes use a 44 pt header button and appear as a footnote row when present. History shows kind, effort, and notes under each completed set.

Set rows are tailored to the exercise's measure, keeping the Set and Previous columns and the completion mark: weight × reps shows unit and Reps; bodyweight reps shows a ± toggle for added or assisted load beside the load field; reps only shows one Reps field; duration shows optional +load and a Time field (m:ss); distance shows optional +load and a distance field with a unit menu (m, km, mi, yd); distance × time shows distance and Time. Column headers name the unit when it is fixed. Previous values and History read back in the entered units.

### Plate line and calculator

Barbell and Smith machine weight × reps rows (spec 003) carry a plate line under the row, aligned with the Previous column and inside a 44 pt hit target: a drawn sleeve (collar, then plates heaviest first, sized relative to the inventory's heaviest plate, 18 pt high scaled with Dynamic Type) and the per-side numerals ("25 · 25 · 10"), with a trailing chevron. It uses the accent on sets not yet completed and secondary slate on completed sets; an unreachable load swaps the sleeve for an `exclamationmark.triangle` and the warning color. A row with no weight shows a sample sleeve and "Plates". At accessibility sizes the line sits under the weight field with the sleeve above the numerals, so lists wrap whole. VoiceOver reads one label ("Plates per side: 25, 25, 10 kilograms") with the hint "Opens the plate calculator".

The calculator is a full-height sheet with Done only (it holds nothing to discard): a large-title tabular target field with its unit, a native menu picker for the bar (remembered per exercise), and either a full-width labelled sleeve with Per side and Loaded totals, or the warning flag with Nearest loads and bordered "Use this weight" buttons. Settings › Plates and bars is a native form with a kg/lb segmented control, plate counts as steppers, and a bars list edited in a sheet. Section headers and footers use `RookColor.secondary`.

### Building a workout live

Routines offers **Start empty workout** as a native list row with a plus-circle symbol and a footer, below the first-run invitation or above Your routines; it is disabled while a workout is active. An empty workout shows its time-of-day title, `0 / 0 sets`, and one surface row that invites the first exercise with a full-width `rookPrimary()` **Add exercise**; once exercises exist, Add exercise becomes a plain 44 pt row after the last exercise. Both open the existing exercise picker.

Each exercise header keeps its 44 pt note button and adds a 44 pt ellipsis menu: Move up, Move down (disabled at the ends), and a destructive Remove exercise that always confirms with a native alert naming the consequence. At accessibility sizes the header actions move below the title. Sets reorder by dragging and through Move up/Move down in the set-number menu, which VoiceOver can reach. No new metaphor, ring, or chrome is introduced: positions, numbering, and Previous values simply recompute.

Finishing a workout started empty offers **Save as a routine?** once the workout cover has closed: a native sheet with the name field (prefilled with the workout title), the exercises and set counts it will use, inline errors, Not now, and Save. History detail offers the same sheet from a toolbar button for any finished workout. A native alert confirms the saved routine; the history record is unchanged.

### Exercise management and usage markers

Settings › Exercises is a native inset list with a persistent search field: a Yours section, an Archived section with per-row Restore, and a read-only Library row. Edit/Done and New sit in the navigation bar. In Edit mode rows show native selection circles, the tab bar hides, and a bottom toolbar carries only Archive and Merge N…; rows carry no per-row buttons. Exercise editing, merging, and the exercise picker are sheets; merge previews what moves, recommends a backup first, and confirms with a destructive native dialog whose copy names no exercises. Archive keeps the accent tint because it is reversible.

**Usage markers** end each exercise row: three circles that fill with the accent at 1, 5, and 10 logged sessions (track tint otherwise), followed by the tabular session count in footnote secondary text. The circles are 7 pt scaled with Dynamic Type relative to footnote, and the group reads as one accessibility label ("N logged sessions"). At accessibility text sizes the markers move below the name and summary. A session counts only when the exercise has a completed set other than a warm-up in a finished workout.

### Routine folders and Organize

Without folders, Routines keeps its single "Your routines" section; Organize sits at the leading edge of the navigation bar, opposite New routine, once any routine or folder exists. With folders, each folder is a section whose header is a plain button: the name in `.headline` `Color.primary`, its routine count in caption secondary text, and an accent chevron (down when expanded, right when collapsed), read by VoiceOver as one header button with an Expanded or Collapsed value. "No folder" comes last. Routine cards are unchanged, and their ••• menu adds Duplicate and a Move to folder submenu with the current folder checked and New folder….

Organize is a sheet with New folder and Done in its bar and one always-editing native list: folder headings in `.headline` on the canvas, routines on the surface, each row with a ••• menu (Move up, Move down, and Move to folder or Rename and Delete folder) and the system reorder handle. Every row, "No folder" included, keeps its handle, because SwiftUI refuses drops just above a row that can't move. Folder names use a small form sheet whose inline error keeps the typed text; deleting a folder uses a native alert with Keep routines, a destructive Delete N routines, and Cancel.

### Source authority and evidence

- `apple/Rook/Theme.swift`: adaptive role definitions; list, prominent-action, privacy-cover, and alert-host modifiers.
- `apple/Rook/WorkoutView.swift`: workout hierarchy, explicit secondary footer, accessibility reflow, rest controls, numeric fields, progress and completion states.
- `apple/Rook/PlateCalculator.swift` and `apple/Rook/PlateInventory.swift`: plate line, drawn sleeve, calculator sheet, and Plates and bars.
- `apple/Rook/RookApp.swift`: application tint, native tab/stack/presentation hierarchy, routine and empty-state patterns.
- `apple/Rook/RoutineEditor.swift`: native routine form, numeric presentation, steppers, save/error states.
- `apple/Rook/HistoryProgress.swift`: stored-record lists/details, the Progress exercise list, honest empty states.
- `apple/Rook/ExerciseProgress.swift` and `apple/Rook/Records.swift`: the exercise page, its chart and spoken description, records, and workouts.
- `apple/Rook/BackupsSettings.swift`: settings form, backup secure fields, native file presentation, busy and destructive confirmation states.
- `apple/Rook/ExerciseManager.swift` and `apple/Rook/ExercisePicker.swift`: Exercises list and Edit mode, usage markers, exercise editor, merge sheet, and the searchable picker with create, edit, and archive. Simulator captures are in `.impeccable/review/exercises/`.

Provided native captures are `.impeccable/review/phone-light.png`, `phone-dark.png`, `phone-large.png`, and `phone-empty.png`, identified as iPhone 16 Pro / iOS 18.2; large is dark accessibility XXXL. This documentation pass did not run the app or inspect/review those captures. The supplied finish verdict `disposition: ship` resolves only the footer contrast fix, reported at light 5.63:1 / dark 9.52:1; it does not establish security, physical-hardware, or VoiceOver verification.

Sidecar HTML/CSS is a panel-only illustrative adapter, not shipped web components, native geometry specifications, or a substitute for simulator evidence. Adapter layout maps source point measurements to CSS pixels for legibility only; browser controls and semantic foregrounds stand in for native controls and dynamic primary text. The native source remains authoritative, including SF Symbols and all system-managed states.

## Do's and Don'ts

### Do:

- Do preserve Route markers, adaptive navy/slate surfaces, the brand-blue interaction tint, and explicit completion states.
- Do keep system primary text, SF text styles, Dynamic Type, and native control geometry.
- Do preserve explicit minimum 44 pt workout targets and accessibility-size vertical set rows.
- Do retain the explicit secondary-text role on the active-workout exercise footer.
- Do use stored completed sets for previous values, history, and separate Progress.
- Do keep native navigation, presentation motion, and destructive confirmations.

### Don't:

- Don't introduce a new metaphor, decorative rings, or dense dashboard chrome into the active-workout surface.
- Don't turn system controls into fixed-size web components or invent app radii, shadows, breakpoints, or hover behavior.
- Don't add the deferred inline workout chart or fabricate previous values or workout history.
- Don't treat illustrative panel previews as shipped UI or simulator evidence.
- Don't extend the footer-only ship disposition into security, hardware, or VoiceOver assurance, trademark clearance, or delivered HealthKit/Watch support.
