#!/usr/bin/env bash
# Asks the public database osv.dev whether a library in the Android release has a known vulnerability.
# It sends only names and versions of public libraries. Exceptions, with reason and date: android-advisories.txt
set -uo pipefail
cd "$(dirname "$0")/.."
# In CI, the tools are in place already.
[ "$(uname)" != Darwin ] || source scripts/env.sh
libraries="$(cd apps/mobile/src-tauri/gen/android && ./gradlew -q :app:listReleaseLibraries)" || exit 1
python3 -I scripts/check-android-libraries.py scripts/android-advisories.txt <<< "$libraries"
