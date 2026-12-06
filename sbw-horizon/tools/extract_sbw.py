#!/usr/bin/env python3
"""Extract data/superbwarfare and assets/superbwarfare (.json/.png/.ogg) from the SBW jar.
Idempotent. Jar is opened read-only."""
import json, os, sys, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
JAR = os.path.join(os.path.dirname(ROOT), "superbwarfare-0.8.9.2-hotfix-mc1.21.1-e0c2b27f.jar")
OUT = os.path.join(ROOT, "extracted")
PREFIXES = ("data/superbwarfare/", "assets/superbwarfare/")
EXTS = (".json", ".png", ".ogg")

def main():
    jar = sys.argv[1] if len(sys.argv) > 1 else JAR
    os.makedirs(OUT, exist_ok=True)
    counts = {}
    total = 0
    with zipfile.ZipFile(jar, "r") as z:
        for info in z.infolist():
            n = info.filename
            if info.is_dir() or not n.startswith(PREFIXES) or not n.lower().endswith(EXTS):
                continue
            dest = os.path.normpath(os.path.join(OUT, n))
            if not dest.startswith(OUT + os.sep):
                continue
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            data = z.read(n)
            if not (os.path.exists(dest) and os.path.getsize(dest) == len(data)):
                with open(dest, "wb") as f:
                    f.write(data)
            ext = os.path.splitext(n)[1].lower()
            top = n.split("/")[0]
            counts.setdefault(top, {}).setdefault(ext, 0)
            counts[top][ext] += 1
            total += 1
    manifest = {"source_jar": os.path.basename(jar), "total": total, "counts": counts}
    with open(os.path.join(OUT, "MANIFEST.json"), "w") as f:
        json.dump(manifest, f, indent=2, sort_keys=True)
    with open(os.path.join(OUT, "README-KISISEL.txt"), "w", encoding="utf-8") as f:
        f.write("Bu klasordeki dosyalar Superb Warfare modundan cikarilmistir (All Rights Reserved).\n"
                "Sadece kisisel kullanim icindir. Dagitma, yeniden yayinlama, repoya ekleme.\n")
    print(json.dumps(manifest, indent=2, sort_keys=True))

main()
