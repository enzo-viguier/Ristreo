#!/usr/bin/env bash
# Passe Ristréo à une nouvelle version : [workspace.package] du Cargo.toml (source unique,
# tauri.conf.json n'a pas de champ version) et Cargo.lock.
#
# Usage : scripts/version.sh 0.2.1
set -euo pipefail
cd "$(dirname "$0")/.."
nouvelle="${1:-}"
if ! [[ "$nouvelle" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Usage : scripts/version.sh X.Y.Z (ex. 0.2.1)" >&2
  exit 1
fi
actuelle=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
sed -i.bak "/^\[workspace.package\]/,/^\[/s/^version = \".*\"/version = \"$nouvelle\"/" Cargo.toml
rm -f Cargo.toml.bak
cargo update --workspace --offline >/dev/null 2>&1 || cargo update --workspace
echo "Version : $actuelle → $nouvelle"
echo "Ensuite : git commit -am \"chore: version $nouvelle\" && git tag v$nouvelle"
