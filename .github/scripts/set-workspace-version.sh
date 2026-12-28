#!/usr/bin/env bash
# Sets the version of all workspace crates in the manifests and the lock file.
# The change stays in the working tree, nothing is committed.
set -euo pipefail

if [[ $# -ne 1 || -z "$1" ]]; then
  echo "usage: $0 <version>" >&2
  exit 1
fi

new_version="$1"
current_version=$(grep '^version' Cargo.toml | head -1 | sed 's/.*"\(.*\)".*/\1/')

if [[ "$new_version" == "$current_version" ]]; then
  exit 0
fi

git ls-files -z 'Cargo.toml' '*/Cargo.toml' 'Cargo.lock' \
  | xargs -0 sed -i "s/\"${current_version//./\\.}\"/\"${new_version}\"/g"
