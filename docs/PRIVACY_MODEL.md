# Privacy Model

Status: describes what is built. AI coaching (Phase 8) is on the server since 2026-12-26 and sends nothing until an administrator enters a key and a person agrees. The model needs legal review before a public beta.

## Where data lives

| Data | Class | Phone | Server | Can be shared |
|---|---|---|---|---|
| Heart rate, imported health records | Sensitive | Yes | Never | No |
| Steps per day | Sensitive | Yes | Never | No |
| Route points | Sensitive | Yes | Never | No |
| Workouts, sets, notes, goals, habits, plans | Personal | Yes | Never, apart from the next two rows | No |
| Photo and trained muscles of a quick log ([F32](../specs/030-guided-workout/spec.md)) | Personal | Yes, without location or other metadata, until the workout is deleted. A saved file contains them | Never | No |
| Number shared in a challenge | Sensitive | Counted from one's own records, without imported ones | One whole number, after the person has seen and confirmed it. Deleted when taken back and 30 days after the challenge | Members of the group |
| Sex, only to choose the pictures of the exercises ([F28](../specs/026-everyone-and-simpler/spec.md)) | Sensitive | Yes | Never | No |
| Age, height, weight, experience, goals, target muscles, favorite activities, equipment, days, time and reminder ([F25](../specs/024-personalization/spec.md)) | Sensitive | Yes, with the year of birth instead of the age | Never, except the next row | No |
| Animal of the companion, with the range of the BMI ([F26](../specs/025-companion/spec.md)) | Sensitive | Yes | Never | No |
| Height, weight, goal, target muscles, one gym workout at a time, for the AI coach | Sensitive | Yes | Passed on to the AI service after an agreement. Not stored and not logged. Only the number of requests and tokens for each person and day, for 60 days | With the AI service that the screen names. See [AI coach](#ai-coach) |
| Groups, challenges, events and answers | Personal | Copy for reading without a connection | Yes | Members of the group |
| Notifications inside the app | Personal | No | Who, what kind and when, without text. 90 days | No |
| Problems of the app | Operational | At most 20, for 30 days, without messages, names or values | Never | Only if the person copies the text |
| Photos and captions | Personal | Draft, unsent post and saved copy. Copies of others for 7 days at most without the server | Yes, without location or other metadata | Yes, with the post's audience |
| Profile and relationships | Personal | Cache. Pictures of others for 7 days at most without the server | Yes | Profile basics only |
| Google account details: email address, name, picture address | Personal | Not kept | Only in the self-run sign-in service, as Google's identity token gives them. The API does not store them. FitnessCircle uses neither the name nor the picture address, but access tokens contain them | No |
| Sign-ins: IP address and device information of each session | Personal | Not kept | Only in the self-run sign-in service, until the session or the account is deleted | No |
| Birth date | Personal | Checked at sign-up, not kept | Never. Only a confirmation of adulthood | No |
| Reports | Sensitive | Not kept | Yes | Only with the operator |

"Never" is enforced by design: the API has no field for these values and refuses requests with unknown fields, and the client crate has no type for sending them. There are two exceptions: the number in a challenge, and the two requests of the AI coach. A test sends a heart rate and is refused, and the access matrix searches every answer for such field names.

## Signing in with Google

- Google learns that a person signs in to FitnessCircle and when. FitnessCircle receives an identity token and asks for nothing else from the Google account.
- The username and display name are typed by the person and are not taken from Google.
- FitnessCircle sends no email.
- The sign-in screen and the terms say what is stored.

## Sharing an activity summary

**Not built.** These are the rules for it:

1. The user chooses to add a summary to a post. Nothing is preselected.
2. They select each value: type, date, duration, distance, average pace. Heart rate, steps, notes, route, start time and source app are not offered.
3. The preview shows exactly what the audience will see, and who the audience is.
4. Publishing records the time of consent.
5. The summary is a copy. Later changes to the activity do not change it, and it can be removed without deleting the post.

## Health Connect

- The app explains each data type before Android's permission screen, and asks when the user turns on that function.
- It asks only for types it reads: exercise, distance, heart rate and steps.
- Read access only. The MVP writes nothing to Health Connect.
- Exercise routes from other apps are not read in the MVP.
- Background and older-than-30-days access are not requested in the MVP.
- Disconnecting stops imports and asks whether to keep or delete records already imported.
- Health data is not used for advertising, profiling, analytics or AI. The coach never receives an imported record.

## AI coach

Built at the owner's request of 2026-12-26 ([design](../specs/phase-8-design.md)). It is the only function that sends measured fitness values of a person to another company, so these rules hold:

1. Nothing is sent before the person has agreed, for one named service. After a change of the service the phone asks again, and the server refuses requests that name the old one.
2. For a plan: height, weight, goal, experience, equipment, minutes, days, target muscles and the language. For a review: these values without the target muscles, one gym workout with its sets, the sets of the time before, and how many gym workouts were planned and done in 28 days. The page of the workout shows every value.
3. Never sent: name, account, email, age, notes, titles, names of own exercises, runs, routes, heart rate, steps and records from Health Connect. The service sees the address of the server, not of the phone.
4. A review is asked for with a tap, or after each gym workout if the person chose that separately.
5. The FitnessCircle server passes values and answers on and keeps neither. What the service does with them follows its own terms. Google uses content sent without a paid plan to improve its products, and people may read it, so the administration advises a paid plan.
6. "Stop sending" works at once. Plan and reviews stay on the phone, are part of a saved file, and go with "Delete all fitness records".

Height and weight are health data in many countries. A lawyer must check this transfer before anyone but the owner uses it.

## Location

- Precise location is requested when the user first starts a run, and used only until that run finishes.
- Background location permission is not requested. The recording service starts while the app is visible.
- The page inside the app cannot ask for the location. Only the recording service reads it.
- On a locked screen the notification of a run shows only that a run is being recorded. If the person lets Android show all notification content there, time and distance are visible too.
- A route is drawn without a map, so no location reaches a map provider. The first view leaves out 200 m around start and end. The route of a run can be deleted alone. There is no way to share it.

## Notifications

Reminders on the lock screen show a neutral text. There are no push messages. News from friends and groups appears only inside the app, and each entry is shown only while the person may still see what it is about. For a run, see [Location](#location).

## User controls

| Control | Effect |
|---|---|
| Save a file | A ZIP file with fitness records and, with a connection, profile, posts and other own content. Made on the phone, in a place that the person chooses. **Not encrypted**: everyone who has the file can read it, and the screen says so |
| Restore a file | Adds the fitness records of a file again. Nothing social is read back |
| Being found in search | Off leaves the person out of every search. Friends and invite codes still work |
| Default audience | Starts as "only me" and changes only the starting value of new posts. While the current value is not known, for example after a lost answer or while a change is being saved, a new post starts with "only me" |
| Edit a post or profile | Fewer people: always saved, also from a screen that is out of date. More people: saved only if nobody chose anything since the person looked, so an older request that arrives late cannot widen anything again. New words never replace newer words, and never stand in the way of a choice for fewer people |
| Sign out | Ends the session and deletes unsent posts, drafts and social copies on this phone. Fitness records stay |
| Stop sending to the AI coach | Nothing more is sent. What the AI service has received cannot be recalled |
| Disconnect Health Connect | Stops reading, and keeps or deletes what was imported |
| Delete the route of a run | Time, distance and kilometres stay |
| Delete all fitness records | Everything recorded on this phone. Health Connect is disconnected, otherwise it would bring 30 days back. Account, posts and settings stay |
| Leave a group | Own photos there become "Only me". Own numbers, answers, challenges and events there are deleted |
| Home screen widget | Shows the animal and the weeks in a row until this is turned off, and the week and the next workout only after they are turned on. After signing out it shows nothing personal |
| Delete a post | Leaves feeds at once. A job erases files, caption, comments and reactions, at the latest within 30 days |
| Delete all content | Posts, comments and reactions leave at once and are erased in the same way. Profile, friends and fitness records stay. Posts waiting on a second phone may still be sent |
| Delete account | Gone for everyone at once. Files, content and the sign-in user are erased by jobs, the profile 24 hours later, all within 30 days. After the server accepts, the local database with all workouts and health records on this phone is deleted and cannot be recovered. Records on other phones are not removed |
| Delete account from the web | A page for people who have uninstalled the app says how to ask by email. It is built, and appears once `CONTACT_EMAIL` is set on the server |

Both deletions of content and account are confirmed in words and then with a new Google sign-in. If the server's answer is lost, the phone keeps its records until it knows that the deletion was accepted.

Reports about abuse may be kept after account deletion for safety, without the reporter's identity and the details they wrote, and for one year after closing. The privacy policy must say so. Data in database backups remains until those backups expire. So that a restored backup does not bring deleted data back, the server keeps a list of accepted deletions with ID, kind and time only. It covers accounts, contents, posts and comments. A post or comment that the operator removed is erased after 14 days.

## What removing access cannot do

Removing a friend, blocking, narrowing an audience or deleting a post stops later views. It cannot recall screenshots, saved copies, or a picture link issued in the previous 60 seconds. The app says so in its settings. Without a connection, the phone still shows the feed page and pictures that it loaded before, because it cannot ask whether access has ended.

This ends after 7 days. Other people's posts, post pictures and profile pictures are then deleted from the phone, counted from the last time the server confirmed access to them. The person's own posts and pictures stay. Setting the clock of the phone back does not extend the time: the running time of the phone counts too, and after a step back of more than 5 minutes all copies of others are deleted at once. The rule is C16 of the [shared design](../specs/phase-1-design.md#changes-made-while-building).

## Known limits

- Copies of others are deleted by the app itself. If the app is not opened, expired copies stay in its private folder, where nobody can see them in the app, until it runs again.
- The time a phone is switched off is known only from its clock. If the clock is then set to about the time when the phone was switched off, that time is not counted.
- A person who signs in and does not finish the profile stays in the sign-in service until they delete the account from the new-profile screen.
- An account deleted on one phone leaves the fitness records on every other phone where it was used. That phone signs out at its next request, and the records can no longer be opened there: signing in again with the same Google account makes a new account with a new, empty file. Removing the app or clearing its storage removes them. The records on the phone where the account was deleted are deleted with it.
- After a backup of the server is restored, blocks, removed friends, narrowed audiences, reactions taken back and profile texts that the operator removed since that backup are lost. The list of deletions does not hold them, because it would have to name who blocked whom. See [PRODUCTION_SERVER.md](PRODUCTION_SERVER.md#restore-a-backup).
- The sign-in service keeps the email address in its audit table after a deletion unless it is set up as [PRODUCTION_SERVER.md](PRODUCTION_SERVER.md#sign-in-service) says.
- If the answer to an account deletion is lost and the session cannot be renewed any more, the records on that phone stay there. Nobody can open them, and removing the app removes them.

- A saved file can be read by everyone who has it.
- Members of a group see each other's names, also when they are not friends. Someone in a block can guess that the other person is in the group, because others may mention them.
- A group post cannot be recalled from a screenshot, as any post.

## Diagnostics

There is no third-party analytics or crash reporting, and nothing is sent. The app keeps a short list of its own problems on the phone, which the person can read, copy and delete.

## Test data

Tests use synthetic records and invented coordinates. Real personal records are not used, even the team's own.
