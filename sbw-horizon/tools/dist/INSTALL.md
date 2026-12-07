# Superb Warfare for Horizon — Quick Install

Unofficial, non-commercial Rust port of **Superb Warfare** (Mercurows) for **Horizon**.

## Requirements
- **Horizon Launcher `0.2.58` – `0.2.69`** (Do **not** update to `0.2.70+`, which dropped `.hnmod` / `horizon-mixin.toml` support).
- No manual Rust install needed — Horizon Launcher downloads its own portable Rust toolchain and Horizon revision `66f3981`.
- **Linux dependencies:** `build-essential pkg-config libasound2-dev libudev-dev`.

> **Security notice:** Native mods are compiled into the game binary and run unsandboxed. Read the source code in the repository before passing `--trust-native-code`.

## Option 1 — Drop-in `.hmod` File (Easiest)
1. Copy `sbw-0.2.1.hmod` into your instance's `horizon-mods/` folder (find it via `horizon-launcher instance list`).
2. Build the instance's native mods:
   ```bash
   horizon-launcher native-build --instance sbw --trust-native-code
   ```
3. Launch the game:
   ```bash
   horizon-launcher play --instance sbw
   ```

## Option 2 — Automatic Script (Linux / macOS)
```bash
unzip sbw-horizon-0.2.1.zip
cd sbw-horizon-0.2.1
./install.sh                  # creates and installs into instance "sbw"
# or specify launcher path:
HORIZON_LAUNCHER=/path/to/horizon-launcher ./install.sh
```

## Option 3 — Manual Install (Windows / Linux / macOS)
1. Create an instance: `horizon-launcher instance create sbw`
2. Compile the native mod:
   ```bash
   horizon-launcher native-build "<extracted>/sbw" --instance sbw --trust-native-code
   ```
3. Copy `<extracted>/sbw/content/` into `<instance-dir>/horizon-mods/sbw/`.
4. Ensure `<instance-dir>/horizon-mods.txt` contains `mod.sbw:true`.
5. Start the game: `horizon-launcher play --instance sbw`.

## Key Controls (Customizable in Settings > Mods > Superb Warfare)
| Key | Action |
|---|---|
| `LMB` / `RMB` | Fire / Aim (zoom in vehicles; hold RMB to cook grenades) |
| `R` / `V` / `B` | Gun: reload, fire mode, attachment menu (`Z`/`X`/`C`) |
| `RMB` on vehicle | Enter vehicle (`Shift` to exit) |
| `Alt + 1..9` | Switch vehicle seat |
| `Mouse Wheel` | Switch seat weapon (or Secret Support weapon in Goggles mode) |
| `N` | Cycle ammo type (`AP`/`HE`/`APFSDS`/`Grapeshot`) or drone mode |
| `V` | Vehicle smoke / aircraft Flare & Chaff (8 flares, 35% total missile decoy chance) |
| `K` | Toggle FLIR Thermal / Night Vision (`Shift+K` to unequip Thermal Goggles) |
| `X` (hold) | Manual target lock (vehicles & Thermal Goggles) |
| `]` (`Ü` on TR-Q) | Open/close Thermal Goggles Secret Support menu (empty-hand `RMB` calls strike) |
| `H` / `G` | Helicopter hover lock / Vehicle inventory |
