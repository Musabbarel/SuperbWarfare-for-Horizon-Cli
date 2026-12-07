#!/usr/bin/env bash
# Superb Warfare for Horizon kurulumu (Linux / macOS).
# Kullanım: ./install.sh [instance-adı] [-y]
#   HORIZON_LAUNCHER=/yol/horizon-launcher ./install.sh   (launcher PATH'te değilse)
# Native mod kodu korumasız (sandbox'sız) çalışır: yalnız güvendiğin kaynaktan kur.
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
  echo "horizon-launcher bulunamadı. HORIZON_LAUNCHER=/yol/horizon-launcher ile belirt." >&2
  exit 1
}

if [ "$yes" -ne 1 ]; then
  echo "Bu mod native (Rust) koddur ve oyunla aynı yetkiyle, korumasız çalışır."
  read -r -p "Derleyip '$inst' instance'ına kurulsun mu? [e/H] " ans
  case "$ans" in e|E|y|Y) ;; *) echo "İptal."; exit 0 ;; esac
fi

# Instance yoksa oluştur.
if ! "$launcher" instance list --json | grep -q "\"name\": \"$inst\""; then
  "$launcher" instance create "$inst"
fi

# Instance klasörü.
home="$("$launcher" instance list --json | python3 -c '
import json, sys
name = sys.argv[1]
for i in json.load(sys.stdin):
    if i["name"] == name or i["id"] == name:
        print(i["home"]); break
' "$inst" 2>/dev/null || true)"
[ -n "$home" ] || home="$HOME/.local/share/horizon/instances/$inst"

echo "Derleniyor (ilk seferde Rust araç zinciri ve Horizon kaynağı iner; birkaç dakika sürebilir)..."
"$launcher" native-build "$here/sbw" --instance "$inst" --trust-native-code

echo "İçerik kopyalanıyor: $home/horizon-mods/sbw"
mkdir -p "$home/horizon-mods/sbw"
cp -r "$here/sbw/content/." "$home/horizon-mods/sbw/"
touch "$home/horizon-mods.txt"
grep -q '^mod\.sbw:' "$home/horizon-mods.txt" && sed -i.bak 's/^mod\.sbw:.*/mod.sbw:true/' "$home/horizon-mods.txt" \
  || echo 'mod.sbw:true' >> "$home/horizon-mods.txt"

echo "Kuruldu. Oyunu başlat: $launcher play --instance \"$inst\""
