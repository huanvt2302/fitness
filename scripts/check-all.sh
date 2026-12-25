#!/usr/bin/env bash
# Runs the same checks as CI, except the Android build and lint. Needs Docker for the API tests.
set -euo pipefail
cd "$(dirname "$0")/.."
export DATABASE_URL="postgres://test:test@127.0.0.1:55732/test"
docker compose -f services/api/compose.test.yml up -d --wait
cargo fmt --all -- --check
./scripts/check-domain.sh
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo deny check
./scripts/check-android-libraries.sh
pnpm audit --audit-level moderate
pnpm check
pnpm lint
pnpm test
pnpm build
