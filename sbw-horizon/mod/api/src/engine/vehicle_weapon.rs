// Arac silahlari (veri tabanli) ve top mermisi zirh delme mantigi. Saf Rust, `super::` kullanmaz:
// mod tarafinda `sbw_vehicle_weapon` modulu olarak da derlenir (koltuk/silah secimi icin, bkz. sync-engine.sh).
// Sayilar: kayitlar/27 (tablo "KARA zirhli araclar") ve CannonShellEntity.kt (AP delme).

pub const W_HMG: u8 = 1;
pub const W_TOW: u8 = 2;
pub const W_ROCKET: u8 = 3;
/// T-90A topu: AP -> HE -> APFSDS -> Sarapnel.
pub const W_CANNON_T90: u8 = 4;
/// Eş eksenli makineli (RifleAmmo 9.5).
pub const W_COAX_MG: u8 = 5;
/// Komutan .50 (PassengerMachineGun, HeavyAmmo 40).
pub const W_COMMANDER_MG: u8 = 6;
/// V tusu duman atici (koltuk listesinde yer almaz).
pub const W_SMOKE: u8 = 7;
/// M1A2 120 mm topu: AP -> HE -> APFSDS -> Sarapnel.
pub const W_CANNON_M1A2: u8 = 8;
/// ZTZ-99A 125 mm topu: AP -> HE -> APFSDS -> Sarapnel.
pub const W_CANNON_ZTZ99A: u8 = 9;
/// BMP-2 30mm 2A42 otomatik topu: AP -> HE -> Sarapnel (600 RPM).
pub const W_AUTOCANNON_30MM: u8 = 10;
/// Bradley / LAV-25 25mm Bushmaster otomatik topu: AP -> HE -> Sarapnel (250 RPM).
pub const W_AUTOCANNON_25MM: u8 = 11;
/// LAV-150 20mm otomatik topu: AP -> HE -> Sarapnel (300 RPM).
pub const W_AUTOCANNON_20MM: u8 = 12;
/// LAV-AD 25mm GAU-12 Hava Savunma topu (1200 RPM).
pub const W_AUTOCANNON_25MM_AA: u8 = 13;
/// YX-100 agir ana topu: AP -> HE -> APFSDS -> Sarapnel.
pub const W_CANNON_YX100: u8 = 14;
/// AH-6 Little Bird 7.62mm Minigun (1200 RPM).
pub const W_AH6_MINIGUN: u8 = 15;
/// A-10A / J-16 30mm GAU-8 Avenger (1800 RPM).
pub const W_GAU8_30MM: u8 = 16;
/// PLZ-05 / FH-77BW 155mm Obüs (AP / HE / APFSDS).
pub const W_HOWITZER_155MM: u8 = 17;
/// Prism Tank Prizma Lazeri.
pub const W_PRISM_LASER: u8 = 18;
/// Serbest dususlu 500 lb ucak bombasi (MK-82: A-10A, J-16, Ju-87, KV-16).
pub const W_BOMB_MK82: u8 = 19;
/// Agir 2000 lb ucak/zeplin bombasi (MK-84 / Kirov).
pub const W_BOMB_MK84: u8 = 20;
/// Kilitli havadan-karaya fuze (AGM-65 Maverick / KH-39: A-10A, J-16, Mi-28).
pub const W_LOCK_AGM65: u8 = 21;
/// Kilitli hava savunma fuzesi (FIM-92 Stinger / R-73: LAV-AD, J-16, Happiest Ghast).
pub const W_LOCK_FIM92: u8 = 22;
/// Hava araci karsi tedbiri (Flare / Chaff, [V] tusu).
pub const W_FLARE: u8 = 23;
/// YX-100 3. koltuk Suru Dron (Swarm Drone).
pub const W_SWARM_DRONE: u8 = 24;
/// BMP-2 / Bradley yolcu ates deligi makineli tufegi.
pub const W_PORT_MG: u8 = 25;
/// Havan topu dolayli atis mermisi.
pub const W_MORTAR_SHELL: u8 = 26;
/// Annihilator super topu.
pub const W_ANNIHILATOR_CANNON: u8 = 27;
/// Waveforce Tower dalga kuvveti isini.
pub const W_WAVEFORCE_BEAM: u8 = 28;
/// AC-130H 40mm Bofors otomatik topu.
pub const W_BOFORS_40MM: u8 = 29;
/// AC-130H 105mm M102 obusu.
pub const W_M102_105MM: u8 = 30;
/// Type-63 cok namlulu roketatar (16 tup).
pub const W_MLRS: u8 = 31;
/// Katastrofik Bomba (MK-84 Agir Bomba'nin 20 kati gucte, 30 sn varis).
pub const W_BOMB_CATASTROPHIC: u8 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponKind {
    /// Otomatik makineli (`rpm`, mermi `ammo[0]`).
    Gun,
    /// Top: secilebilir mermi turleri, doldurma suresi.
    Cannon,
    /// Otomatik top (ZMA/ZPT): `rpm` ile seri ates + secilebilir mermi turleri (AP/HE/Sarapnel).
    AutoCannon,
    /// Tel guduemlu fuze (TOW).
    WireMissile,
    /// Roket salvosu (`mag_size` tup; pikap 12, Type-63 16).
    Rocket,
    /// 8'li duman yelpazesi.
    Smoke,
    /// Serbest dususlu ucak/zeplin bombasi.
    Bomb,
    /// Kilitli fuze (air=hava hedefleri, ground=kara hedefleri).
    LockMissile { air: bool, ground: bool },
    /// Hava araci karsi tedbiri (Flare/Chaff).
    Flare,
    /// YX-100 3. koltuk suru dronu.
    SwarmDrone,
    /// Havan topu dolayli yuksek kavisli atis.
    Mortar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellKind {
    /// Mermi: makineli.
    Bullet,
    /// Zirh delen (blok baslarina `ap_durability` harcar).
    Ap,
    /// Carpinca patlar.
    He,
    /// Kinetik, AP gibi deler.
    Apfsds,
    /// Sarapnel: `pellets` adet saçma.
    Grape,
}

impl ShellKind {
    pub fn pierces(self) -> bool {
        matches!(self, Self::Ap | Self::Apfsds)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmmoDef {
    pub name: &'static str,
    /// Mermi esyasi (kural 7: ilk surumde sinirsiz; ileride tuketim).
    pub item: &'static str,
    pub shell: ShellKind,
    pub damage: f32,
    pub explosion_damage: f32,
    pub explosion_radius: f32,
    /// Blok/tick.
    pub velocity: f32,
    pub gravity: f32,
    /// Tick.
    pub life: u32,
    pub ap_durability: f32,
    /// Sapma (derece).
    pub spread: f32,
    pub pellets: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponDef {
    pub id: u8,
    pub name: &'static str,
    pub kind: WeaponKind,
    pub rpm: f32,
    /// Zirhi yok sayan oran (Gun).
    pub bypass_armor: f32,
    pub reload_ticks: u32,
    pub zoom: f32,
    pub fire_sound: &'static str,
    pub reload_sound: &'static str,
    pub ammo: &'static [AmmoDef],
    /// Sarjor kapasitesi (0 = sarjorsuz / tekli).
    pub mag_size: u16,
    /// Atis basina namlu isinmasi (0.0 = isinmaz, >=100 asiri isinma).
    pub heat_per_shot: f32,
    /// Tick basina soguma.
    pub cool_per_tick: f32,
}

const fn bullet(name: &'static str, damage: f32, velocity: f32, spread: f32) -> AmmoDef {
    AmmoDef {
        name, item: "", shell: ShellKind::Bullet, damage, explosion_damage: 0.0, explosion_radius: 0.0,
        velocity, gravity: 0.0, life: 0, ap_durability: 0.0, spread, pellets: 1,
    }
}

// Top mermileri: T-90A (kayit 27; APFSDS kullanici karari 2026-12-07: Dmg 1300, V 40, ApDur 220, g 0.01, patlama 15/2).
static T90_SHELLS: [AmmoDef; 4] = [
    AmmoDef {
        name: "AP", item: "sbw:large_shell_ap", shell: ShellKind::Ap, damage: 700.0, explosion_damage: 80.0,
        explosion_radius: 4.0, velocity: 20.0, gravity: 0.03, life: 50, ap_durability: 100.0, spread: 0.02, pellets: 1,
    },
    AmmoDef {
        name: "HE", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 250.0, explosion_damage: 120.0,
        explosion_radius: 10.0, velocity: 17.0, gravity: 0.03, life: 50, ap_durability: 0.0, spread: 0.02, pellets: 1,
    },
    AmmoDef {
        name: "APFSDS", item: "sbw:large_shell_apfsds", shell: ShellKind::Apfsds, damage: 1300.0, explosion_damage: 15.0,
        explosion_radius: 2.0, velocity: 40.0, gravity: 0.01, life: 35, ap_durability: 220.0, spread: 0.01, pellets: 1,
    },
    AmmoDef {
        name: "Sarapnel", item: "sbw:large_shell_gs", shell: ShellKind::Grape, damage: 36.0, explosion_damage: 0.0,
        explosion_radius: 0.0, velocity: 15.0, gravity: 0.03, life: 50, ap_durability: 0.0, spread: 5.0, pellets: 18,
    },
];
static HMG_AMMO: [AmmoDef; 1] = [bullet("12.7 mm", 40.0, 25.0, 0.25)];
static COAX_AMMO: [AmmoDef; 1] = [bullet("7.62 mm", 9.5, 30.0, 0.5)];
static NO_AMMO: [AmmoDef; 0] = [];

/// Roket turleri (N ile doner). Yuk etkisi (yangin/zehir/duman/korluk, 2 dk) mod tarafinda `item`'dan secilir.
const fn rocket(name: &'static str, item: &'static str, explosion_damage: f32, explosion_radius: f32, damage: f32) -> AmmoDef {
    AmmoDef {
        name, item, shell: ShellKind::He, damage, explosion_damage, explosion_radius,
        velocity: 10.0, gravity: 0.05, life: 200, ap_durability: 0.0, spread: 0.5, pellets: 1,
    }
}
static ROCKET_AMMO: [AmmoDef; 5] = [
    rocket("HE Roket", "sbw:rpg_rocket_standard", 100.0, 5.0, 500.0),
    rocket("Yakici", "sbw:rocket_incendiary", 60.0, 4.0, 200.0),
    rocket("Zehirli", "sbw:rocket_poison", 50.0, 3.5, 150.0),
    rocket("Duman", "sbw:rocket_smoke", 5.0, 1.5, 30.0),
    rocket("Korluk", "sbw:rocket_flash", 0.0, 0.0, 0.0),
];

static AC30_SHELLS: [AmmoDef; 3] = [
    AmmoDef {
        name: "AP", item: "sbw:small_shell_ap", shell: ShellKind::Ap, damage: 45.0, explosion_damage: 8.0,
        explosion_radius: 2.0, velocity: 28.0, gravity: 0.02, life: 40, ap_durability: 35.0, spread: 0.25, pellets: 1,
    },
    AmmoDef {
        name: "HE", item: "sbw:small_shell_he", shell: ShellKind::He, damage: 12.0, explosion_damage: 14.0,
        explosion_radius: 5.0, velocity: 24.0, gravity: 0.025, life: 40, ap_durability: 0.0, spread: 0.3, pellets: 1,
    },
    AmmoDef {
        name: "Sarapnel", item: "sbw:small_shell_gs", shell: ShellKind::Grape, damage: 12.0, explosion_damage: 0.0,
        explosion_radius: 0.0, velocity: 20.0, gravity: 0.03, life: 35, ap_durability: 0.0, spread: 3.5, pellets: 7,
    },
];
static AC25_SHELLS: [AmmoDef; 3] = [
    AmmoDef {
        name: "AP", item: "sbw:small_shell_ap", shell: ShellKind::Ap, damage: 65.0, explosion_damage: 8.0,
        explosion_radius: 2.0, velocity: 30.0, gravity: 0.02, life: 40, ap_durability: 45.0, spread: 0.2, pellets: 1,
    },
    AmmoDef {
        name: "HE", item: "sbw:small_shell_he", shell: ShellKind::He, damage: 15.0, explosion_damage: 18.0,
        explosion_radius: 5.0, velocity: 25.0, gravity: 0.025, life: 40, ap_durability: 0.0, spread: 0.25, pellets: 1,
    },
    AmmoDef {
        name: "Sarapnel", item: "sbw:small_shell_gs", shell: ShellKind::Grape, damage: 16.0, explosion_damage: 0.0,
        explosion_radius: 0.0, velocity: 20.0, gravity: 0.03, life: 35, ap_durability: 0.0, spread: 3.5, pellets: 8,
    },
];
static AC20_SHELLS: [AmmoDef; 3] = [
    AmmoDef {
        name: "AP", item: "sbw:small_shell_ap", shell: ShellKind::Ap, damage: 45.0, explosion_damage: 6.0,
        explosion_radius: 2.0, velocity: 28.0, gravity: 0.02, life: 40, ap_durability: 30.0, spread: 0.25, pellets: 1,
    },
    AmmoDef {
        name: "HE", item: "sbw:small_shell_he", shell: ShellKind::He, damage: 13.0, explosion_damage: 14.0,
        explosion_radius: 4.0, velocity: 24.0, gravity: 0.025, life: 40, ap_durability: 0.0, spread: 0.3, pellets: 1,
    },
    AmmoDef {
        name: "Sarapnel", item: "sbw:small_shell_gs", shell: ShellKind::Grape, damage: 12.0, explosion_damage: 0.0,
        explosion_radius: 0.0, velocity: 20.0, gravity: 0.03, life: 35, ap_durability: 0.0, spread: 3.5, pellets: 8,
    },
];
static AA25_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "25mm AA", item: "sbw:small_shell_he", shell: ShellKind::He, damage: 20.0, explosion_damage: 2.0,
        explosion_radius: 1.5, velocity: 32.0, gravity: 0.01, life: 45, ap_durability: 0.0, spread: 0.4, pellets: 1,
    },
];
static YX100_SHELLS: [AmmoDef; 4] = [
    AmmoDef {
        name: "AP", item: "sbw:large_shell_ap", shell: ShellKind::Ap, damage: 1500.0, explosion_damage: 120.0,
        explosion_radius: 5.0, velocity: 22.0, gravity: 0.03, life: 55, ap_durability: 140.0, spread: 0.02, pellets: 1,
    },
    AmmoDef {
        name: "HE", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 750.0, explosion_damage: 200.0,
        explosion_radius: 11.0, velocity: 18.0, gravity: 0.03, life: 55, ap_durability: 0.0, spread: 0.02, pellets: 1,
    },
    AmmoDef {
        name: "APFSDS", item: "sbw:large_shell_apfsds", shell: ShellKind::Apfsds, damage: 1800.0, explosion_damage: 20.0,
        explosion_radius: 2.5, velocity: 42.0, gravity: 0.01, life: 40, ap_durability: 260.0, spread: 0.01, pellets: 1,
    },
    AmmoDef {
        name: "Sarapnel", item: "sbw:large_shell_gs", shell: ShellKind::Grape, damage: 48.0, explosion_damage: 0.0,
        explosion_radius: 0.0, velocity: 16.0, gravity: 0.03, life: 50, ap_durability: 0.0, spread: 5.0, pellets: 24,
    },
];
static MINIGUN_AMMO: [AmmoDef; 1] = [bullet("7.62 mm Minigun", 12.0, 32.0, 0.7)];
static GAU8_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "30mm GAU-8", item: "sbw:small_shell_ap", shell: ShellKind::Ap, damage: 32.0, explosion_damage: 12.0,
        explosion_radius: 3.0, velocity: 35.0, gravity: 0.01, life: 45, ap_durability: 40.0, spread: 0.6, pellets: 1,
    },
];
static HOWITZER_SHELLS: [AmmoDef; 3] = [
    AmmoDef {
        name: "155mm AP", item: "sbw:large_shell_ap", shell: ShellKind::Ap, damage: 1050.0, explosion_damage: 140.0,
        explosion_radius: 5.0, velocity: 18.0, gravity: 0.04, life: 80, ap_durability: 140.0, spread: 0.04, pellets: 1,
    },
    AmmoDef {
        name: "155mm HE", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 450.0, explosion_damage: 260.0,
        explosion_radius: 14.0, velocity: 16.0, gravity: 0.04, life: 80, ap_durability: 0.0, spread: 0.05, pellets: 1,
    },
    AmmoDef {
        name: "155mm Kume", item: "sbw:large_shell_gs", shell: ShellKind::Grape, damage: 45.0, explosion_damage: 0.0,
        explosion_radius: 0.0, velocity: 16.0, gravity: 0.04, life: 70, ap_durability: 0.0, spread: 4.5, pellets: 20,
    },
];
static PRISM_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "Prizma Isini", item: "", shell: ShellKind::He, damage: 350.0, explosion_damage: 72.0,
        explosion_radius: 10.0, velocity: 60.0, gravity: 0.0, life: 20, ap_durability: 0.0, spread: 0.01, pellets: 1,
    },
];
static BOMB_MK82_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "MK-82 500lb", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 1800.0, explosion_damage: 1260.0,
        explosion_radius: 36.0, velocity: 0.25, gravity: 0.055, life: 200, ap_durability: 0.0, spread: 0.2, pellets: 1,
    },
];
static BOMB_MK84_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "MK-84 2000lb", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 9600.0, explosion_damage: 6000.0,
        explosion_radius: 64.0, velocity: 0.15, gravity: 0.06, life: 240, ap_durability: 0.0, spread: 0.15, pellets: 1,
    },
];
static BOMB_CATASTROPHIC_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "Katastrofik", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 192_000.0, explosion_damage: 120_000.0,
        explosion_radius: 160.0, velocity: 0.12, gravity: 0.065, life: 280, ap_durability: 0.0, spread: 0.05, pellets: 1,
    },
];
static AGM65_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "AGM-65 / KH-39", item: "sbw:javelin_missile", shell: ShellKind::He, damage: 850.0, explosion_damage: 240.0,
        explosion_radius: 9.0, velocity: 2.2, gravity: 0.0, life: 140, ap_durability: 0.0, spread: 0.02, pellets: 1,
    },
];
static FIM92_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "FIM-92 / R-73", item: "sbw:medium_anti_air_missile", shell: ShellKind::He, damage: 450.0, explosion_damage: 140.0,
        explosion_radius: 6.0, velocity: 2.8, gravity: 0.0, life: 120, ap_durability: 0.0, spread: 0.02, pellets: 1,
    },
];
/// Sürü dron silahının dron türleri (N ile seçilir; sıra mod `DRONE_*` sabitleriyle aynı).
static SWARM_DRONE_SHELLS: [AmmoDef; 6] = [
    AmmoDef {
        // Tek atis 6 dron (mod SWARM_SIZE): dron basina dusuk hasar.
        name: "Suru Dron", item: "sbw:drone", shell: ShellKind::He, damage: 45.0, explosion_damage: 35.0,
        explosion_radius: 2.5, velocity: 1.35, gravity: 0.0, life: 400, ap_durability: 0.0, spread: 1.5, pellets: 1,
    },
    drone_kind("Kasif Dron", 4.0),
    drone_kind("360 Radar Dronu", 4.0),
    drone_kind("Jammer Dron", 4.0),
    drone_kind("Isik Dronlari", 2.0),
    drone_kind("Kamera Dronu", 0.0),
];

/// Hasarsız sensör/destek dronu (kaşif, radar, jammer, ışık, kamera); `velocity` blok/tick.
const fn drone_kind(name: &'static str, velocity: f32) -> AmmoDef {
    AmmoDef {
        name, item: "", shell: ShellKind::He, damage: 0.0, explosion_damage: 0.0, explosion_radius: 0.0,
        velocity, gravity: 0.0, life: 0, ap_durability: 0.0, spread: 0.0, pellets: 1,
    }
}
static PORT_MG_AMMO: [AmmoDef; 1] = [bullet("7.62 mm Ates Deligi", 10.5, 28.0, 0.7)];
static MORTAR_SHELLS: [AmmoDef; 2] = [
    AmmoDef {
        name: "Havan HE", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 180.0, explosion_damage: 140.0,
        explosion_radius: 8.5, velocity: 1.9, gravity: 0.055, life: 180, ap_durability: 0.0, spread: 0.35, pellets: 1,
    },
    AmmoDef {
        name: "Havan Duman", item: "sbw:m18_smoke_grenade", shell: ShellKind::He, damage: 15.0, explosion_damage: 0.0,
        explosion_radius: 0.0, velocity: 1.9, gravity: 0.055, life: 180, ap_durability: 0.0, spread: 0.35, pellets: 1,
    },
];
static ANNIHILATOR_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "Annihilator 420mm", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 2400.0, explosion_damage: 900.0,
        explosion_radius: 26.0, velocity: 26.0, gravity: 0.025, life: 90, ap_durability: 300.0, spread: 0.01, pellets: 1,
    },
];
static WAVEFORCE_SHELLS: [AmmoDef; 1] = [
    AmmoDef {
        name: "Dalga Kuvveti", item: "", shell: ShellKind::He, damage: 480.0, explosion_damage: 110.0,
        explosion_radius: 7.0, velocity: 70.0, gravity: 0.0, life: 20, ap_durability: 0.0, spread: 0.01, pellets: 1,
    },
];
static BOFORS_SHELLS: [AmmoDef; 2] = [
    AmmoDef {
        name: "40mm HE", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 110.0, explosion_damage: 75.0,
        explosion_radius: 5.5, velocity: 22.0, gravity: 0.02, life: 70, ap_durability: 0.0, spread: 0.15, pellets: 1,
    },
    AmmoDef {
        name: "40mm AP", item: "sbw:large_shell_ap", shell: ShellKind::Ap, damage: 210.0, explosion_damage: 25.0,
        explosion_radius: 2.5, velocity: 24.0, gravity: 0.02, life: 70, ap_durability: 60.0, spread: 0.12, pellets: 1,
    },
];
static M102_SHELLS: [AmmoDef; 2] = [
    AmmoDef {
        name: "105mm HE", item: "sbw:large_shell_he", shell: ShellKind::He, damage: 420.0, explosion_damage: 220.0,
        explosion_radius: 12.0, velocity: 20.0, gravity: 0.03, life: 80, ap_durability: 0.0, spread: 0.08, pellets: 1,
    },
    AmmoDef {
        name: "105mm AP", item: "sbw:large_shell_ap", shell: ShellKind::Ap, damage: 780.0, explosion_damage: 80.0,
        explosion_radius: 4.5, velocity: 24.0, gravity: 0.025, life: 80, ap_durability: 120.0, spread: 0.06, pellets: 1,
    },
];

const fn weapon_def(id: u8, name: &'static str, kind: WeaponKind, ammo: &'static [AmmoDef]) -> WeaponDef {
    WeaponDef {
        id, name, kind, rpm: 0.0, bypass_armor: 0.0, reload_ticks: 0, zoom: 2.0, fire_sound: "", reload_sound: "", ammo,
        mag_size: 0, heat_per_shot: 0.0, cool_per_tick: 0.8,
    }
}

static WEAPONS: [WeaponDef; 32] = [
    WeaponDef { rpm: 450.0, bypass_armor: 0.6, zoom: 2.5, fire_sound: "sbw:m_2_hb_fire_3p", mag_size: 100, heat_per_shot: 1.8, cool_per_tick: 0.7, ..weapon_def(W_HMG, "12.7 mm Agir Makineli", WeaponKind::Gun, &HMG_AMMO) },
    WeaponDef { reload_ticks: 150, zoom: 4.0, fire_sound: "sbw:bmp_2_missile_fire_3p", ..weapon_def(W_TOW, "TOW Fuze", WeaponKind::WireMissile, &NO_AMMO) },
    WeaponDef { reload_ticks: 100, zoom: 2.0, fire_sound: "sbw:medium_rocket_fire", mag_size: 12, ..weapon_def(W_ROCKET, "Roketatar", WeaponKind::Rocket, &ROCKET_AMMO) },
    WeaponDef { reload_ticks: 160, zoom: 2.5, fire_sound: "sbw:medium_rocket_fire", mag_size: 16, ..weapon_def(W_MLRS, "Coklu Roketatar", WeaponKind::Rocket, &ROCKET_AMMO) },
    WeaponDef {
        reload_ticks: 100, zoom: 3.0, fire_sound: "sbw:t_90a_fire_3p", reload_sound: "sbw:t_90a_reload",
        ..weapon_def(W_CANNON_T90, "125 mm Top", WeaponKind::Cannon, &T90_SHELLS)
    },
    WeaponDef { rpm: 600.0, bypass_armor: 0.3, zoom: 3.0, fire_sound: "sbw:coax_fire_1p", mag_size: 200, heat_per_shot: 1.2, cool_per_tick: 0.75, ..weapon_def(W_COAX_MG, "Es Eksenli Makineli", WeaponKind::Gun, &COAX_AMMO) },
    WeaponDef { rpm: 450.0, bypass_armor: 0.6, zoom: 2.5, fire_sound: "sbw:m_2_hb_fire_3p", mag_size: 100, heat_per_shot: 1.8, cool_per_tick: 0.7, ..weapon_def(W_COMMANDER_MG, "12.7 mm Komutan Makineli", WeaponKind::Gun, &HMG_AMMO) },
    WeaponDef { reload_ticks: 200, fire_sound: "sbw:decoy_release", ..weapon_def(W_SMOKE, "Duman", WeaponKind::Smoke, &NO_AMMO) },
    WeaponDef {
        reload_ticks: 100, zoom: 3.0, fire_sound: "sbw:m_1a_2_fire_3p", reload_sound: "sbw:m_1a_2_reload",
        ..weapon_def(W_CANNON_M1A2, "120 mm Top", WeaponKind::Cannon, &T90_SHELLS)
    },
    WeaponDef {
        reload_ticks: 100, zoom: 3.0, fire_sound: "sbw:ztz_99a_fire_3p", reload_sound: "sbw:ztz_99a_reload",
        ..weapon_def(W_CANNON_ZTZ99A, "125 mm Top", WeaponKind::Cannon, &T90_SHELLS)
    },
    WeaponDef {
        rpm: 600.0, zoom: 3.0, fire_sound: "sbw:bmp_2_cannon_fire_3p", mag_size: 60, heat_per_shot: 2.8, cool_per_tick: 0.8,
        ..weapon_def(W_AUTOCANNON_30MM, "30 mm 2A42", WeaponKind::AutoCannon, &AC30_SHELLS)
    },
    WeaponDef {
        rpm: 250.0, zoom: 3.0, fire_sound: "sbw:bradley_cannon_fire_3p", mag_size: 50, heat_per_shot: 3.2, cool_per_tick: 0.75,
        ..weapon_def(W_AUTOCANNON_25MM, "25 mm Bushmaster", WeaponKind::AutoCannon, &AC25_SHELLS)
    },
    WeaponDef {
        rpm: 300.0, zoom: 3.0, fire_sound: "sbw:lav_150_cannon_fire_3p", mag_size: 60, heat_per_shot: 2.5, cool_per_tick: 0.8,
        ..weapon_def(W_AUTOCANNON_20MM, "20 mm Top", WeaponKind::AutoCannon, &AC20_SHELLS)
    },
    WeaponDef {
        rpm: 1200.0, zoom: 3.0, fire_sound: "sbw:lav_ad_fire", mag_size: 120, heat_per_shot: 1.6, cool_per_tick: 0.9,
        ..weapon_def(W_AUTOCANNON_25MM_AA, "25 mm GAU-12 AA", WeaponKind::AutoCannon, &AA25_SHELLS)
    },
    WeaponDef {
        reload_ticks: 110, zoom: 3.5, fire_sound: "sbw:yx_100_fire_3p", reload_sound: "sbw:t_90a_reload",
        ..weapon_def(W_CANNON_YX100, "YX-100 Ana Top", WeaponKind::Cannon, &YX100_SHELLS)
    },
    WeaponDef {
        rpm: 1200.0, bypass_armor: 0.35, zoom: 2.0, fire_sound: "sbw:ah_6_cannon_fire_3p", mag_size: 200, heat_per_shot: 1.4, cool_per_tick: 0.9,
        ..weapon_def(W_AH6_MINIGUN, "7.62 mm Minigun", WeaponKind::Gun, &MINIGUN_AMMO)
    },
    WeaponDef {
        rpm: 1800.0, zoom: 2.5, fire_sound: "sbw:a_10a_fire", mag_size: 150, heat_per_shot: 1.5, cool_per_tick: 1.0,
        ..weapon_def(W_GAU8_30MM, "30 mm GAU-8", WeaponKind::AutoCannon, &GAU8_SHELLS)
    },
    WeaponDef {
        reload_ticks: 100, zoom: 4.0, fire_sound: "sbw:plz_05_fire_3p", reload_sound: "sbw:plz_05_reload",
        ..weapon_def(W_HOWITZER_155MM, "155 mm Obus", WeaponKind::Cannon, &HOWITZER_SHELLS)
    },
    WeaponDef {
        reload_ticks: 40, zoom: 3.5, fire_sound: "sbw:prism_tank_fire_high_3p", heat_per_shot: 24.0, cool_per_tick: 0.5,
        ..weapon_def(W_PRISM_LASER, "Prizma Lazeri", WeaponKind::Cannon, &PRISM_SHELLS)
    },
    WeaponDef {
        reload_ticks: 60, zoom: 1.5, fire_sound: "sbw:medium_rocket_fire", mag_size: 4,
        ..weapon_def(W_BOMB_MK82, "MK-82 Ucak Bombasi", WeaponKind::Bomb, &BOMB_MK82_SHELLS)
    },
    WeaponDef {
        reload_ticks: 90, zoom: 1.5, fire_sound: "sbw:medium_rocket_fire", mag_size: 2,
        ..weapon_def(W_BOMB_MK84, "MK-84 Agir Bomba", WeaponKind::Bomb, &BOMB_MK84_SHELLS)
    },
    WeaponDef {
        reload_ticks: 200, zoom: 1.5, fire_sound: "sbw:medium_rocket_fire", mag_size: 1,
        ..weapon_def(W_BOMB_CATASTROPHIC, "Katastrofik Bomba", WeaponKind::Bomb, &BOMB_CATASTROPHIC_SHELLS)
    },
    WeaponDef {
        reload_ticks: 110, zoom: 4.0, fire_sound: "sbw:bmp_2_missile_fire_3p", mag_size: 4,
        ..weapon_def(W_LOCK_AGM65, "AGM-65 / KH-39 Kilitli Fuze", WeaponKind::LockMissile { air: false, ground: true }, &AGM65_SHELLS)
    },
    WeaponDef {
        reload_ticks: 80, zoom: 4.0, fire_sound: "sbw:bmp_2_missile_fire_3p", mag_size: 4,
        ..weapon_def(W_LOCK_FIM92, "FIM-92 / R-73 Hava Fuzesi", WeaponKind::LockMissile { air: true, ground: false }, &FIM92_SHELLS)
    },
    WeaponDef {
        reload_ticks: 60, zoom: 1.0, fire_sound: "sbw:medium_rocket_fire",
        ..weapon_def(W_FLARE, "Flare / Chaff Karsi Tedbir", WeaponKind::Flare, &NO_AMMO)
    },
    WeaponDef {
        reload_ticks: 50, zoom: 3.0, fire_sound: "sbw:yx_100_swarm_drone_release", mag_size: 6,
        ..weapon_def(W_SWARM_DRONE, "Suru Dron", WeaponKind::SwarmDrone, &SWARM_DRONE_SHELLS)
    },
    WeaponDef {
        rpm: 550.0, bypass_armor: 0.25, zoom: 1.5, fire_sound: "sbw:m_2_hb_fire_3p", mag_size: 80, heat_per_shot: 1.5, cool_per_tick: 0.8,
        ..weapon_def(W_PORT_MG, "Yolcu Ates Deligi MG", WeaponKind::Gun, &PORT_MG_AMMO)
    },
    WeaponDef {
        reload_ticks: 45, zoom: 1.5, fire_sound: "sbw:mortar_fire", reload_sound: "sbw:mortar_load", mag_size: 1,
        ..weapon_def(W_MORTAR_SHELL, "Havan Topu", WeaponKind::Mortar, &MORTAR_SHELLS)
    },
    WeaponDef {
        reload_ticks: 180, zoom: 4.5, fire_sound: "sbw:annihilator_fire_3p", reload_sound: "sbw:plz_05_reload", mag_size: 1,
        ..weapon_def(W_ANNIHILATOR_CANNON, "Annihilator 420mm", WeaponKind::Cannon, &ANNIHILATOR_SHELLS)
    },
    WeaponDef {
        reload_ticks: 50, zoom: 3.5, fire_sound: "sbw:waveforce_tower_fire", heat_per_shot: 28.0, cool_per_tick: 0.6,
        ..weapon_def(W_WAVEFORCE_BEAM, "Dalga Kuvveti Isini", WeaponKind::Cannon, &WAVEFORCE_SHELLS)
    },
    WeaponDef {
        rpm: 150.0, bypass_armor: 0.55, zoom: 4.0, fire_sound: "sbw:a_10a_fire", mag_size: 40, heat_per_shot: 4.5, cool_per_tick: 0.7,
        ..weapon_def(W_BOFORS_40MM, "40mm Bofors", WeaponKind::AutoCannon, &BOFORS_SHELLS)
    },
    WeaponDef {
        reload_ticks: 85, zoom: 4.5, fire_sound: "sbw:plz_05_fire_3p", reload_sound: "sbw:plz_05_reload", mag_size: 1,
        ..weapon_def(W_M102_105MM, "105mm M102 Obus", WeaponKind::Cannon, &M102_SHELLS)
    },
];

pub fn weapon(id: u8) -> Option<&'static WeaponDef> {
    WEAPONS.iter().find(|w| w.id == id)
}

/// Sonraki mermi turu (N tusu): AP -> HE -> APFSDS -> Sarapnel -> AP.
pub fn next_ammo(weapon: &WeaponDef, current: usize) -> usize {
    if weapon.ammo.is_empty() { 0 } else { (current + 1) % weapon.ammo.len() }
}

// --- AP zirh delme (CannonShellEntity.afterHitBlock) ---

/// Bir blok hakkinda delme icin gereken bilgi (mod tarafi Horizon `StateFacts`'tan doldurur).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockPierce {
    /// `defaultDestroyTime`; -1 = kirilamaz.
    pub hardness: f32,
    /// `canOcclude()` veya cam.
    pub occludes: bool,
    /// Ses turu STONE.
    pub stone: bool,
    /// Ses turu METAL / COPPER / NETHERITE_BLOCK.
    pub metal: bool,
}

/// Delme maliyeti: oklude eden blok 5+sertlik (tam sayi), tas +5, metal/bakir/netherit +25. Kirilamaz blok: None.
pub fn pierce_cost(b: &BlockPierce) -> Option<f32> {
    if b.hardness < 0.0 {
        return None;
    }
    let mut cost = 0.0;
    if b.occludes {
        cost += 5.0 + b.hardness.trunc();
    }
    if b.stone {
        cost += 5.0;
    }
    if b.metal {
        cost += 25.0;
    }
    Some(cost)
}

/// Blok basina hiz/hasar carpani `0.95 - sertlik/100` (sertlik 0..1 kirpilir; negatif olmasin diye en az 0.05).
pub fn pierce_resistance(hardness: f32) -> f32 {
    (0.95 - (hardness / 100.0).clamp(0.0, 1.0)).max(0.05)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PierceState {
    pub durability: f32,
    /// Biriken carpan: hiz, hasar, patlama hasari ve yaricapi bununla olceklenir.
    pub scale: f32,
}

impl PierceState {
    pub fn new(durability: f32) -> Self {
        Self { durability, scale: 1.0 }
    }
}

pub enum PierceCell {
    /// Hava, sivi, bitki: engel degil.
    Pass,
    Block(BlockPierce),
}

#[derive(Debug, PartialEq)]
pub struct PierceOutcome {
    /// Kirilacak bloklar (gecis sirasiyla).
    pub destroyed: Vec<[i32; 3]>,
    /// Isinin bittigi nokta (patlama noktasi ya da ucusun devami).
    pub end: [f64; 3],
    /// true: mermi durdu, `end`'de patlar. false: delip cikti, ucusa devam eder.
    pub stopped: bool,
}

const MARCH_STEPS: usize = 30;
const MARCH_STEP: f64 = 0.5;

/// Vurulan blok yuzunden (`start`) `dir` boyunca 0.5'lik adimlarla (en cok 30) ilerler; her yeni blokta maliyeti
/// `durability`'den dusurur ve hiz carpanini biriktirir. Yetmezse ya da kirilamaz blokta durur.
pub fn pierce_march(
    state: &mut PierceState,
    start: [f64; 3],
    dir: [f64; 3],
    mut lookup: impl FnMut([i32; 3]) -> PierceCell,
) -> PierceOutcome {
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-9);
    let d = [dir[0] / len, dir[1] / len, dir[2] / len];
    let mut ray = [start[0] + d[0] * 0.01, start[1] + d[1] * 0.01, start[2] + d[2] * 0.01];
    let advance = |r: &mut [f64; 3]| (0..3).for_each(|i| r[i] += d[i] * MARCH_STEP);
    let mut seen: Vec<[i32; 3]> = Vec::new();
    let mut destroyed = Vec::new();
    for _ in 0..MARCH_STEPS {
        if state.durability <= 0.0 {
            return PierceOutcome { destroyed, end: ray, stopped: true };
        }
        let cell = [ray[0].floor() as i32, ray[1].floor() as i32, ray[2].floor() as i32];
        if seen.contains(&cell) {
            advance(&mut ray);
            continue;
        }
        seen.push(cell);
        let PierceCell::Block(block) = lookup(cell) else {
            advance(&mut ray);
            continue;
        };
        match pierce_cost(&block) {
            Some(cost) if state.durability >= cost => {
                state.durability -= cost;
                state.scale *= pierce_resistance(block.hardness);
                destroyed.push(cell);
            }
            _ => return PierceOutcome { destroyed, end: ray, stopped: true },
        }
        advance(&mut ray);
    }
    PierceOutcome { destroyed, end: ray, stopped: false }
}

// --- Arac silahi sarjor / namlu isinmasi ---

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponHeatMag {
    /// 0..=100 namlu sicakligi.
    pub heat: f32,
    pub overheated: bool,
    /// Kalan sarjor mermisi (None = henuz baslatilmadi -> mag_size ile dolar).
    pub mag: Option<u16>,
    /// Sarjor doldurma sayaci (tick).
    pub reload_left: u32,
}

impl WeaponHeatMag {
    pub fn tick(&mut self, def: &WeaponDef) {
        if self.heat > 0.0 {
            let cool = if self.overheated { def.cool_per_tick * 1.35 } else { def.cool_per_tick };
            self.heat = (self.heat - cool).max(0.0);
            if self.overheated && self.heat <= 25.0 {
                self.overheated = false;
            }
        }
        if self.reload_left > 0 {
            self.reload_left -= 1;
            if self.reload_left == 0 && def.mag_size > 0 {
                self.mag = Some(def.mag_size);
            }
        }
    }

    pub fn can_fire(&self, def: &WeaponDef, unlimited: bool) -> bool {
        if self.overheated {
            return false;
        }
        if unlimited || def.mag_size == 0 {
            return true;
        }
        if self.reload_left > 0 {
            return false;
        }
        self.mag.unwrap_or(def.mag_size) > 0
    }

    pub fn on_fire(&mut self, def: &WeaponDef, unlimited: bool) {
        if def.heat_per_shot > 0.0 {
            self.heat = (self.heat + def.heat_per_shot).min(100.0);
            if self.heat >= 100.0 {
                self.overheated = true;
            }
        }
        if !unlimited && def.mag_size > 0 {
            let cur = self.mag.unwrap_or(def.mag_size);
            let next = cur.saturating_sub(1);
            self.mag = Some(next);
            if next == 0 {
                self.reload_left = def.reload_ticks.max(40);
            }
        }
    }
}

// --- Parca bazli arac zirhi / OBB bolge hasari ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorZone {
    FrontHull,
    SideHull,
    RearEngine,
    Turret,
    TrackOrWheel,
    TopDeck,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorHitResult {
    pub zone: ArmorZone,
    /// Hasar carpani (or. on zirh 0.65, arka motor 1.55, palet 0.85).
    pub multiplier: f32,
    /// Palet/tekerlek hasari (hiz dusurme tetikler).
    pub track_damage: bool,
    /// Motor hasari (duman/yavaslama tetikler).
    pub engine_damage: bool,
    /// Taret hasari (donus yavaslatma tetikler).
    pub turret_damage: bool,
}

/// Isabet noktasini arac yerel koordinatina (yaw ile) cevirip zirh bolgesini ve hasar carpanini hesaplar.
pub fn evaluate_armor_hit(
    vehicle_pos: [f64; 3],
    vehicle_yaw_deg: f32,
    half_width: f64,
    half_length: f64,
    height: f64,
    hit_pos: [f64; 3],
) -> ArmorHitResult {
    let dx = hit_pos[0] - vehicle_pos[0];
    let dy = hit_pos[1] - vehicle_pos[1];
    let dz = hit_pos[2] - vehicle_pos[2];
    let rad = f64::from(vehicle_yaw_deg).to_radians();
    let (sin_y, cos_y) = rad.sin_cos();
    // Arac ileri vektoru (-sin, cos), sag vektoru (cos, sin)
    let local_z = -dx * sin_y + dz * cos_y;
    let local_x = dx * cos_y + dz * sin_y;

    let hw = half_width.max(0.5);
    let hl = half_length.max(0.5);
    let h = height.max(0.8);

    // Ust kule / taret bolgesi (ust %35)
    if dy > h * 0.65 {
        if dy > h * 0.92 {
            return ArmorHitResult { zone: ArmorZone::TopDeck, multiplier: 1.35, track_damage: false, engine_damage: false, turret_damage: false };
        }
        return ArmorHitResult { zone: ArmorZone::Turret, multiplier: 0.9, track_damage: false, engine_damage: false, turret_damage: true };
    }
    // Alt yan palet / tekerlek bolgesi (alt %35 ve kenar)
    if dy < h * 0.35 && local_x.abs() > hw * 0.65 {
        return ArmorHitResult { zone: ArmorZone::TrackOrWheel, multiplier: 0.85, track_damage: true, engine_damage: false, turret_damage: false };
    }
    // Arka motor bolgesi (local_z < -0.55 * half_length)
    if local_z < -hl * 0.55 {
        return ArmorHitResult { zone: ArmorZone::RearEngine, multiplier: 1.55, track_damage: false, engine_damage: true, turret_damage: false };
    }
    // On zirh (local_z > 0.55 * half_length)
    if local_z > hl * 0.55 {
        return ArmorHitResult { zone: ArmorZone::FrontHull, multiplier: 0.65, track_damage: false, engine_damage: false, turret_damage: false };
    }
    ArmorHitResult { zone: ArmorZone::SideHull, multiplier: 1.05, track_damage: false, engine_damage: false, turret_damage: false }
}

/// Arac zirh seviyesi: Dusuk (tasiyici/hafif), Orta (hava savunma/ZMA/ucak/heli), Yuksek (tank).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ArmorTier {
    #[default]
    Low = 0,
    Medium = 1,
    High = 2,
}

/// Muhimmat delis ve yuksek zirh hasar sinifi.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum PenetrationClass {
    /// Zayif: yalniz Dusuk zirhi deler.
    #[default]
    Weak = 0,
    /// Orta: Dusuk ve Orta zirhi deler; Yuksek zirhi delmez.
    Medium = 1,
    /// Guclu (GAU-8 30mm): Yuksek zirhta az hasar (0.25x).
    StrongGau8 = 2,
    /// Guclu (AP fuze / roket): Yuksek zirhta az hasar (0.30x).
    StrongApMissile = 3,
    /// Guclu (AP top mermisi / 20mm AT): Yuksek zirhta az-orta hasar (0.35x).
    StrongApShell = 4,
    /// Guclu (Agir bomba / super silah / C4): Yuksek zirhta orta-alti hasar (0.45x).
    StrongHeavyBomb = 5,
    /// Guclu (APFSDS): Yuksek zirhta orta hasar (0.60x).
    StrongApfsds = 6,
}

impl PenetrationClass {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Medium,
            2 => Self::StrongGau8,
            3 => Self::StrongApMissile,
            4 => Self::StrongApShell,
            5 => Self::StrongHeavyBomb,
            6 => Self::StrongApfsds,
            _ => Self::Weak,
        }
    }
}

/// Zirh seviyesine gore delis hasar carpanini dondurur; `0.0` = delmedi (sekme).
pub fn evaluate_penetration(armor: ArmorTier, pen: PenetrationClass) -> f32 {
    match armor {
        ArmorTier::Low => 1.0,
        ArmorTier::Medium => match pen {
            PenetrationClass::Weak => 0.0,
            _ => 1.0,
        },
        ArmorTier::High => match pen {
            PenetrationClass::Weak | PenetrationClass::Medium => 0.0,
            PenetrationClass::StrongGau8 => 0.25,
            PenetrationClass::StrongApMissile => 0.30,
            PenetrationClass::StrongApShell => 0.35,
            PenetrationClass::StrongHeavyBomb => 0.45,
            PenetrationClass::StrongApfsds => 0.60,
        },
    }
}

/// Arac silahi + mermi turu icin delis sinifi.
pub fn vehicle_weapon_penetration(weapon_id: u8, shell: ShellKind, ammo_item: &str) -> PenetrationClass {
    if shell == ShellKind::Grape {
        return PenetrationClass::Weak;
    }
    match weapon_id {
        W_COAX_MG | W_PORT_MG | W_AH6_MINIGUN | W_SMOKE | W_FLARE => PenetrationClass::Weak,
        W_HMG | W_COMMANDER_MG | W_AUTOCANNON_20MM | W_AUTOCANNON_25MM | W_AUTOCANNON_30MM
        | W_AUTOCANNON_25MM_AA | W_LOCK_FIM92 | W_SWARM_DRONE => PenetrationClass::Medium,
        W_MORTAR_SHELL => {
            if ammo_item.contains("smoke") { PenetrationClass::Weak } else { PenetrationClass::Medium }
        }
        W_GAU8_30MM => PenetrationClass::StrongGau8,
        W_TOW | W_LOCK_AGM65 => PenetrationClass::StrongApMissile,
        W_ROCKET | W_MLRS => {
            if ammo_item.contains("smoke") || ammo_item.contains("flash") {
                PenetrationClass::Weak
            } else if ammo_item.contains("incendiary") || ammo_item.contains("poison") {
                PenetrationClass::Medium
            } else {
                PenetrationClass::StrongApMissile
            }
        }
        W_BOFORS_40MM | W_M102_105MM | W_CANNON_T90 | W_CANNON_M1A2 | W_CANNON_ZTZ99A
        | W_CANNON_YX100 | W_HOWITZER_155MM => match shell {
            ShellKind::Apfsds => PenetrationClass::StrongApfsds,
            ShellKind::Ap => PenetrationClass::StrongApShell,
            ShellKind::He => PenetrationClass::Medium,
            _ => PenetrationClass::Weak,
        },
        W_BOMB_MK82 | W_BOMB_MK84 | W_BOMB_CATASTROPHIC | W_ANNIHILATOR_CANNON | W_PRISM_LASER | W_WAVEFORCE_BEAM => {
            PenetrationClass::StrongHeavyBomb
        }
        _ => PenetrationClass::Weak,
    }
}

/// Piyade silahi kimligi (`sbw:awm` veya `awm`) icin delis sinifi.
pub fn infantry_gun_penetration(gun_id: &str) -> PenetrationClass {
    let id = gun_id.rsplit(':').next().unwrap_or(gun_id);
    match id {
        "ntw_20" => PenetrationClass::StrongApShell,
        "rpg" | "javelin" => PenetrationClass::StrongApMissile,
        "awm" | "m_98b" | "k_98" | "mosin_nagant" | "svd" | "hunting_rifle" | "sentinel"
        | "m_2_hb" | "m_79" | "igla_9k38" | "secondary_cataclysm" | "super_star_shooter" => {
            PenetrationClass::Medium
        }
        _ => PenetrationClass::Weak,
    }
}

/// Firlatici / bomba (`OrdnanceKind as u8`) icin delis sinifi.
pub fn ordnance_penetration(ord_kind_u8: u8) -> PenetrationClass {
    match ord_kind_u8 {
        0 | 1 | 4 => PenetrationClass::StrongApMissile, // RocketTbg, RocketStandard, JavelinMissile
        2 | 3 | 5 => PenetrationClass::Medium,          // Grenade40mm, IglaMissile, SuperStar
        _ => PenetrationClass::Weak,                    // HandGrenade, RgoGrenade, SmokeGrenade
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stone() -> BlockPierce {
        BlockPierce { hardness: 1.5, occludes: true, stone: true, metal: false }
    }

    #[test]
    fn t90_cannon_cycles_ap_he_apfsds_grapeshot() {
        let w = weapon(W_CANNON_T90).unwrap();
        let names: Vec<_> = w.ammo.iter().map(|a| a.name).collect();
        assert_eq!(names, ["AP", "HE", "APFSDS", "Sarapnel"]);
        let order: Vec<usize> = (0..5).scan(0, |i, _| { let c = *i; *i = next_ammo(w, *i); Some(c) }).collect();
        assert_eq!(order, [0, 1, 2, 3, 0]);
        assert_eq!(w.kind, WeaponKind::Cannon);
        assert_eq!(w.reload_ticks, 100);
    }

    #[test]
    fn apfsds_numbers_follow_the_decision() {
        let a = &weapon(W_CANNON_T90).unwrap().ammo[2];
        assert_eq!((a.damage, a.velocity, a.ap_durability, a.gravity), (1300.0, 40.0, 220.0, 0.01));
        assert_eq!((a.explosion_damage, a.explosion_radius), (15.0, 2.0));
        assert!(a.shell.pierces() && !weapon(W_CANNON_T90).unwrap().ammo[1].shell.pierces());
        let g = &weapon(W_CANNON_T90).unwrap().ammo[3];
        assert_eq!((g.pellets, g.damage), (18, 36.0));
    }

    #[test]
    fn vehicle_guns_and_seats_weapons_exist() {
        for id in [W_HMG, W_TOW, W_ROCKET, W_CANNON_T90, W_COAX_MG, W_COMMANDER_MG, W_SMOKE] {
            assert_eq!(weapon(id).unwrap().id, id);
        }
        assert_eq!(next_ammo(weapon(W_HMG).unwrap(), 0), 0);
        assert!(weapon(99).is_none());
    }

    #[test]
    fn pierce_cost_rules() {
        // taş: 5 + 1 (1.5 -> 1) + 5
        assert_eq!(pierce_cost(&stone()), Some(11.0));
        // demir blok: 5 + 5 + 25
        assert_eq!(pierce_cost(&BlockPierce { hardness: 5.0, occludes: true, stone: false, metal: true }), Some(35.0));
        // toprak: 5 + 0
        assert_eq!(pierce_cost(&BlockPierce { hardness: 0.5, occludes: true, stone: false, metal: false }), Some(5.0));
        // yaprak (oklude etmez, ses tas degil): bedava
        assert_eq!(pierce_cost(&BlockPierce { hardness: 0.2, occludes: false, stone: false, metal: false }), Some(0.0));
        assert_eq!(pierce_cost(&BlockPierce { hardness: -1.0, occludes: true, stone: false, metal: false }), None);
        assert!((pierce_resistance(1.5) - 0.935).abs() < 1e-6);
        assert!(pierce_resistance(200.0) >= 0.05);
    }

    #[test]
    fn ap_pierces_until_durability_runs_out() {
        // 100 dayanikliligin AP'si 11'lik taş duvari 9 blok delip 10.'da durur (9*11=99, kalan 1 < 11).
        let mut s = PierceState::new(100.0);
        let out = pierce_march(&mut s, [0.0, 0.5, 0.5], [1.0, 0.0, 0.0], |_| PierceCell::Block(stone()));
        assert_eq!(out.destroyed.len(), 9);
        assert!(out.stopped);
        assert!((s.durability - 1.0).abs() < 1e-5);
        assert!((s.scale - 0.935f32.powi(9)).abs() < 1e-4);
        assert_eq!(out.destroyed[0], [0, 0, 0]);
    }

    #[test]
    fn apfsds_goes_through_what_ap_cannot_and_air_is_free() {
        // 3 blok demir (35'er): AP(100) 2 deler 3.'de durur; APFSDS(220) hepsini deler ve devam eder.
        let iron = BlockPierce { hardness: 5.0, occludes: true, stone: false, metal: true };
        let wall = |c: [i32; 3]| if (2..5).contains(&c[0]) { PierceCell::Block(iron) } else { PierceCell::Pass };
        let mut ap = PierceState::new(100.0);
        let o = pierce_march(&mut ap, [0.0, 0.5, 0.5], [1.0, 0.0, 0.0], wall);
        assert_eq!((o.destroyed.len(), o.stopped), (2, true));
        let mut sabot = PierceState::new(220.0);
        let o = pierce_march(&mut sabot, [0.0, 0.5, 0.5], [1.0, 0.0, 0.0], wall);
        assert_eq!((o.destroyed.len(), o.stopped), (3, false));
        assert!(o.end[0] > 10.0);
        // kirilamaz blok durdurur
        let mut s = PierceState::new(500.0);
        let o = pierce_march(&mut s, [0.0, 0.5, 0.5], [1.0, 0.0, 0.0], |_| {
            PierceCell::Block(BlockPierce { hardness: -1.0, occludes: true, stone: true, metal: false })
        });
        assert!(o.stopped && o.destroyed.is_empty());
    }

    #[test]
    fn new_weapons_heat_mag_and_armor_zones() {
        for id in [
            W_BOMB_MK82, W_BOMB_MK84, W_LOCK_AGM65, W_LOCK_FIM92, W_FLARE,
            W_SWARM_DRONE, W_PORT_MG, W_MORTAR_SHELL, W_ANNIHILATOR_CANNON,
            W_WAVEFORCE_BEAM, W_BOFORS_40MM, W_M102_105MM,
        ] {
            assert_eq!(weapon(id).unwrap().id, id);
        }
        let gau = weapon(W_GAU8_30MM).unwrap();
        let mut hm = WeaponHeatMag::default();
        for _ in 0..70 {
            if hm.can_fire(gau, false) {
                hm.on_fire(gau, false);
            }
        }
        assert!(hm.overheated, "GAU-8 uzun atista asiri isinmali");
        assert!(!hm.can_fire(gau, true), "asiri isininca sinirsiz modda bile durmali");
        for _ in 0..100 {
            hm.tick(gau);
        }
        assert!(!hm.overheated, "soguyunca tekrar ates edebilmeli");

        let front = evaluate_armor_hit([0.0, 0.0, 0.0], 0.0, 2.0, 4.0, 2.5, [0.0, 1.0, 3.0]);
        assert_eq!(front.zone, ArmorZone::FrontHull);
        assert!(front.multiplier < 1.0);
        let rear = evaluate_armor_hit([0.0, 0.0, 0.0], 0.0, 2.0, 4.0, 2.5, [0.0, 1.0, -3.0]);
        assert_eq!(rear.zone, ArmorZone::RearEngine);
        assert!(rear.engine_damage && rear.multiplier > 1.4);
        let track = evaluate_armor_hit([0.0, 0.0, 0.0], 0.0, 2.0, 4.0, 2.5, [1.8, 0.4, 0.0]);
        assert_eq!(track.zone, ArmorZone::TrackOrWheel);
        assert!(track.track_damage);
    }

    #[test]
    fn armor_tier_penetration_rules() {
        // Zayif yalniz Low deler.
        assert_eq!(evaluate_penetration(ArmorTier::Low, PenetrationClass::Weak), 1.0);
        assert_eq!(evaluate_penetration(ArmorTier::Medium, PenetrationClass::Weak), 0.0);
        assert_eq!(evaluate_penetration(ArmorTier::High, PenetrationClass::Weak), 0.0);
        // Orta Low ve Medium deler, High delmez.
        assert_eq!(evaluate_penetration(ArmorTier::Low, PenetrationClass::Medium), 1.0);
        assert_eq!(evaluate_penetration(ArmorTier::Medium, PenetrationClass::Medium), 1.0);
        assert_eq!(evaluate_penetration(ArmorTier::High, PenetrationClass::Medium), 0.0);
        // Guclu: AP fuze az, APFSDS orta hasar.
        let ap_m = evaluate_penetration(ArmorTier::High, PenetrationClass::StrongApMissile);
        let apfsds = evaluate_penetration(ArmorTier::High, PenetrationClass::StrongApfsds);
        let gau8 = evaluate_penetration(ArmorTier::High, PenetrationClass::StrongGau8);
        assert!(gau8 > 0.0 && gau8 < ap_m && ap_m < apfsds && apfsds < 1.0);
        // Silah eslestirme kontrolleri.
        assert_eq!(infantry_gun_penetration("sbw:ak_47"), PenetrationClass::Weak);
        assert_eq!(infantry_gun_penetration("sbw:awm"), PenetrationClass::Medium);
        assert_eq!(infantry_gun_penetration("sbw:javelin"), PenetrationClass::StrongApMissile);
        assert_eq!(infantry_gun_penetration("sbw:ntw_20"), PenetrationClass::StrongApShell);
        assert_eq!(vehicle_weapon_penetration(W_GAU8_30MM, ShellKind::Ap, ""), PenetrationClass::StrongGau8);
        assert_eq!(vehicle_weapon_penetration(W_CANNON_T90, ShellKind::Apfsds, ""), PenetrationClass::StrongApfsds);
        assert_eq!(vehicle_weapon_penetration(W_CANNON_T90, ShellKind::He, ""), PenetrationClass::Medium);
        assert_eq!(vehicle_weapon_penetration(W_CANNON_T90, ShellKind::Grape, ""), PenetrationClass::Weak);
    }
}
