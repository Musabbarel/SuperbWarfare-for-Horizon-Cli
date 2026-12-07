#!/usr/bin/env bash
# Superb Warfare for Horizon — One-Command Installer (Linux / macOS)
# Usage: ./install.sh [instance-name] [-y]
#   HORIZON_LAUNCHER=/path/to/horizon-launcher ./install.sh   (if launcher is not in PATH)
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
launcher="${HORIZON_LAUNCHER:-horizon-launcher}"
inst="sbw"
yes=0
for a in "$@"; do
  case "$a" in
    -y|--yes) yes=1 ;;
    *) inst="$a" ;;
  esac
done

command -v "$launcher" >/dev/null 2>&1 || [ -x "$launcher" ] || {
  echo "horizon-launcher not found. Pass HORIZON_LAUNCHER=/path/to/horizon-launcher ./install.sh" >&2
  exit 1
}

if [ "$yes" -ne 1 ]; then
  echo "Superb Warfare for Horizon is a native Rust mod (runs unsandboxed with the game)."
  read -r -p "Compile and install into Horizon instance '$inst'? [y/N] " ans
  case "$ans" in y|Y|yes|YES) ;; *) echo "Cancelled."; exit 0 ;; esac
fi

# Create instance if missing.
if ! "$launcher" instance list --json | grep -q "\"name\": \"$inst\""; then
  "$launcher" instance create "$inst"
fi

# Resolve instance home directory.
home="$("$launcher" instance list --json | python3 -c '
import json, sys
name = sys.argv[1]
for i in json.load(sys.stdin):
    if i["name"] == name or i["id"] == name:
        print(i["home"]); break
' "$inst" 2>/dev/null || true)"
[ -n "$home" ] || home="$HOME/.local/share/horizon/instances/$inst"

echo "Building native mod (first build downloads Horizon source + Rust toolchain; takes a few minutes)..."
"$launcher" native-build "$here/sbw" --instance "$inst" --trust-native-code

echo "Installing content pack to $home/horizon-mods/sbw"
mkdir -p "$home/horizon-mods/sbw"
cp -r "$here/sbw/content/." "$home/horizon-mods/sbw/"
touch "$home/horizon-mods.txt"
grep -q '^mod\.sbw:' "$home/horizon-mods.txt" \
  && sed -i.bak 's/^mod\.sbw:.*/mod.sbw:true/' "$home/horizon-mods.txt" \
  || echo 'mod.sbw:true' >> "$home/horizon-mods.txt"
rm -f "$home/horizon-mods.txt.bak"

echo "Done! Launch the game with:"
echo "  $launcher play --instance \"$inst\""
