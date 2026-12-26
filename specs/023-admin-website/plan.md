# Implementation Plan: Administration Website

**Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

Three fixed files (`services/api/pages/admin/`) inside the API's program, without a framework, a build step or a new dependency.

| Question | Decision | Why |
|---|---|---|
| Where | `/api/v1/pages/admin` of the API | The tunnel already passes this path on. A new name or path means restarting the tunnel, which other projects share |
| Sign-in | Google's button, then the same request to the sign-in service that the phone makes | Same account, same rights, nothing new to protect |
| Session | One access token in a variable, at most one hour | Nothing to steal from the browser's storage |
| Client ID | `GOOGLE_CLIENT_ID` on the server | Public, but not in the repository |
| Rules | None in the script. It turns the server's reasons into words | Principle I |

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | The page only shows and sends |
| II Android only | Exception | Asked for by the owner. For administrators, not a web version of the app |
| VI Authorization | Pass | No new route with data. The matrix covers the page |
| VIII Dependencies | Pass | Google's script is loaded only on this page. Google does not support a copy of it |
| IX Modular monolith | Pass | One module of the API |

## Before it works on the server

1. In Google Cloud, the owner adds `https://fitness-api.fluxion.vn` to the JavaScript origins of the web client.
2. `GOOGLE_CLIENT_ID` in the settings of the API, then deploy the new version. No migration.
