# Device protocol: accessibility and Android versions

For a person with a phone. An emulator does not replace TalkBack with a finger, a real battery or a phone maker's changes. Runs outdoors have their own [protocol](../013-running-tracker/field-protocol.md). **Nothing here has been run yet.**

**Privacy**: use an account made for tests. Write down only numbers and remarks, no screenshots with real people, places or health values.

## TalkBack

Settings, Accessibility, TalkBack on. Screen off or covered. Once in English and once in Vietnamese, with the voice in the same language.

| # | Journey | Good when |
|---|---|---|
| A1 | Sign in, make a profile | The fields say their name and their error |
| A2 | Plan a workout with a reminder, then open the reminder | Day and time are understood. The buttons of the notification say what they do |
| A3 | Gym workout with 3 sets, change a set, finish | After "Done" one knows that the set was saved, and the rest time is announced once, not each second |
| A4 | Start, pause and finish a run | State and distance can be asked for at any time |
| A5 | Read the week, a goal and a chart | The numbers of the chart are read as text |
| A6 | Write a post for close friends | The audience is read before sending |
| A7 | Block a person and undo it | Nothing happens by moving the focus alone |
| A8 | Save a file, restore it, and reach the last question of "Delete account", then cancel | Warnings are read before the button |

For each: finished without help, finished with help, or not finished; and where it got stuck.

## Text and display

Largest text and largest display size in Android's settings, light and dark. Go through every screen once. Good when nothing is cut off, nothing overlaps, no scrolling sideways, and every button can be reached, also with the keyboard open.

## Android versions

One row for each phone. Enter it afterwards in `docs/DEVICE_COMPATIBILITY.md`, and only what was really tried.

| # | Do | Android |
|---|---|---|
| V1 | Install, start, sign in | all |
| V2 | Note the version of Android System WebView. If it is below 111, the text about updating appears; update it and start again | 9 to 13 |
| V3 | A reminder in 10 minutes with the screen off. Another one after a restart | all |
| V4 | Choose a picture, take a picture, post it | all |
| V5 | Save a file, delete all records, restore | all |
| V6 | Refuse and then allow notifications | 13 and later |
| V7 | Health Connect: before Android 14 install the app from Google Play first, then connect and import | 9 to 13, 14 and later |
| V8 | A run of 10 minutes with the screen off | all |
| V9 | Three button navigation and gestures, screen turned, app switched, a call during a workout | all |

At least one phone each with Android 9 or 10, with 12 or 13, and with 14 or later is wanted before the store names these versions. If there is none below 14, the owner decides whether the first beta begins at Android 14.

## Start and battery

1. Cold start on the phone: `scripts/measure-app.sh --phone`, three times.
2. Overnight, 8 hours, no open activity, one reminder in the morning. Note the percentage in the evening and in the morning, once with and once without the app installed. Good when the difference is at most 1%, which is within what a phone varies by itself.

## Results

| Phone | Android | WebView | Build | Date | Results |
|---|---|---|---|---|---|
| | | | | | not run |
