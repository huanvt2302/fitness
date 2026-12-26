# Phase 8: AI coaching, shared design

On 2026-12-26 the owner asked: "Phần tập luyện hãy thêm mục AI coaching. AI sẽ cho user nhập số kg và chiều cao, để AI có thể đưa ra được lịch tập luyện và theo sát từng buổi tập để kiểm tra. Bổ sung thêm phần admin để setup AI, có thể sử dụng của google, anthrobic, …". This replaces the decision "AI fitness assistant: not at all" of [Phase 7](phase-7-design.md). It is taken as approval to build and test on this computer. A deployment, an account with a provider, a key and any cost stay the owner's decision. The owner has not reviewed this text.

The specification is in [021-ai-coaching](021-ai-coaching/spec.md). Where they differ, this file wins. [F25](024-personalization/plan.md) later moved the values to `personal_profile`, added target muscles and gave the coach a tab.

## Decisions

| # | Decision | Reason |
|---|---|---|
| C1 | The phone asks the FitnessCircle server, and the server asks the provider | The key must not be in the app, where anyone could read it. The owner can change the provider without a new app |
| C2 | The server supports Google (Gemini), Anthropic (Claude), OpenAI, and any service that speaks the OpenAI protocol at an HTTPS address | The owner asked for a choice. One adapter for each protocol, with the HTTP client that the API already has. No SDK is added |
| C3 | Model names are not in the code. The admin screen loads them from the provider | They change every few months |
| C4 | Replaced on 2026-12-26 by the [administration website](./023-admin-website/spec.md). Before: the administration is a screen in the app, shown only to administrators. An operator command on the server makes someone an administrator | No second website and no second sign-in. The app cannot make anyone an administrator |
| C5 | The key is encrypted (AES-256-GCM) with `AI_SECRET` from the server's environment. It is never sent back, only its last four characters are | A database backup alone does not reveal it |
| C6 | The key is used only with the provider and address it was entered for. Changing either one needs the key again | Otherwise a stolen administrator's phone could send the key to another address |
| C7 | The person agrees before anything is sent. The agreement names the service. Another service needs a new agreement, which the phone and the server both check | Constitution, principle IV |
| C8 | Sent for a plan: height, weight, goal, level, equipment, minutes, weekdays, language. Sent for a review: the same, plus exercises, targets, sets, minutes and the number of planned and done workouts in 28 days. The person can read the exact values before sending | Enough for useful advice |
| C9 | Never sent: name, username, email, ID, birth date, notes, titles, names of own exercises, routes, dates, and anything from Health Connect | Not needed. Notes and names could hold anything |
| C10 | The FitnessCircle server does not store what is sent or answered, and does not log it. It keeps the number of requests and tokens for each person and day, for 60 days | Needed for the daily limit and to show the owner the use |
| C11 | The AI chooses only from the 40 built-in exercises that fit the equipment. Rust corrects every number to fixed limits, on the server and again on the phone | An answer of a model is untrusted input |
| C12 | Nothing changes without a tap: neither the plan nor a target | The person decides |
| C13 | "Follow each workout": after a gym workout is finished, its page asks for a review by itself if the person switched this on. Otherwise a button does it | Asked for by the owner. The switch is a separate choice because it sends data without a tap each time |
| C14 | No review of runs and other activities in this version | The plan has gym workouts only, and routes must not leave the phone |
| C15 | No chat | Free text would send unexpected private data and needs protection against misuse. Can follow later |

## Rules (in `crates/domain/src/coach.rs`)

| # | Rule |
|---|---|
| K1 | Height 120 to 230 cm. Weight 30 to 300 kg. 1 to 6 different weekdays. 20 to 120 minutes |
| K2 | A plan has exactly one day for each chosen weekday, in the order of the week. Extra days are dropped. Too few days make the answer useless |
| K3 | A day keeps known exercises that fit the equipment, each once, at most 8. A day without an exercise makes the answer useless |
| K4 | Sets 1 to 6, repetitions 1 to 30, rest 30 to 300 seconds in steps of 15. A value outside goes to the nearest limit |
| K5 | A set counts as 45 seconds plus its rest. While a day is longer than 120% of the wanted time and has more than 3 exercises, its last exercise is dropped |
| K6 | A review can change only built-in exercises of that workout. A proposed weight is at most 5% or 2.5 kg above the heaviest set that was done, whichever is more, rounded down to 0.5 kg. Without a weight in the workout there is no proposed weight |
| K7 | Texts lose control characters and are cut: names 60, focus 120, reasons 200, points 240, summaries 800 characters. At most 4 points in each list |

A plan is saved in one step: the days of an earlier plan end today, their routines are archived, and each new day becomes a routine and a repeating gym workout for 4, 8 or 12 weeks.

## What the AI is told

The instructions are fixed text in the server. They demand: adults only, beginners start light, stop at pain, no medical advice, no diet, no comment about the person's body or weight, no shame for missed workouts, plain text in the chosen language, and the exact JSON form. The values follow as JSON. No text that a person typed is among them.

## Server

Migration `0006_ai.sql`: `admins`, `ai_settings` (one row) and `ai_usage`. All rows of a person disappear with the profile.

| Route | Who | What |
|---|---|---|
| `GET /ai` | Member | Whether it is on, the name of the service, requests left today, whether the caller is an administrator |
| `POST /ai/plan` | Member | A plan |
| `POST /ai/review` | Member | A review of one workout |
| `GET`, `PUT /admin/ai` | Administrator, else 404 | Settings without the key, and the use of today and of 30 days |
| `POST /admin/ai/models` | Administrator, else 404 | Models of the provider |
| `POST /admin/ai/test` | Administrator, else 404 | One small request with the saved settings |

Limits: 20 requests an hour for each person, 1 to 50 a day (10 at first), 4 at the same time for the whole server, 75 seconds for the provider, 1 MB for its answer. A request that the provider did not answer is not counted for the day. The day is the UTC day. Redirects are not followed. An address must be HTTPS with a public name, not an IP address.

Refusals have the field `ai`: `off`, `noSecret`, `noKey`, `keyRefused`, `modelUnknown`, `noCredit`, `busy`, `unreachable`, `slow`, `declined`, `badAnswer`, `dayLimit`, `serviceChanged`. Members see `off` instead of `noSecret` and `noKey`, and `unreachable` instead of `keyRefused`, `modelUnknown` and `noCredit`.

`AI_SECRET` is 32 random bytes in Base64. Without it the AI part is off and the rest works.

## Phone

Migration `0009_coach.sql`: `coach_consent`, `coach_profile`, `coach_plan`, `coach_days`, `coach_weights`, `coach_workouts`. "Delete all fitness records" empties all of them. The export holds everything but the agreement, which belongs to this phone.

| Screen | Content |
|---|---|
| Fitness → AI coach | Agreement, then the plan with the next weights, planned and done workouts in 28 days, and the last reviews |
| Coach → New plan | The form, what is sent, the proposed plan, start date, time and weeks |
| A finished gym workout | The review, what is sent, and "Use these targets" |
| Administration website, before in the app | Provider, address, key, model, daily limit, on or off, test, use |

Everything already saved can be read offline. Asking needs a connection.

## Costs and risks for the owner

- Requests are paid with the owner's key. The daily limit and a spending limit at the provider bound the cost.
- Google says in its [terms](https://ai.google.dev/gemini-api/terms) that content sent without a paid plan is used to improve its products and may be read by people (read on 2026-12-26). Height, weight and workouts are health data, so the admin screen advises a paid plan. The terms also forbid use for people under 18, which fits the rule of this app.
- The privacy policy, the declarations for Google Play and the contract with the provider must name this transfer before other people use it. That needs the owner and a lawyer.
- The advice can be wrong. The limits of K1 to K7 bound the numbers, not the quality.
