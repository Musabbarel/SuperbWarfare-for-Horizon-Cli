#!/usr/bin/env bash
# Kurulabilir paket: dist/sbw-horizon-<sürüm>.zip (sbw/ mod klasörü + install.sh + KURULUM.md).
# Önce engine'i senkronla: tools/sync-engine.sh
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/mod/horizon-mixin.toml" | head -1)"
name="sbw-horizon-$version"
out="$here/../dist"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$name/sbw" "$out"
cp "$here/mod/horizon-mixin.toml" "$here"/mod/*.rs "$stage/$name/sbw/"
mkdir -p "$stage/$name/sbw/api"
cp -r "$here/mod/api/Cargo.toml" "$here/mod/api/src" "$here/mod/api/data" "$stage/$name/sbw/api/"
cp -r "$here/mod/content" "$stage/$name/sbw/"
cp "$here/tools/dist/install.sh" "$here/tools/dist/KURULUM.md" "$stage/$name/"
rm -f "$out/$name.zip"
(cd "$stage" && python3 -m zipfile -c "$out/$name.zip" "$name")
sha256sum "$out/$name.zip"
