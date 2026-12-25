# Privacy Model

Status: proposed. It needs legal review before a public beta.

## Where data lives

| Data | Class | Phone | Server | Can be shared |
|---|---|---|---|---|
| Heart rate, imported health records | Sensitive | Yes | Never | No |
| Steps and daily totals | Sensitive | Yes | Never | No |
| Route points | Sensitive | Yes | Never | No. An endpoint-hidden route picture may be offered with F12 |
| Workouts, sets, notes, goals, plans | Personal | Yes | Never | Only as a summary |
| Activity summary | Sensitive | Draft | After consent | Yes, with the post's audience |
| Photos and captions | Personal | Draft and cache | Yes | Yes, with the post's audience |
| Profile and relationships | Personal | Cache | Yes | Profile basics only |
| Email and password | Personal | Not kept | Supabase Auth | No |

"Never" is enforced by design: the API has no field that accepts these values, and the client crate has no type for sending them. A test checks the API schema for forbidden field names.

## Sharing an activity summary

1. The user chooses to add a summary to a post. Nothing is preselected.
2. They select each value: type, date, duration, distance, average pace. Heart rate, steps, notes, route, start time and source app are not offered.
3. The preview shows exactly what the audience will see, and who the audience is.
4. Publishing records the time of consent.
5. The summary is a copy. Later changes to the activity do not change it, and it can be removed without deleting the post.

## Health Connect

- The app explains each data type before Android's permission screen, and asks when the user turns on that function.
- Read access only. The MVP writes nothing to Health Connect.
- Exercise routes from other apps are not read in the MVP.
- Background and older-than-30-days access are not requested in the MVP.
- Disconnecting stops imports and asks whether to keep or delete records already imported.
- Health data is not used for advertising, profiling, analytics or AI.

## Location

- Precise location is requested when the user first starts a run, and used only until that run finishes.
- Background location permission is not requested. The recording service starts while the app is visible.
- If route pictures are added, hiding the start and end is on by default. Distance hidden: 200 m at each end as a starting proposal, chosen in the F12 specification.

## Notifications

Reminders on the lock screen show a neutral text. Health values, captions and names of other people are not included in push messages; the app loads details after opening.

## User controls

| Control | Effect |
|---|---|
| Export | A file with profile, posts and local fitness data, created on the phone |
| Delete local health records | Removes imported records and, if chosen, all activity history on this phone |
| Delete a post | Leaves feeds at once; stored files erased within 30 days |
| Delete account | Sign-in disabled at once; server data erased within 30 days; local database removed |
| Delete account from the web | A page is required by Google Play for people who have uninstalled the app |

Reports about abuse may be kept after account deletion for safety, without the reporter's identity. The privacy policy must say so. Data in database backups remains until those backups expire.

## Diagnostics

The MVP includes no third-party analytics or crash reporting. If crash reporting is wanted, it needs a decision, consent text and a filter for sensitive values.

## Test data

Tests use synthetic records and invented coordinates. Real personal records are not used, even the team's own.
