#!/usr/bin/env bash
# Prints the version of a snapshot build of HEAD: the `X.Y.Z-dev` workspace
# version followed by the commit time in UTC, e.g. `2.0.0-dev.20261228094710`.
# The time is a single number because semver rejects a numeric part with a
# leading zero, which a separate time part such as `094710` has. A workspace
# version without `-dev` (a release commit) is printed unchanged.
set -euo pipefail

version=$(grep '^version' Cargo.toml | head -1 | sed 's/.*"\(.*\)".*/\1/')
if [[ "$version" != *-dev ]]; then
  printf '%s\n' "$version"
  exit 0
fi

commit_time=$(git show -s --format=%ct HEAD)
timestamp=$(date -u -d "@$commit_time" +%Y%m%d%H%M%S)

printf '%s.%s\n' "$version" "$timestamp"
