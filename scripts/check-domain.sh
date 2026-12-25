#!/usr/bin/env bash
# The rules in crates/domain must stay free of storage, network, Tauri and Android code.
set -euo pipefail
allowed="jiff serde thiserror uuid"
found=$(cargo tree -p fitness-domain --edges normal --depth 1 --prefix none --format '{p}' | tail -n +2 | cut -d' ' -f1 | sort -u)
for name in $found; do
  if [[ " $allowed " != *" $name "* ]]; then
    echo "crates/domain may not depend on '$name'. Allowed: $allowed" >&2
    exit 1
  fi
done
