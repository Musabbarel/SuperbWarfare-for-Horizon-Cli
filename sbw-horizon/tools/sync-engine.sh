#!/usr/bin/env bash
# engine/src/*.rs -> mod/api/src/engine/ (lib.rs -> mod.rs, tests.rs atlanir).
# Neden kopya: launcher yalnizca [api] klasorunu sahneler (launcher/src/native_mods/api.rs, `stage`),
# bu yuzden mod crate'i ../engine yol bagimliligi kullanamaz.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
dest="$here/mod/api/src/engine"
rm -rf "$dest"
mkdir -p "$dest"
for f in "$here"/engine/src/*.rs; do
  name="$(basename "$f")"
  case "$name" in
    tests.rs) ;;
    lib.rs) cp "$f" "$dest/mod.rs" ;;
    *) cp "$f" "$dest/$name" ;;
  esac
done
if [ -d "$here/engine/src/fixtures" ]; then
  cp -r "$here/engine/src/fixtures" "$dest/fixtures"
fi
cp "$here/engine/src/car.rs" "$here/mod/sbw_car_drive_engine.rs"
cp "$here/engine/src/track.rs" "$here/mod/sbw_track.rs"
cp "$here/engine/src/boat.rs" "$here/mod/sbw_boat.rs"
cp "$here/engine/src/aircraft.rs" "$here/mod/sbw_aircraft.rs"
cp "$here/engine/src/vehicle_weapon.rs" "$here/mod/sbw_vehicle_weapon.rs"
echo "engine kopyalandi: $dest"
ls "$dest"
