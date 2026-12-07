#!/usr/bin/env bash
# Produces Horizon-standard mod packages in dist/:
#   1) sbw-<version>.hmod        — All-in-one Horizon mod (content + native code in one zip; drop into horizon-mods/ and build)
#   2) sbw-<version>.hnmod       — Pure native code bundle (compatible with `horizon-launcher mods add-github` & horizon-native-mods/)
#   3) sbw-horizon-<version>.zip — Full installer archive (includes .hmod, sbw/ source, install.sh, INSTALL.md)
#
# Run `sbw-horizon/tools/sync-engine.sh` before packaging if engine/ changed.
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/mod/horizon-mixin.toml" | head -1)"
horizon_rev="$(sed -n 's/^horizon_revision = "\(.*\)"/\1/p' "$here/mod/horizon-mixin.toml" | head -1)"
mixins_rev="e8cd0aa38cffef49cb2e088ef716baa107148c02"
out="$here/../dist"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$out"

# Helper: write Horizon-standard horizon-native.json (see docs/api/mod-files.md)
write_native_json() {
  cat > "$1" <<EOF
{
  "schema": 1,
  "id": "sbw",
  "version": "$version",
  "game": "26.3",
  "horizon": "$horizon_rev",
  "mixins": "$mixins_rev"
}
EOF
}

# Helper: copy native code bundle strictly matching docs/api/mod-files.md rules
# (only .rs, .toml, and data/ under mixins/sbw/ — excludes test-only fixtures/).
copy_native_bundle() {
  local dst="$1"
  mkdir -p "$dst/api/src"
  cp "$here/mod/horizon-mixin.toml" "$here"/mod/*.rs "$dst/"
  cp "$here/mod/api/Cargo.toml" "$dst/api/"
  cp -r "$here/mod/api/data" "$dst/api/"
  cp -r "$here/mod/api/src/." "$dst/api/src/"
  rm -rf "$dst/api/src/engine/fixtures"
}

# 1) sbw-<version>.hnmod (native code only)
hn_dir="$stage/hnmod"
mkdir -p "$hn_dir/mixins/sbw"
write_native_json "$hn_dir/horizon-native.json"
copy_native_bundle "$hn_dir/mixins/sbw"
hn_file="$out/sbw-$version.hnmod"
rm -f "$hn_file"
python3 -c '
import os, sys, zipfile
root, dst = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as z:
    for dp, _, fns in os.walk(root):
        for fn in sorted(fns):
            full = os.path.join(dp, fn)
            rel = os.path.relpath(full, root).replace(os.sep, "/")
            z.write(full, rel)
' "$hn_dir" "$hn_file"

# 2) sbw-<version>.hmod (all-in-one: content + native code in one Horizon .hmod file)
hm_dir="$stage/hmod"
mkdir -p "$hm_dir/mixins/sbw"
write_native_json "$hm_dir/horizon-native.json"
copy_native_bundle "$hm_dir/mixins/sbw"
cp "$here/mod/content/horizon-mod.toml" "$hm_dir/"
cp -r "$here/mod/content/assets" "$hm_dir/"
cp -r "$here/mod/content/data" "$hm_dir/"
hm_file="$out/sbw-$version.hmod"
rm -f "$hm_file"
python3 -c '
import os, sys, zipfile
root, dst = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as z:
    for dp, _, fns in os.walk(root):
        for fn in sorted(fns):
            full = os.path.join(dp, fn)
            rel = os.path.relpath(full, root).replace(os.sep, "/")
            z.write(full, rel)
' "$hm_dir" "$hm_file"

# 3) sbw-horizon-<version>.zip (easy installer archive)
zip_name="sbw-horizon-$version"
zip_dir="$stage/$zip_name"
mkdir -p "$zip_dir/sbw"
cp "$hm_file" "$zip_dir/"
cp "$here/mod/horizon-mixin.toml" "$here"/mod/*.rs "$zip_dir/sbw/"
mkdir -p "$zip_dir/sbw/api"
cp -r "$here/mod/api/Cargo.toml" "$here/mod/api/src" "$here/mod/api/data" "$zip_dir/sbw/api/"
rm -rf "$zip_dir/sbw/api/src/engine/fixtures"
cp -r "$here/mod/content" "$zip_dir/sbw/"
cp "$here/tools/dist/install.sh" "$here/tools/dist/INSTALL.md" "$zip_dir/"
chmod +x "$zip_dir/install.sh"
zip_file="$out/$zip_name.zip"
rm -f "$zip_file"
(cd "$stage" && python3 -m zipfile -c "$zip_file" "$zip_name")

sha256sum "$hm_file" "$hn_file" "$zip_file"
