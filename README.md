# FitnessCircle

A private Android app for planning and recording physical activity, with optional photo sharing between close friends. Rust first, built with Tauri 2, Svelte 5 and Axum.

**Status: Phase 1 is built and runs on the production server, but is not released.** It covers sign-in with Google, profiles, friends, private photos, the feed and privacy settings. The automated tests pass locally. On 2026-12-25 the owner signed in with a real Google account on one phone and reached the new-profile screen. Everything after that is untested on real phones, including photo upload over the internet and two people on two phones. Planning, tracking and goals follow in later phases. Repository: `fluxion-prod/fitness`.

| Read | For |
|---|---|
| [Constitution](.specify/memory/constitution.md) | Rules every change follows |
| [Product requirements](docs/PRODUCT_REQUIREMENTS.md) and [feature catalog](docs/FEATURE_CATALOG.md) | What is being built |
| [Roadmap](docs/ROADMAP.md) | Phases, effort, risks and open decisions |
| [Architecture](docs/ARCHITECTURE.md) and [structure](docs/PROJECT_STRUCTURE.md) | How it fits together |
| [Database](docs/DATABASE_SCHEMA.md), [API](docs/API_DESIGN.md), [IPC](docs/IPC_CONTRACTS.md) | Data and contracts |
| [Security](docs/SECURITY_MODEL.md) and [privacy](docs/PRIVACY_MODEL.md) | Who can see what, and where data lives |
| [Android](docs/ANDROID_INTEGRATION.md) and [devices](docs/DEVICE_COMPATIBILITY.md) | Native functions and tested hardware |
| [Production server](docs/PRODUCTION_SERVER.md) | Where the services run, public addresses, settings, reports and restoring |
| [Tests](docs/TEST_STRATEGY.md) and [decisions](docs/decisions/README.md) | Quality gates and reasons |
| [Phase 0](specs/001-project-foundation/spec.md) and [Phase 1](specs/phase-1-design.md) | Specifications, design and tasks |

Setup steps are in the [Phase 0 quickstart](specs/001-project-foundation/quickstart.md). `services/dev/up.sh` starts the local services for Phase 1, with a stand-in for Google that only debug builds accept.
