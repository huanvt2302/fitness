# Design System

How the interface looks and which parts to use. The values live in [`app.css`](../apps/mobile/src/app.css); this page says when to use them. Why it looks like this is in the [plan of F23](../specs/022-ui-redesign/plan.md).

## Rules

1. A screen never names a color, a shadow or a size of a corner. It uses a token or a component.
2. One charcoal button in a group of actions. The others are gray, or only text.
3. One card with the mint gradient (`glow`) on a screen: the thing that is going on now, or the most important number.
4. The number is large, its name is small and gray.
5. Everything that can be tapped is at least 48 dp high.
6. A new pair of colors goes into `contrast.test.ts` first.
7. Columns are measured in letters (`minmax(min(100%, 9.5rem), 1fr)`), so that large text makes one column.

## Tokens

| Token | Use |
|---|---|
| `ground`, `surface`, `soft` | Behind everything; cards and bars; second buttons and quiet boxes |
| `ink`, `muted` | Text; less important text |
| `line`, `control` | Lines inside a card; edges of fields, which must be seen |
| `primary`, `on-primary` | Main button, chosen tab |
| `accent`, `accent-soft`, `accent-ink` | Progress and switches; chosen rows and icon tiles; links and icons |
| `bar` | Earlier values of a chart |
| `--streak-0` to `--streak-5` | Behind the companion, by the weeks in a row. The widget has the same colors. No text lies on them in the app |
| `danger…` | Errors and deleting |
| `rounded-card` 24 px, `rounded-tile` 20 px, `rounded-control` 16 px | Cards; inner boxes; fields. Buttons are pills |
| `shadow-card`, `shadow-float` | Cards; what floats: navigation, notices, sheet |

The blur of `shadow-card` stays below 12 px. With 16 px and more, WebView 145 on the emulator kept old parts of the picture on the screen.

## Utilities

`card` is the white surface, and inside another card a gray one without shadow. `glow` is the mint card. `press` lets a control give way when touched. `metric` is the largest number.

## Components

| Component | Use |
|---|---|
| `Screen`, `Section` | Every screen: heading, back, actions, distances |
| `Bento` with `Tile` | A grid of things to open. `main` makes the one wide charcoal tile |
| `Metric` | A number with its name, inside `dl` |
| `Ring` | Progress of a goal. Decoration only: the value stands beside it in words |
| `LinkRows`, `IconTile` | A list of ways to go on |
| `Button`, `IconButton`, `Tabs`, `Switch`, `Choices`, `Field`, `Select` | Input |
| `Cards` | Large choices with a picture, one or several. Real inputs, so TalkBack and a keyboard work. `BodyMap` draws the muscles; the same choices stand below it |
| `ExerciseMotion`, `ExerciseThumb` | Start and end of a built-in exercise. The motion can be paused, and without animations both stand side by side. Pictures lie on white, also in the dark theme |
| `QuestionDialog` | The sheet for questions, menus and a choice between values (`chosen`), opened through the router |
| `Field` with `bare` | Words on a card that belongs to them: a post, a comment |
| `DragHandle` | Three lines in front of an item (`li` with `draggable`) that change its place. A tap opens "up" and "down" |
| `Chips` | Several short answers of which any number can be chosen, as pills |
| `Button` with `size` | `normal` 48 px, `large` 56 px, `huge` 80 px. `huge` only for the one step of a guided workout |
| `Guided`, `Rest` | The full-screen workout. What is used during training stays at the bottom edge, "Finish workout" lies below it. `limitedText` keeps very large words inside their place when the phone enlarges text |
| `Empty`, `ErrorBox`, `NoticeBar`, `Loaded` | States |

## Motion

120 ms for a press, 220 ms for a new screen, 260 ms from the side for the next of several steps, 280 ms for the sheet. The rule in `app.css` and `moves()` in `lib/motion.ts` switch everything off when animations are removed in Android. The app reads this setting when it starts.
