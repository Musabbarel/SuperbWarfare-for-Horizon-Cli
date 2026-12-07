# Superb Warfare for Horizon

An unofficial, non-commercial fan port of the **Superb Warfare** Minecraft mod (Mercurows, MC 1.21.1 NeoForge) rewritten from scratch in **Rust** for **Horizon** (the Rust reimplementation of Minecraft: Java Edition).

All gameplay logic (ballistics, vehicle physics, directional & tiered armor penetration, guided missiles, radar/thermal sensors, countermeasure flares, drone swarms, thermal goggles air-support, machines, and HUD) is written in pure Rust. 3D models, textures, and sound effects are converted from the original mod.

---

## Table of Contents

1. [Quick Install (Easiest Methods)](#quick-install-easiest-methods)
2. [Feature Overview](#feature-overview)
3. [Vehicle Armor Tiers & Caliber Penetration System](#vehicle-armor-tiers--caliber-penetration-system)
4. [Lock-On Warning Audio & Flare Countermeasures](#lock-on-warning-audio--flare-countermeasures)
5. [Thermal Imaging Goggles, FOV Radar & Secret Support](#thermal-imaging-goggles-fov-radar--secret-support)
6. [Drone & Sensor Systems](#drone--sensor-systems)
7. [Controls & How to Play](#controls--how-to-play)
8. [Building from Source & Project Layout](#building-from-source--project-layout)
9. [Credits & Copyright](#credits--copyright)

---

## Quick Install (Easiest Methods)

### Requirements
- **Horizon Launcher `0.2.58` – `0.2.69`**
  > **Important:** Do **not** update Horizon Launcher to `0.2.70+` — newer launcher versions dropped `.hnmod` / `horizon-mixin.toml` native mod support.
- The mod pins Horizon revision **`66f3981`**. Horizon Launcher automatically downloads both the Horizon source and its own portable Rust toolchain — you do **not** need to install Rust manually.
- **Linux system packages (Ubuntu/Debian):**
  ```bash
  sudo apt install build-essential pkg-config libasound2-dev libudev-dev
  ```
- **Security notice:** Native mods are compiled into the Horizon game binary and run unsandboxed. Review the open source code in this repository before passing `--trust-native-code`.

---

### Method 1 — Single Drop-In `.hmod` File (Recommended & Easiest)
Horizon supports shipping both **content** (`assets/`, `data/`, `horizon-mod.toml`) and **native code** (`horizon-native.json`, `mixins/sbw/`) in a single `.hmod` archive:

1. Download **`sbw-<version>.hmod`** from the [Releases](https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli/releases) page.
2. Drop `sbw-<version>.hmod` into your instance's `horizon-mods/` folder (find the path with `horizon-launcher instance list`).
3. Compile the instance's native mods (or click **Build** in the Horizon Launcher Mods tab):
   ```bash
   horizon-launcher native-build --instance sbw --trust-native-code
   ```
4. Launch the game:
   ```bash
   horizon-launcher play --instance sbw
   ```

### Method 2 — One-Command Installer Script (Linux / macOS)
1. Download **`sbw-horizon-<version>.zip`** from [Releases](https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli/releases).
2. Extract and run `./install.sh`:
   ```bash
   unzip sbw-horizon-*.zip
   cd sbw-horizon-*
   ./install.sh                  # creates instance "sbw", compiles, and installs content
   # If horizon-launcher is not in PATH:
   HORIZON_LAUNCHER=/path/to/horizon-launcher ./install.sh
   ```
3. Play:
   ```bash
   horizon-launcher play --instance sbw
   ```

### Method 3 — Install Native Bundle Directly from GitHub
Horizon Launcher can fetch the `.hnmod` native bundle directly from this repository's latest release:
```bash
horizon-launcher mods add-github https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli --instance sbw --trust-native-code
horizon-launcher native-build --instance sbw --trust-native-code
```
*(Then copy `sbw-horizon/mod/content/` into `<instance>/horizon-mods/sbw/` for models/textures/sounds, or use Method 1 `.hmod` which bundles both together.)*

### Method 4 — Manual Build from Source (Windows / Linux / macOS)
```bash
git clone https://github.com/Musabbarel/SuperbWarfare-for-Horizon-Cli.git
cd SuperbWarfare-for-Horizon-Cli
horizon-launcher instance create sbw
horizon-launcher native-build sbw-horizon/mod --instance sbw --trust-native-code
# Copy content pack into your instance folder (find path with `horizon-launcher instance list`):
cp -r sbw-horizon/mod/content/. ~/.local/share/horizon/instances/sbw/horizon-mods/sbw/
horizon-launcher play --instance sbw
```

---

## Feature Overview

### 1. Infantry Firearms & Explosives (43+ Weapons)
- **Full Ballistics:** Muzzle velocity, gravity drop, recoil, calibrated spread, ADS zoom, head/body/limb multipliers, and armor bypass.
- **Categories:**
  - *Pistols / SMGs:* Glock 17, Glock 18, MP-443, M1911, MP5, Vector.
  - *Shotguns:* AA-12, M870, Homemade Shotgun, Trachelium, Secondary Cataclysm.
  - *Rifles / LMGs:* AK-12, AK-47, HK416, M4, QBZ-95, QBZ-191, SKS, Marlin, MK-14, Insidious, Devotion, RPK, M60, Minigun.
  - *Snipers & Anti-Materiel:* AWM, M98B, K98, Mosin-Nagant, SVD, Hunting Rifle, Sentinel, **NTW-20 (20 mm)**.
  - *Launchers & Special:* M2HB (12.7 mm), M79 (40 mm GL), **RPG-7**, **Javelin** (top-attack ATGM), **Igla 9K38** (MANPADS), Bocek bow, Taser, QL-1031, Super Star Shooter, Repair Tool.
- **Grenades & Deployables:** Frag grenade, RGO impact grenade, M18 smoke grenade (hold `RMB` to cook/charge), **C4 + Detonator**, Claymore, BLU-43, TM-62 & PTKM-1R anti-tank mines.
- **Weapon XP & Attachments:** Earn weapon XP by firing/hitting; press `B` to swap scopes, barrels, grips, and magazines.
- **Ammo Boxes:** Standard Ammo Box & **Creative Ammo Box** (`sbw:creative_ammo_box` — grants unlimited ammo, fuel, and energy for all weapons and vehicles while in inventory).

### 2. Vehicles (40 Vehicles — Land, Sea, Air & Emplacements)
- **Main Battle Tanks:** T-90A, M1A2 Abrams, ZTZ-99A, YX-100, Prism Tank.
- **IFVs / APCs:** BMP-2, M2 Bradley, LAV-25, LAV-150.
- **Anti-Air:** LAV-AD (25 mm GAU-12 + Stinger), HPJ-11 CIWS.
- **Self-Propelled Artillery:** PLZ-05, FH-77BW (155 mm indirect fire + artillery marker).
- **Transports & Light:** Sodayo Pickup (unarmed / HMG / Rocket / TOW), Military Truck, Wheelchair.
- **Helicopters:** **AH-6 Little Bird** & **Mi-28 Havoc** (hover lock `H`, rockets, 30 mm / minigun, AGM-65, and **full 6-mode Drone System in Seat 2**).
- **Aircraft & Airships:** A-10A Thunderbolt II (30 mm GAU-8 + MK-82 + AGM-65), J-16, AC-130H Gunship (40 mm Bofors + 105 mm M102), Ju-87 Stuka, KV-16, Tom-6, Kirov Airship, Happiest Ghast, Air Sheep, FPV Drone.
- **Naval:** Speedboat, Tiny Speedboat.
- **Static Weapons & Towers:** TOW, Mortar, Type-63 MLRS, MK-42, MLE-1934, BL-132, Laser Tower, Waveforce Tower, Annihilator 420 mm.
- **Vehicle Systems:** Multi-seat (`Alt+1..9`), independent turrets, barrel heat & magazines, fuel consumption, vehicle inventory (`G`), wreck/repair state, and directional armor zones (front `0.65x`, side `1.05x`, rear engine `1.55x`, top deck `1.35x`).

### 3. Machines, Ores & Crafting
- Vehicle Assembling Table, Blueprint Research Table, Biogas Generator, Charging Station, Superb Item Interface, Aircraft Catapult, Vehicle Deployer, ores (Lead, Silver, Tungsten), and full recipe set.

---

## Vehicle Armor Tiers & Caliber Penetration System

Every vehicle has an `ArmorTier` (`Low`, `Medium`, `High`). Projectiles below the target's required penetration tier deal **0 damage (ricochet)**.

### Vehicle Armor Classes
| Armor Tier | Role | Vehicles |
|---|---|---|
| **Low** | Transports, boats, drones, light emplacements | `sodayo_pick_up`, `truck`, `wheel_chair`, `speedboat`, `tiny_speedboat`, `drone`, `air_sheep`, `tom_6`, `mortar`, `tow`, `type_63` |
| **Medium** | Anti-air, IFVs/APCs, helicopters, aircraft, airships, artillery, heavy turrets | `lav_ad`, `hpj_11`, `bmp_2`, `bradley`, `lav_25`, `lav_150`, `ah_6`, `mi_28`, `a_10a`, `j_16`, `ac_130h`, `ju_87`, `kv_16`, `kirov`, `happiest_ghast`, `plz_05`, `fh_77bw`, `mk_42`, `mle_1934`, `bl_132`, `laser_tower`, `waveforce_tower`, `annihilator` |
| **High** | Tanks | `t_90a`, `m_1a_2`, `ztz_99a`, `yx_100`, `prism_tank` |

### Ammunition Penetration & Damage Matrix
| Penetration Class | Weapons / Rounds | Low Armor | Medium Armor | High Armor (Tanks) |
|---|---|---|---|---|
| **Weak** | Pistols, SMGs, Shotguns, Assault Rifles, LMGs, 7.62 mm vehicle MGs, Grapeshot, Hand/RGO grenades, AP mines | `1.0x` | ❌ No pen | ❌ No pen |
| **Medium** | Sniper rifles (`AWM`, `M98B`, `SVD`…), `12.7 mm` M2HB/HMG, `20/25/30 mm` IFV/AA autocannons, `40 mm` M79/HE, `105/120/125/155 mm` **HE**, Igla, Stinger/FIM-92, Mortar HE, Swarm Drones | `1.0x` | `1.0x` | ❌ No pen |
| **Strong — GAU-8** | A-10A / J-16 `30 mm GAU-8` | `1.0x` | `1.0x` | Low (`0.25x`) |
| **Strong — AP Missile / Rocket** | Javelin, RPG-7, TOW, AGM-65 / KH-39, HE Rockets, MLRS, TM-62 / PTKM-1R | `1.0x` | `1.0x` | Low (`0.30x`) |
| **Strong — AP Shell / 20 mm AT** | NTW-20, 40 mm Bofors AP, 105/120/125/155 mm **AP** | `1.0x` | `1.0x` | Low-Med (`0.35x`) |
| **Strong — Heavy Bomb / Super** | MK-82 (500 lb), MK-84 (2000 lb), Annihilator 420 mm, Prism, Waveforce, C4 | `1.0x` | `1.0x` | Med-Low (`0.45x`) |
| **Strong — APFSDS** | 120 / 125 mm / YX-100 **APFSDS** | `1.0x` | `1.0x` | **Medium (`0.60x`)** |

*(Directional armor multipliers — front `0.65x`, side `1.05x`, rear `1.55x`, top `1.35x` — stack on top of penetration multipliers.)*

---

## Lock-On Warning Audio & Flare Countermeasures

- **RWR / Lock-On Warnings:** Whenever a vehicle or infantry launcher (Igla / Javelin) locks onto your vehicle, original Superb Warfare warning alarms play inside the target vehicle (`warning_locking`, `warning_locked`, and `warning_missile` while a guided missile is inbound).
- **Flare / Chaff (`V` in Aircraft):**
  - Releases an **8-flare physical decoy salvo** (1-second cooldown).
  - Each salvo gives a **35% combined chance** per inbound locked missile to decoy it.
  - On success, the missile breaks off from your aircraft, **steers directly into one of the falling flares**, and detonates harmlessly mid-air.

---

## Thermal Imaging Goggles, FOV Radar & Secret Support

- **Dedicated Goggles Equipment Slot (Does Not Use Helmet Slot!):**
  - Hold `sbw:thermal_imaging_goggles` and press **`RMB`** to equip it into the dedicated goggles slot — your helmet slot stays completely free.
  - Press **`Shift + K`** to unequip and return the goggles to your inventory.
  - **3D External Appearance:** Visible on the player's head/eyes in 3rd-person (`F5`) and to other players (hidden in 1st-person so it never obstructs your view).
- **On-Foot Thermal, Lock-On & FOV-Limited Radar:**
  - **`K`:** Toggle FLIR Thermal / Night Vision (NVG) on foot.
  - **`X` (hold):** Manual target lock-on with 3D target box & lock warning.
  - **FOV Radar (top-right, 300 m):** Unlike vehicle 360° radar, the goggles radar only scans within your **±45° forward FOV cone** and direct line-of-sight. However, targets externally spotted by your **Scout / 360 Radar drones** still appear across the full 360° radar in red.
- **Secret Support Mode (`]` / `Ü` on Turkish-Q, customizable in Settings):**
  - While wearing Thermal Goggles with thermal vision active, press **`]`** (`Ü`) to open the **Secret Support** panel.
  - **Mouse Wheel:** Cycle through all vehicle missiles, bombs, mortar, and drones (`TOW`, `AGM-65`, `FIM-92`, `Rocket Pod`, `MLRS`, `MK-82`, `MK-84`, `Mortar`, `Swarm Drone`).
  - **`N`:** Cycle sub-munition / drone type.
  - **Empty Hand + `RMB`:** Calls an **overhead artillery / air support strike** directly above your aimed point or `X`-locked target (+65 blocks altitude) with **no ammo consumption** (cooldown only).

---

## Drone & Sensor Systems

Available in tank commander seats, IFVs, artillery, **Mi-28 & AH-6 helicopter Seat 2**, and Thermal Goggles Secret Support (`N` cycles modes):

1. **Swarm Drone:** Homing kamikaze drone salvo.
2. **Scout Drone:** Scans a 1000-block × 300-block strip (marks targets for 15 s).
3. **360 Radar Drone:** Launches 8 scout drones in all directions simultaneously.
4. **Jammer Drone:** Suppresses enemy vehicle radar, thermal, lock-on, and drones for 1 minute.
5. **Light Drones (20×4):** Deploys **20 drones** in a 4×5 grid; each lights a **4-block light cluster** (4× illumination power) for 2.5 minutes.
6. **Camera Drone:** Flyable unarmed recon drone (`WASD`, `RMB`/`Shift` to return).

---

## Controls & How to Play

All keybinds can be customized in **Settings > Mods > Superb Warfare**.

| Context | Key | Action |
|---|---|---|
| **Infantry** | `LMB` / `RMB` | Fire / Aim (`RMB` hold cooks grenades) |
| **Infantry** | `R` / `V` / `B` | Reload / Fire mode / Attachments (`Z`, `X`, `C`) |
| **Thermal Goggles** | `RMB` (holding goggles) | Equip into dedicated Goggles slot |
| **Thermal Goggles** | `K` / `Shift + K` | Cycle FLIR/NVG / Unequip goggles |
| **Thermal Goggles** | `]` (`Ü` on TR-Q) | Toggle Secret Support mode (requires thermal ON) |
| **Thermal Goggles** | `Wheel` / `N` / Empty `RMB` | Select weapon / Cycle ammo or drone / Call overhead strike |
| **Vehicles** | `RMB` / `Shift` | Enter / Exit vehicle |
| **Vehicles** | `W A S D` / `Space` / `Ctrl` | Drive / Helicopter lift / Aircraft throttle |
| **Vehicles** | `Alt + 1..9` | Switch seat (`Alt+2` for Mi-28/AH-6 gunner & drones) |
| **Vehicles** | `Wheel` / `N` | Switch seat weapon / Cycle ammo or drone type |
| **Vehicles** | `V` / `K` / `X` | Smoke or Flare / Thermal & NVG / Manual target lock |
| **Vehicles** | `H` / `G` | Helicopter hover lock / Vehicle inventory |

See [GUIDE.md](GUIDE.md) for detailed troubleshooting, radar color codes, and asset extraction steps.

---

## Building from Source & Project Layout

```text
sbw-horizon/
  engine/        Horizon-independent pure Rust game engine (ballistics, guns, armor pen, physics)
  mod/           Horizon native mod bundle
    api/         Mod API crate (Hooks, HUD, sensors, lock/flare, thermal goggles, weapons)
    *.rs         Horizon mixin helpers (vehicle defs, world bridge, driving, rendering, machines)
    horizon-mixin.toml
    content/     Content pack (items, 3D models, textures, sounds, recipes, EN/TR lang)
  tools/         Asset converters, sync-engine.sh, and Horizon packager (package.sh)
```

```bash
# Run engine unit tests (100 tests)
cd sbw-horizon/engine && cargo test

# Sync engine -> mod and build .hmod, .hnmod, and installer .zip in dist/
bash sbw-horizon/tools/sync-engine.sh
bash sbw-horizon/tools/package.sh
```

---

## Credits & Copyright

- **Superb Warfare** © Mercurows and contributors (<https://github.com/Mercurows/SuperbWarfare>). Models, textures, and sounds under `sbw-horizon/mod/content/` are converted from the original mod and remain the property of their authors. This project is strictly non-commercial; copyright holders may open an issue for immediate removal of any assets.
- **Horizon** © its respective developers. This repository does not contain or patch Horizon's source code; all extensions use Horizon's native mixin system.
- The original `.jar` file is not included in this repository.
