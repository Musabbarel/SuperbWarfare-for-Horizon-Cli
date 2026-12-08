#!/usr/bin/env python3
"""Faz 8: Orijinal SBW dil dosyalarından 11 ek dil (`es_es`, `fr_fr`, `ru_ru`, `zh_cn`, ...) üretir."""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
EX_LANG = ROOT / "extracted/assets/superbwarfare/lang"
MOD_LANG = ROOT / "mod/content/assets/sbw/lang"


def load(path: pathlib.Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8-sig"))


def main() -> None:
    en_mod = load(MOD_LANG / "en_us.json")
    count = 0
    for src_path in sorted(EX_LANG.glob("*.json")):
        locale = src_path.stem
        if locale in ("en_us", "tr_tr"):
            continue
        src = load(src_path)
        out = {}
        translated = 0
        for key, fallback in en_mod.items():
            orig_key = key.replace(".sbw.", ".superbwarfare.")
            if orig_key in src:
                out[key] = src[orig_key]
                translated += 1
            else:
                out[key] = fallback
        (MOD_LANG / f"{locale}.json").write_text(
            json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        print(f"  {locale}.json: {translated}/{len(en_mod)} çeviri")
        count += 1
    print(f"ek diller: {count}")


if __name__ == "__main__":
    main()
