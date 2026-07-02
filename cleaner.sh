#!/usr/bin/env bash

set -euo pipefail

start_dir="${1:-.}"
jobs="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || echo 4)}"

echo "🔍 Searching for Cargo projects in: $start_dir"
echo "⚡ Using $jobs parallel jobs"
echo

find "$start_dir" \
  -type d \
  -not -path "*/target/*" \
  -exec test -f "{}/Cargo.toml" -o -f "{}/cargo.toml" \; \
  -print0 \
| xargs -0 -P "$jobs" -I{} bash -c '
    echo "🧹 Cleaning: {}"
    cd "{}" && cargo clean
'

echo
echo "✅ Done"