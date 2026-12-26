# Google Play: prepared answers

For the owner. Nothing was entered or sent. The answers describe the app after Phase 8; compare them with the build that is uploaded. Google changes its forms, so read each question again. Sources were read on 2026-12-25. Where a question depends on Google's reading of its own rule, this is marked **Check**.

## Before release

| Topic | What it needs |
|---|---|
| Developer account | Made, paid and confirmed by the owner. FitnessCircle has none that is recorded here |
| Personal account made after 13 November 2023 | A closed test with at least 12 people who stay in it for 14 days without a break, before production can be asked for ([source](https://support.google.com/googleplay/android-developer/answer/14151465)) |
| File | App Bundle, target API 37, signed as in [release-signing.md](release-signing.md) |
| Address of the policy | `/api/v1/pages/privacy`, after a lawyer has approved the text. Also linked in Settings |
| Address for deletion | `/api/v1/pages/delete-account` |
| Access for Google's reviewers | The app needs a Google sign-in. Say that any Google account works, and that a new account must confirm to be an adult. **Check** if they ask for a test account; the owner makes it |
| Ads | No |
| Content rating | Social app with pictures and texts by users, shared with chosen friends. No public feed, no chat, no purchases |
| Target age | 18 and older |

## Data safety

"Collected" means sent from the phone to somebody. Data processed only on the phone need not be named ([source](https://support.google.com/googleplay/android-developer/answer/10787469)). Therefore workouts, positions, heart rate and steps are **not** collected. There are two exceptions: a number that a person shares in a challenge, and what a person sends to the AI coach after agreeing.

| Question | Answer |
|---|---|
| Does the app collect or share data of the required types? | Collects: yes. Shares: no, as long as the AI service only works on the owner's behalf; without such a contract the answer is yes. **Check**. Posts, and what is shared in a group, go to people whom the person chooses, which is an action by the person. Cloudflare works on the owner's behalf. **Check** |
| Is all of it encrypted on the way? | Yes, HTTPS only |
| Can people ask for deletion? | Yes, in the app and on the page |

| Google's type | Collected | Required | Purpose | What it is |
|---|---|---|---|---|
| Name | Yes | Yes | App functionality, account management | Display name; also the Google name, which the sign-in service receives |
| Email address | Yes | Yes | Account management | Google address in the sign-in service |
| User IDs | Yes | Yes | App functionality, account management | Username, account ID, Google's ID |
| Other personal info | Yes | No | App functionality | Text about oneself, friends, blocked people, groups |
| Photos | Yes | No | App functionality | Pictures of posts and profile |
| Other user-generated content | Yes | No | App functionality | Captions, comments, reactions, reports, group names, challenges, events, answers |
| Fitness info | Yes | No | App functionality | The kinds of activity a person likes, chosen for the profile. In a challenge the one number of workouts, active minutes or running distance that the person taps to share, counted without records from Health Connect. With the AI coach also one gym workout with its sets, and the plan |
| Health info | Yes | No | App functionality | Only with the AI coach: height and weight, passed on and not stored. Heart rate, steps and everything from Health Connect stay on the phone |
| Approximate or precise location | **No** | | | Stays on the phone. The sign-in service keeps an internet address, but no place is worked out from it. **Check** |
| Device or other IDs | **No** | | | No advertising ID or hardware number. The sign-in service keeps the text with which the app names itself |
| Crash logs, diagnostics | **No** | | | Written on the phone only |
| App activity, contacts, messages, calendar, files, audio, web history, financial info | **No** | | | The saved file is made on the phone and put where the person chooses |

None of it is processed only for a moment; the server stores it.

## Health apps declaration

Needed for every app, also in a closed test ([source](https://support.google.com/googleplay/android-developer/answer/14738291)).

- Category: **Activity and Fitness**. No other one. The app gives no medical advice, diagnosis or treatment.
- Store text: "FitnessCircle is not a medical device."

## Health Connect

Use case: **Fitness, wellness and coaching** ([source](https://support.google.com/googleplay/android-developer/answer/12991134)). Read only, no background, no history before 30 days, no routes.

| Permission | Reason |
|---|---|
| `READ_EXERCISE` | Shows workouts from a watch in the person's own list, and counts a workout recorded twice only once |
| `READ_DISTANCE` | Shows the distance of these workouts and adds it to the weekly total |
| `READ_HEART_RATE` | Shows the average heart rate of these workouts |
| `READ_STEPS` | Shows the steps of each day |

Common to all: the data stays on the phone, is never part of a number shared in a challenge, is not used for advertising, and can be deleted in the app. The app explains each type before Android asks.

## Precise location

Google's new declaration opens in December 2026 and is demanded from 27 January 2027 ([source](https://support.google.com/googleplay/android-developer/answer/17033915)).

- Function: recording a run (live tracking). It is a main function and must be named in the store text.
- Why not approximate: distance, pace and splits are measured in metres. An approximate position is wrong by far more than the length of a street.
- Why not Android's location button: its permission ends with the session. A run lasts for hours, with the screen off.
- Background location is not asked for. The recording begins while the app is visible, and a notification stays during the run.

## Foreground service, type location

The form wants a description, the effect of an interruption, a use case and a video ([source](https://support.google.com/googleplay/android-developer/answer/13392821)).

| Field | Text |
|---|---|
| Use case | Tracking of a run started by the person. Choose the closest preset at the time, or "Other" with this text. **Check** |
| Description | The person taps "Start run". The service records the position until they finish, also with the screen off, and shows time and distance in a notification with "Pause" and "Finish" |
| If it is delayed or interrupted | The part of the run in between is lost. Distance, pace and route become wrong and cannot be measured again |

**Video**, up to a minute, on a phone, with invented data and in a place that is not anybody's home:

1. Open FitnessCircle, tab Activity, "Start run".
2. Android's question about the location, allow it.
3. The run counts. Show the notification.
4. Turn the screen off and on; the run has gone on.
5. "Pause", "Finish" and the finished run with the ends of the route hidden.

The owner records and uploads it. The address of the video will be known to everyone who has the link.

## Notifications and alarms

Notifications are asked for at the first reminder, rest countdown or run. Exact alarms are not used, so there is no declaration.

## Content by users

| Rule | Where it is met |
|---|---|
| Terms accepted before posting | New profile, version saved on the server |
| Report posts, comments, people, group names, challenges and events | In the menu of each |
| Block people | In the profile and in Settings |
| Somebody acts on reports | Operator commands in [PRODUCTION_SERVER.md](../../docs/PRODUCTION_SERVER.md#handle-reports). **Open**: who, and how fast (D10) |

## Text for the store, proposal

> **English.** Plan and record your training: gym sets, runs with GPS, goals and habits. See workouts from your watch through Health Connect. Share photos with friends or small private groups you choose. Your fitness and health data stays on your phone, except a number that you share in a challenge. FitnessCircle is not a medical device.
>
> **Tiếng Việt.** Lập kế hoạch và ghi lại việc tập luyện: hiệp tập gym, buổi chạy có GPS, mục tiêu và thói quen. Xem buổi tập từ đồng hồ qua Health Connect. Chia sẻ ảnh với bạn bè hoặc nhóm riêng nhỏ do bạn chọn. Dữ liệu tập luyện và sức khỏe ở lại trên điện thoại của bạn, trừ con số bạn chia sẻ trong thử thách. FitnessCircle không phải thiết bị y tế.

Do not name a watch or phone that was not tested. Pictures for the store show invented people and no real place.
