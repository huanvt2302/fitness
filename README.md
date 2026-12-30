# FitnessCircle

A private Android app for planning and recording physical activity, with optional photo sharing between close friends. Rust first, built with Tauri 2, Svelte 5 and Axum.

**Status: all planned phases are built, and nothing is released.** The production server runs the API of Phases 1 to 8: sign-in with Google, profiles, friends, private photos, the feed and groups. The phone keeps records, gym workouts, plan, reminders, goals, Health Connect, GPS runs, a saved file, a widget and a year recap. Phase 8 adds an AI coach with its administration, which waits for a key of an AI service, and Phase 9 a new look. Phases 2 to 8 were tried on an emulator with invented data, not on a real phone. The automated tests pass locally. On 2026-12-25 the owner signed in with a real Google account on one phone and reached the new-profile screen. Everything after that is untested on real phones, including photo upload over the internet and two people on two phones. Attaching an activity summary to a photo is not built. Repository: `fluxion-prod/fitness`.

| Read | For |
|---|---|
| [Constitution](.specify/memory/constitution.md) | Rules every change follows |
| [Product requirements](docs/PRODUCT_REQUIREMENTS.md) and [feature catalog](docs/FEATURE_CATALOG.md) | What is being built |
| [Roadmap](docs/ROADMAP.md) | Phases, effort, risks and open decisions |
| [Architecture](docs/ARCHITECTURE.md) and [structure](docs/PROJECT_STRUCTURE.md) | How it fits together |
| [Database](docs/DATABASE_SCHEMA.md), [API](docs/API_DESIGN.md), [IPC](docs/IPC_CONTRACTS.md) | Data and contracts |
| [Security](docs/SECURITY_MODEL.md) and [privacy](docs/PRIVACY_MODEL.md) | Who can see what, and where data lives |
| [Design system](docs/DESIGN_SYSTEM.md) | Colors, components and rules of the interface |
| [Android](docs/ANDROID_INTEGRATION.md) and [devices](docs/DEVICE_COMPATIBILITY.md) | Native functions and tested hardware |
| [Production server](docs/PRODUCTION_SERVER.md) | Where the services run, public addresses, settings, reports and restoring |
| [Tests](docs/TEST_STRATEGY.md) and [decisions](docs/decisions/README.md) | Quality gates and reasons |
| [Phase 0](specs/001-project-foundation/spec.md), and the designs of Phases [1](specs/phase-1-design.md), [2](specs/phase-2-design.md), [3](specs/phase-3-design.md), [4](specs/phase-4-design.md), [5](specs/phase-5-design.md), [6](specs/phase-6-design.md), [7](specs/phase-7-design.md) and [8](specs/phase-8-design.md) | Decisions, rules, texts and known limits |
| [Validation of Phases 2 to 7](specs/validation-phases-2-to-7.md) | What was tested, and what was not |

Setup steps are in the [Phase 0 quickstart](specs/001-project-foundation/quickstart.md). `services/dev/up.sh` starts the local services, with a stand-in for Google that only debug builds accept.
# fitness
