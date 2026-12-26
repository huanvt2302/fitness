# Implementation Plan: UI Redesign

**Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

Svelte 5, TypeScript and Tailwind CSS 4 as before. Work goes from tokens to components to screens, so that the app runs after each step.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Only presentation changes |
| II Android only | Pass | |
| III Limited Kotlin | Pass | No Kotlin. Only color resources |
| IV Privacy-first, VI Social authorization | Pass | No data, no text about privacy and no choice changes |
| V Offline-first | Pass | No font or picture is loaded |
| VII Testable logic | Pass | The value of the ring is a pure function of the goal |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | |
| X Approval first | Exception | The owner asked for all three steps at once. The design is not reviewed |

## Identity

The name gives the motif: a **lap that closes a circle**. The open ring of the logo returns as the ring of the weekly goal and in the welcome screen. Mint means movement and progress; charcoal means "do this now". There is one charcoal button in a place, and never two rings on a screen.

## Tokens

| Role | Light | Dark | Use |
|---|---|---|---|
| `ground` | light gray | near black | Behind everything |
| `surface` | white | dark gray | Cards, sheet, navigation |
| `soft` | gray | gray | Second buttons, segmented control |
| `primary` / `on-primary` | charcoal / white | near white / charcoal | Main button, chosen tab |
| `accent`, `accent-soft`, `accent-ink` | teal, mint, dark teal | lighter | Progress, chosen values, icons |
| `glow-from`, `glow-to` | mint gradient | dark teal gradient | The one highlighted card of a screen |

Radius: card 24 px, tile 20 px, control 16 px, buttons and navigation fully round. Shadows: `card` and `float`. Motion: 120 ms for a press, 220 ms for a screen, 280 ms for a sheet, one curve.

Text is the system's Roboto. It covers Vietnamese, needs no download and follows the text size of the phone. Numbers use figures of equal width.

## Components

| New | Purpose |
|---|---|
| `Bento.svelte` | Grid whose columns are measured in letters: two columns, one with large text |
| `Tile.svelte` | Cell of the grid that opens something |
| `Metric.svelte` | A large number with its name |
| `Ring.svelte` | Progress of a goal. Decoration beside the same value in words |
| utilities `card`, `glow`, `press`, `metric` | The same surface everywhere |

Changed: every file in `lib/components`. `QuestionDialog` becomes the sheet.

## Risks

| Risk | Response |
|---|---|
| Soft colors are hard to read | The contrast test covers all new pairs. Fields keep an edge |
| A floating bar hides content or taps | It stays in the flow of the page, and the space beside it lets taps through |
| A sheet that is closing still answers | Svelte makes it inert as soon as it closes |
| Tests hang on animations | jsdom has none; a stand-in ends them at once |
