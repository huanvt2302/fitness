# Implementation Plan: Companion on the Home Screen

| Question | Decision | Why |
|---|---|---|
| Streak | Weeks, in `domain::companion`, beside the level | The constitution forbids required daily streaks and punishing rest. Two days a week are the rule that the level already has |
| On at first | Yes, as the owner asked. A switch turns it off | It says less than the other lines. Someone who knows the rules of the first animal could guess the range of the BMI, so it can be turned off |
| Setting | `widget_settings.show_companion`, migration 0013 | The other two lines are there |
| Pictures | The 21 pictures of F26 without their white background, 320 px, 0.35 MB, as Android drawables. The app uses the same at 480 px | A colored background shows around the animal. A small script on the development Mac did it, no service |
| Color | Six backgrounds in Android, the same values as tokens in `app.css` | A widget cannot read the style of the web view |
| Small sizes | Another layout below 190 dp width, fewer lines below 100 dp height, from the size that the home screen tells | Works from Android 9 on |

`personal_save` now renews the widget, because another height or weight can change the animal.

Constitution: I, III and IX pass. No new dependency, no new permission, no change of the server.
