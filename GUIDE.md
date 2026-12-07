# Superb Warfare for Horizon — Detailed Guide

## 1. Installation Options

### Requirements
- **Horizon Launcher `0.2.58` – `0.2.69`** (Do not upgrade to `0.2.70+`, which removed `.hnmod` / `horizon-mixin.toml` loading).
- Mod pins Horizon revision **`66f3981`**.
- Linux packages: `build-essential pkg-config libasound2-dev libudev-dev`.

### A. Single `.hmod` File (Easiest)
1. Download `sbw-<version>.hmod` from [Releases](https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli/releases).
2. Place it inside `<instance-dir>/horizon-mods/` (find `<instance-dir>` via `horizon-launcher instance list`).
3. Build native mods:
   ```bash
   horizon-launcher native-build --instance sbw --trust-native-code
   ```
4. Play:
   ```bash
   horizon-launcher play --instance sbw
   ```

### B. Automatic Script (Linux / macOS)
```bash
unzip sbw-horizon-*.zip
cd sbw-horizon-*
./install.sh                  # installs into instance "sbw"
horizon-launcher play --instance sbw
```

### C. Build from Source
```bash
git clone https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli.git
cd SuperbWarfare-for-Horizon-Cli
horizon-launcher instance create sbw
horizon-launcher native-build sbw-horizon/mod --instance sbw --trust-native-code
cp -r sbw-horizon/mod/content/. ~/.local/share/horizon/instances/sbw/horizon-mods/sbw/
horizon-launcher play --instance sbw
```

---

## 2. Troubleshooting
- **Build log:** `~/.local/share/horizon-launcher/native/build.log`
- **Game log:** `horizon-launcher logs` or `<instance-dir>/logs/latest.log`
- **Interrupted build (`undefined hidden symbol`):** Delete `.fingerprint/horizon-client-*` and `incremental/horizon_client-*` inside `~/.local/share/horizon-launcher/native/target/fast/` and re-run `native-build`.
- **"made for another Horizon version":** Make sure you are on Horizon Launcher `0.2.58–0.2.69` and have internet access for the first build to fetch `66f3981`.

---

## 3. Radar, HUD & Gameplay Notes
- **Mini Radar (top-right, 300 m):**
  - **Yellow:** Airborne targets
  - **Red:** Externally discovered by Scout / 360 Radar drones (visible even through cover & outside goggles FOV)
  - **Orange:** Vehicles
  - **Blue:** Players
  - **Green:** Ground mobs
  - Underground/covered targets are hidden unless discovered.
- **Thermal Goggles Radar:** Scans only within your **±45° forward FOV cone** + line-of-sight; drone-discovered contacts appear 360° in red.
- **Creative Ammo Box (`sbw:creative_ammo_box`):** Keep it anywhere in your inventory for unlimited ammo, fuel, and energy across all firearms and vehicles.
- **Secret Support (`]` / `Ü`):** While wearing Thermal Goggles with thermal vision enabled (`K`), press `]` (`Ü`) to toggle Secret Support, scroll with Mouse Wheel to pick any missile/bomb/mortar/drone, press `N` for sub-types, and **Right-Click with an empty hand** to call an overhead strike (no ammo consumed).

---

## 4. Regenerating Assets from Original Jar (Optional)
`content/` is already included. To rebuild assets from the original mod:
1. Download `superbwarfare-0.8.9.2-hotfix-mc1.21.1-*.jar` from its official release and place it in the repository root.
2. Run:
   ```bash
   python3 sbw-horizon/tools/extract_sbw.py
   python3 sbw-horizon/tools/build_gun_content.py
   python3 sbw-horizon/tools/build_vehicle_content.py
   python3 sbw-horizon/tools/build_blocks_content.py
   python3 sbw-horizon/tools/build_materials_content.py
   ```
