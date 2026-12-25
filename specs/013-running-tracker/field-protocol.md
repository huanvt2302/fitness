# Field protocol: running tracker

For the owner. An emulator cannot show GPS quality, battery use or what a phone maker's battery manager does. Nothing here has been run yet.

**Privacy**: write down numbers only. No screenshots of a whole route, no addresses, no coordinates, no copy of the database.

**Prepare**

- An optimized build from `scripts/build-android.sh`. Note its commit, the phone, the Android version, and the date.
- Location on, battery saver off, precise location allowed. Leave the maker's battery settings as they are for the first try. Change them only as the app's battery help says, and note that you did.
- Airplane mode may stay on for all tests except F8. The app must work the same.

## Tests on each phone

| # | Do | Good when |
|---|---|---|
| F1 | On a 400 m running track, lane 1, run or walk 5 laps under open sky | Distance 1.94 to 2.06 km (3%). Two splits or one and a rest that add up to the total |
| F2 | Record 30 minutes outdoors with the screen off and the phone in a pocket | The notification stays, no interruption is reported, "Nothing was recorded" does not appear in the run |
| F3 | Like F2, but swipe the app away from the recent apps after 5 minutes | The same |
| F4 | Stand still for 5 minutes under open sky while recording | At most 20 m are added |
| F5 | Go through a tunnel, car park or large building for more than one minute | "GPS was missing" appears in the run, and the drawing has a hole there, no straight line |
| F6 | Pause from the notification, walk 200 m, resume from the notification, walk on | The 200 m are not in the distance or in the drawing |
| F7 | Restart the phone during a run, then unlock it | A notification says that the run was interrupted. The app offers to continue, save or discard. Nothing from before the restart is missing |
| F8 | Switch on battery saver during a run with the screen off for 10 minutes | Write down what happens. A stop is a known limit if the app shows the missing time |
| F9 | Follow the battery help for this phone | The menus exist and have these names. Write down the real names if not |
| F10 | Let the battery run empty during a run, charge, start the phone | Like F7. Once, on one phone, is enough |

## Battery

1. Charge to 100%, unplug, wait until the phone shows 90% or less.
2. Hour A: phone in a pocket outdoors, screen off, no run. Note the percentage before and after.
3. Hour B: the same conditions, recording a run. Note both percentages again.
4. With the phone connected to the Mac, for more detail: `adb shell dumpsys batterystats --reset` before hour B, and after it `adb shell dumpsys batterystats vn.fluxion.fitnesscircle`.

The cost of recording is B minus A.

| Result | What follows. A proposal, not a promise |
|---|---|
| Up to 8% an hour | Keep one position a second |
| More than 8% | Try 2 seconds (`INTERVAL_MS`), repeat hour B, F1 and F4. Keep it only if F1 still passes |
| Still more than 8% | Try batching for 10 seconds with the screen off. First check that this phone delivers positions at all |

## Values to adjust with these results

| Value | Where | Change it when |
|---|---|---|
| Accuracy limit 30 m | `RecorderLimits` | F1 fails and many points were refused (`rejected_points`) |
| Smallest step 3 m, or half the accuracy | `RecorderLimits` | F4 fails (raise), or F1 is short by more than 3% (lower) |
| Signal gap 30 s, lost time 60 s | `RecorderLimits` | F2 or F5 reports gaps that were none |
| Average over 30 s for the current pace | `recorder.rs` | The number jumps or lags too much to be useful |

## Results

Copy the table for each phone. Then add the phone to `docs/DEVICE_COMPATIBILITY.md`, "Verified" only if F1, F2, F3 and F7 are good.

Phone, Android, commit, date: not tested

| # | Result | Numbers and remarks |
|---|---|---|
| F1 to F10 | Not tested | |
| Battery, hour A and hour B | Not tested | |
