# Quickstart: Project Foundation

Sections 1 to 3 were completed on the owner's Mac on 2026-12-25. Section 4 was run the same day. In section 5, the outdoor run for US4 is still open.

## 1. Get the repository

The GitHub repository uses SHA-256 object names, so Git 2.42 or newer is recommended.

```bash
git clone git@github.com:fluxion-prod/fitness.git
```

## 2. Install Spec Kit 1.5.1

The project files are already committed. A new computer only needs the command:

```bash
uv tool install specify-cli --from git+https://github.com/github/spec-kit.git@v1.5.1
```

It was initialized with `specify init --here --force --integration claude --script sh --non-interactive`. The constitution was not changed.

## 3. Install the tools

| Tool | Installed with |
|---|---|
| Rust parts | `rustup component add rustfmt clippy` and `rustup target add aarch64-linux-android x86_64-linux-android` |
| Node.js 26 | nvm, already present |
| Java 21 | `brew install openjdk@21` |
| Android command-line tools | `brew install --cask android-commandlinetools` |
| Vulnerability and license check | `brew install cargo-deny` |
| Android packages | `sdkmanager` with `platforms;android-37.0`, `build-tools;37.0.0`, `ndk;29.0.14206865` and `system-images;android-37.0;google_apis;arm64-v8a` |

The shell profile was not changed. Load the environment in each terminal:

```bash
source scripts/env.sh
```

## 4. Build and check

```bash
source scripts/env.sh
```

```bash
pnpm install
```

All checks, except the Android build. Docker must run, because the API tests start PostgreSQL and storage:

```bash
./scripts/check-all.sh
```

Stop those containers afterwards:

```bash
docker compose -f services/api/compose.test.yml down
```

Run on a connected phone or emulator with live reload:

```bash
pnpm tauri android dev
```

Build an installable debug file:

```bash
pnpm tauri android build --debug --apk --target aarch64
```

## 5. Validate each story

| Story | Check |
|---|---|
| US1 | Install on a clean emulator. The version is shown |
| US2 | Save in airplane mode, force-stop, reopen |
| US3 | Insert synthetic records, import three times, count |
| US4 | Replay a route with the screen off, kill the process, recover. Repeat outdoors on a phone |
| US5 | Schedule in airplane mode, restart, compare times |
| US6 | Run the access test with three accounts |
| US7 | Introduce each deliberate fault and confirm that its check fails |
