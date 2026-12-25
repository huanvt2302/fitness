# FitnessCircle

A private Android app for planning and recording physical activity, with optional photo sharing between close friends. Rust first, built with Tauri 2, Svelte 5 and Axum.

**Status: Phase 1 is built and not released.** It covers sign-in with Google, profiles, friends, private photos, the feed and privacy settings. The automated tests pass locally. Still open: a sign-in with a real Google account, tests on real phones, and the sign-in service and photo storage on the server. Planning, tracking and goals follow in later phases. Repository: `fluxion-prod/fitness`.

| Read | For |
|---|---|
| [Constitution](.specify/memory/constitution.md) | Rules every change follows |
| [Product requirements](docs/PRODUCT_REQUIREMENTS.md) and [feature catalog](docs/FEATURE_CATALOG.md) | What is being built |
| [Roadmap](docs/ROADMAP.md) | Phases, effort, risks and open decisions |
| [Architecture](docs/ARCHITECTURE.md) and [structure](docs/PROJECT_STRUCTURE.md) | How it fits together |
| [Database](docs/DATABASE_SCHEMA.md), [API](docs/API_DESIGN.md), [IPC](docs/IPC_CONTRACTS.md) | Data and contracts |
| [Security](docs/SECURITY_MODEL.md) and [privacy](docs/PRIVACY_MODEL.md) | Who can see what, and where data lives |
| [Android](docs/ANDROID_INTEGRATION.md) and [devices](docs/DEVICE_COMPATIBILITY.md) | Native functions and tested hardware |
| [Production server](docs/PRODUCTION_SERVER.md) | Where the API runs, its settings, reports and restoring |
| [Tests](docs/TEST_STRATEGY.md) and [decisions](docs/decisions/README.md) | Quality gates and reasons |
| [Phase 0](specs/001-project-foundation/spec.md) and [Phase 1](specs/phase-1-design.md) | Specifications, design and tasks |

Setup steps are in the [Phase 0 quickstart](specs/001-project-foundation/quickstart.md). `services/dev/up.sh` starts the local services for Phase 1, with a stand-in for Google that only debug builds accept.
