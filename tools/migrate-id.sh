#!/usr/bin/env bash
# One-time migration: local.stocker -> luckone.stocker.
#
# Plugin storage is keyed by storage key (stocker.state.v1), not by plugin id,
# so the file name is the same (BLAKE3 of the key). Copying it into the new
# plugin's data directory keeps the watchlist, positions and settings.
set -euo pipefail

if command -v cygpath >/dev/null 2>&1; then
  BASE="$(cygpath -u "${APPDATA:-$HOME/AppData/Roaming}")"
else
  BASE="${APPDATA:-$HOME/AppData/Roaming}"
fi
BASE="$BASE/ai.l0ng.openidea/plugins/.data"
OLD="$BASE/local.stocker/storage"
NEW="$BASE/luckone.stocker/storage"

if [ ! -d "$OLD" ]; then
  echo "no old storage at $OLD (nothing to migrate)"
  exit 0
fi
mkdir -p "$NEW"
for f in "$OLD"/*; do
  [ -f "$f" ] || continue
  name="$(basename "$f")"
  if [ -e "$NEW/$name" ]; then
    echo "skip $name (already exists)"
  else
    cp "$f" "$NEW/$name"
    echo "copied $name"
  fi
done
echo "storage migrated to $NEW"
echo "next: OpenIDEA > Settings > Plugins > Stocker (luckone.stocker) > Allow, then reopen the tool window."
