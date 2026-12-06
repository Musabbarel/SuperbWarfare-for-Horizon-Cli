//! Silah durumu ve atis mantigi. Her sey tick bazli; saat/IO yok, deterministik.
use super::data::{FireMode, GunData};

/// Bir atisin tepmesi. Pozitif pitch = yukari. SBW verisinde `pitch` <- `RecoilX`, `yaw` <- `RecoilY`
/// (birimsiz katsayilar, derece DEGIL); kameraya uygulanacak kare bazli formuller `recoil.rs`'de.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Recoil {
    pub pitch: f32,
    pub yaw: f32,
}

/// Gerceklesen bir atis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub damage: f64,
    pub spread: f64,
    pub recoil: Recoil,
    /// Atistan sonra sarjordeki mermi.
    pub ammo_left: u32,
    pub pellets: u32,
    pub velocity: f64,
    pub headshot: f64,
    pub bypasses_armor: f64,
    pub sound_radius: f64,
    /// 0 = normal, 1 = Semi override, 2 = Hold override.
    pub sound_key_idx: u8,
    pub explosion_damage: f64,
    pub explosion_radius: f64,
    pub gravity: f64,
}

/// `tick()` sonucu.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TickOutput {
    pub shot: Option<Shot>,
    /// Bu tick'te reload bitti.
    pub reload_finished: bool,
    /// Sarjor bosalinca otomatik reload basladi.
    pub reload_started: bool,
    /// Tetik cekildi ama sarjor bos (tik sesi).
    pub dry_fire: bool,
    /// Atis sonrasi surgu cekme basladi (`BoltActionTime`).
    pub bolt_started: bool,
    /// Tek tek dolumda bu tick'te 1 fisek eklendi.
    pub iterative_loaded: bool,
    /// Tek tek dolum tamamlanip bitis fazina gecildi / bitti.
    pub iterative_finished: bool,
    /// Bu tick'te silah asiri isindi (`heat >= 100`).
    pub overheated_now: bool,
}

/// Item component'inde saklanacak kalici kisim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Persisted {
    pub ammo: u32,
    pub mode: FireMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReloadPhase {
    Idle,
    Magazine(u32),
    Prepare(u32),
    Iterate(u32),
    Finish(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct ActiveParams<'a> {
    pub mode: FireMode,
    pub label: &'a str,
    pub damage: f64,
    pub rpm: f64,
    pub spread: f64,
    pub recoil_x: f64,
    pub recoil_y: f64,
    pub velocity: f64,
    pub headshot: f64,
    pub bypasses_armor: f64,
    pub heat_per_shoot: f64,
    pub shoot_delay: u32,
    pub clear_hold_after_shoot: bool,
    pub ammo_cost: u32,
    pub pellets: u32,
    pub sound_radius: f64,
    pub sound_key_idx: u8,
    pub ammo_type: &'a str,
    pub projectile: &'a str,
    pub explosion_damage: f64,
    pub explosion_radius: f64,
    pub gravity: f64,
}

#[derive(Clone, Debug)]
pub struct GunState {
    data: GunData,
    ammo: u32,
    mode: FireMode,
    mode_idx: usize,
    /// Sonraki atisa kalan tick (kesirli). <= 0: atis serbest.
    cooldown: f64,
    reload: ReloadPhase,
    bolt_left: u32,
    burst_cooldown_left: u32,
    charge_ticks: u32,
    heat: f64,
    overheated: bool,
    trigger: bool,
    /// Semi modda tetik birakilmadan ikinci atis olmasin.
    latch: bool,
    burst_left: u32,
    rng: u32,
}

impl GunState {
    pub fn new(data: GunData) -> Self {
        let ammo = data.capacity();
        let mode = data.default_fire_mode;
        let mode_idx = data
            .mode_overrides
            .iter()
            .position(|o| o.mode == mode)
            .unwrap_or(0);
        Self {
            data,
            ammo,
            mode,
            mode_idx,
            cooldown: 0.0,
            reload: ReloadPhase::Idle,
            bolt_left: 0,
            burst_cooldown_left: 0,
            charge_ticks: 0,
            heat: 0.0,
            overheated: false,
            trigger: false,
            latch: false,
            burst_left: 0,
            rng: 0x9E37_79B9,
        }
    }

    /// Kaydedilmis durumdan (item component'i). Kapasiteyi asan mermi kirpilir, izinsiz mod varsayilana doner.
    pub fn restore(data: GunData, saved: Persisted) -> Self {
        let mut s = Self::new(data);
        s.ammo = saved.ammo.min(s.data.capacity());
        if !s.data.mode_overrides.is_empty() {
            if let Some(idx) = s.data.mode_overrides.iter().position(|o| o.mode == saved.mode) {
                s.mode_idx = idx;
                s.mode = s.data.mode_overrides[idx].mode;
            }
        } else if s.data.modes().contains(&saved.mode) {
            s.mode = saved.mode;
        }
        s
    }

    pub fn persisted(&self) -> Persisted {
        Persisted { ammo: self.ammo, mode: self.mode }
    }

    pub fn data(&self) -> &GunData {
        &self.data
    }
    pub fn data_mut(&mut self) -> &mut GunData {
        &mut self.data
    }
    pub fn ammo(&self) -> u32 {
        self.ammo
    }
    pub fn set_ammo_clamped(&mut self, ammo: u32) {
        self.ammo = ammo.min(self.capacity());
    }
    pub fn capacity(&self) -> u32 {
        self.data.capacity()
    }
    pub fn mode(&self) -> FireMode {
        self.mode
    }
    pub fn mode_idx(&self) -> usize {
        self.mode_idx
    }
    pub fn set_mode_idx(&mut self, idx: usize) {
        if !self.data.mode_overrides.is_empty() && idx < self.data.mode_overrides.len() {
            self.mode_idx = idx;
            self.mode = self.data.mode_overrides[idx].mode;
            self.burst_left = 0;
        }
    }

    /// Taki carpanlarini silahin calisma verisine uygular.
    pub fn apply_attachment_mods(&mut self, base: &GunData, mods: &super::progression::AttachmentMods) {
        if !base.no_magazine && base.max_energy == 0 {
            self.data.magazine = vec![mods.capacity];
        }
        let base_norm = base.reload_ticks();
        self.data.normal_reload_time = vec![((base_norm as f64) * mods.reload_scale).round().max(1.0) as u32];
        if let Some(et) = base.empty_reload_time {
            self.data.empty_reload_time = Some(((et as f64) * mods.reload_scale).round().max(1.0) as u32);
        }
        self.data.recoil_x = base.recoil_x * mods.recoil_x_scale;
        self.data.recoil_pitch = self.data.recoil_x;
        self.data.recoil_y = base.recoil_y * mods.recoil_y_scale;
        self.data.recoil_yaw = self.data.recoil_y;
        self.data.sound_radius = base.sound_radius * mods.sound_radius_scale;
        self.ammo = self.ammo.min(self.capacity());
    }
    pub fn is_reloading(&self) -> bool {
        !matches!(self.reload, ReloadPhase::Idle)
    }
    pub fn is_iterative_reloading(&self) -> bool {
        matches!(self.reload, ReloadPhase::Prepare(_) | ReloadPhase::Iterate(_) | ReloadPhase::Finish(_))
    }
    pub fn heat(&self) -> f64 {
        self.heat
    }
    pub fn is_overheated(&self) -> bool {
        self.overheated
    }
    pub fn is_bolting(&self) -> bool {
        self.bolt_left > 0
    }
    pub fn reload_ticks_left(&self) -> u32 {
        match self.reload {
            ReloadPhase::Idle => 0,
            ReloadPhase::Magazine(t) | ReloadPhase::Prepare(t) | ReloadPhase::Iterate(t) | ReloadPhase::Finish(t) => t,
        }
    }

    /// Su an secili atis modunun etkin parametreleri (`FireModeOverride` bindirilmis).
    pub fn active_params(&self) -> ActiveParams<'_> {
        let ov = self.data.mode_overrides.get(self.mode_idx);
        let mode = ov.map_or(self.mode, |o| o.mode);
        let label = ov.map_or_else(
            || match mode {
                FireMode::Semi => "SEMI",
                FireMode::Burst => "BURST",
                FireMode::Auto => "AUTO",
            },
            |o| o.name.as_str(),
        );
        let sound_key_idx = match ov.and_then(|o| o.sound_key.as_deref()) {
            Some("Semi") => 1,
            Some("Hold") => 2,
            _ => 0,
        };
        ActiveParams {
            mode,
            label,
            damage: ov.and_then(|o| o.damage).unwrap_or(self.data.damage),
            rpm: ov.and_then(|o| o.rpm).unwrap_or(self.data.rpm),
            spread: ov.and_then(|o| o.spread).unwrap_or(self.data.spread),
            recoil_x: ov.and_then(|o| o.recoil_x).unwrap_or(self.data.recoil_x),
            recoil_y: ov.and_then(|o| o.recoil_y).unwrap_or(self.data.recoil_y),
            velocity: ov.and_then(|o| o.velocity).unwrap_or(self.data.velocity),
            headshot: ov.and_then(|o| o.headshot).unwrap_or(self.data.headshot),
            bypasses_armor: ov.and_then(|o| o.bypasses_armor).unwrap_or(self.data.bypasses_armor),
            heat_per_shoot: ov.and_then(|o| o.heat_per_shoot).unwrap_or(self.data.heat_per_shoot),
            shoot_delay: ov.and_then(|o| o.shoot_delay).unwrap_or(self.data.shoot_delay),
            clear_hold_after_shoot: ov.is_some_and(|o| o.clear_hold_after_shoot),
            ammo_cost: ov.and_then(|o| o.ammo_cost).unwrap_or(self.data.ammo_cost_per_shoot).max(1),
            pellets: ov.and_then(|o| o.projectile_amount).unwrap_or(self.data.projectile_amount).max(1),
            sound_radius: ov.and_then(|o| o.sound_radius).unwrap_or(self.data.sound_radius),
            sound_key_idx,
            ammo_type: ov.and_then(|o| o.ammo_type.as_deref()).unwrap_or(&self.data.ammo_type),
            projectile: ov.and_then(|o| o.projectile.as_deref()).unwrap_or(&self.data.projectile),
            explosion_damage: ov.and_then(|o| o.explosion_damage).unwrap_or(self.data.explosion_damage),
            explosion_radius: ov.and_then(|o| o.explosion_radius).unwrap_or(self.data.explosion_radius),
            gravity: ov.and_then(|o| o.gravity).unwrap_or(self.data.gravity),
        }
    }

    /// Tetige basildi.
    pub fn pull_trigger(&mut self) {
        if !self.trigger {
            self.trigger = true;
            if self.mode == FireMode::Burst && self.burst_left == 0 {
                self.burst_left = self.data.burst_count.max(1);
            }
        }
    }

    pub fn release_trigger(&mut self) {
        self.trigger = false;
        self.latch = false;
    }

    /// Sonraki izinli moda gec. Yalnizca birden fazla mod varsa degisir; true: degisti.
    pub fn cycle_mode(&mut self) -> bool {
        if !self.data.mode_overrides.is_empty() {
            if self.data.mode_overrides.len() < 2 {
                return false;
            }
            self.mode_idx = (self.mode_idx + 1) % self.data.mode_overrides.len();
            self.mode = self.data.mode_overrides[self.mode_idx].mode;
            self.burst_left = 0;
            self.charge_ticks = 0;
            return true;
        }
        let modes = self.data.modes();
        if modes.len() < 2 {
            return false;
        }
        let i = modes.iter().position(|m| *m == self.mode).unwrap_or(0);
        self.mode = modes[(i + 1) % modes.len()];
        self.burst_left = 0;
        true
    }

    /// Reload baslat (yedek kontroluyle). Yedek 0 ise baslamaz.
    pub fn start_reload_checked(&mut self, reserve: u32) -> bool {
        if reserve == 0 && self.data.max_energy == 0 {
            return false;
        }
        self.start_reload()
    }

    /// Reload baslat. Sarjor doluysa, reload'daysa veya sarjorsuz silahsa false.
    pub fn start_reload(&mut self) -> bool {
        if self.is_reloading() || self.data.no_magazine || self.capacity() == 0 || self.ammo >= self.capacity() {
            return false;
        }
        if self.data.max_energy > 0 {
            self.reload = ReloadPhase::Magazine(20);
            self.burst_left = 0;
            return true;
        }
        if self.data.is_iterative_reload() {
            if self.ammo == 0 && self.data.has_clip_reload() {
                self.reload = ReloadPhase::Magazine(self.data.reload_ticks_for(true));
            } else {
                let prep = if self.ammo == 0 && self.data.prepare_empty_time > 0 {
                    self.data.prepare_empty_time
                } else if self.data.prepare_time > 0 {
                    self.data.prepare_time
                } else if self.data.prepare_load_time > 0 {
                    self.data.prepare_load_time
                } else {
                    10
                };
                self.reload = ReloadPhase::Prepare(prep.max(1));
            }
        } else {
            self.reload = ReloadPhase::Magazine(self.data.reload_ticks_for(self.ammo == 0));
        }
        self.burst_left = 0;
        self.bolt_left = 0;
        true
    }

    pub fn cancel_reload(&mut self) {
        self.reload = ReloadPhase::Idle;
    }

    fn cool_down(&mut self) {
        if self.heat > 0.0 {
            let rate = if self.overheated { 1.0 } else { 0.65 };
            self.heat = (self.heat - rate).max(0.0);
            if self.heat <= 0.0 {
                self.overheated = false;
            }
        }
    }

    /// Bir oyun tick'i ilerlet (sinirsiz yedek mermi varsayimiyla).
    pub fn tick(&mut self) -> TickOutput {
        self.tick_survival(u32::MAX, |n| n)
    }

    /// Bir oyun tick'i ilerlet; `take_reserve(n)` envanterden en fazla `n` mermi cekip doner.
    pub fn tick_with_reserve(&mut self, take_reserve: impl FnMut(u32) -> u32) -> TickOutput {
        self.tick_survival(u32::MAX, take_reserve)
    }

    /// Yedek mermi kontroluyle bir oyun tick'i ilerlet (`reserve_available == 0` iken otomatik reload baslamaz).
    pub fn tick_survival(&mut self, reserve_available: u32, mut take_reserve: impl FnMut(u32) -> u32) -> TickOutput {
        let mut out = TickOutput::default();
        if self.cooldown > 0.0 {
            self.cooldown -= 1.0;
        }
        if self.bolt_left > 0 {
            self.bolt_left -= 1;
        }
        if self.burst_cooldown_left > 0 {
            self.burst_cooldown_left -= 1;
        }

        // Enerji silahlari ates edilmiyorken pasif sarj olur.
        if self.data.max_energy > 0 && !self.trigger && !self.is_reloading() && self.ammo < self.capacity() {
            let rate = (self.capacity() / 200).max(50);
            self.ammo = (self.ammo + rate).min(self.capacity());
        }

        // Iteratif dolum sirasinda tetik cekilirse ve en az 1 mermi varsa hemen kesip ates edebilir.
        let iter_interrupt = self.is_iterative_reloading() && self.trigger && !self.latch && self.ammo > 0;
        if iter_interrupt {
            self.reload = ReloadPhase::Idle;
        }

        match self.reload {
            ReloadPhase::Idle => {}
            ReloadPhase::Magazine(left) => {
                let next = left.saturating_sub(1);
                if next == 0 {
                    let need = self.capacity().saturating_sub(self.ammo);
                    let got = if self.data.max_energy > 0 { need } else { take_reserve(need) };
                    self.ammo = (self.ammo + got).min(self.capacity());
                    self.reload = ReloadPhase::Idle;
                    out.reload_finished = true;
                } else {
                    self.reload = ReloadPhase::Magazine(next);
                }
                self.cool_down();
                return out;
            }
            ReloadPhase::Prepare(left) => {
                let next = left.saturating_sub(1);
                if next == 0 {
                    self.reload = ReloadPhase::Iterate(self.data.iterative_time.max(1));
                } else {
                    self.reload = ReloadPhase::Prepare(next);
                }
                self.cool_down();
                return out;
            }
            ReloadPhase::Iterate(left) => {
                let next = left.saturating_sub(1);
                if next == 0 {
                    let got = if self.ammo < self.capacity() { take_reserve(1) } else { 0 };
                    if got > 0 {
                        self.ammo += 1;
                        out.iterative_loaded = true;
                    }
                    if self.ammo >= self.capacity() || got == 0 {
                        if self.data.finish_time > 0 {
                            self.reload = ReloadPhase::Finish(self.data.finish_time);
                        } else {
                            self.reload = ReloadPhase::Idle;
                            out.reload_finished = true;
                            out.iterative_finished = true;
                        }
                    } else {
                        self.reload = ReloadPhase::Iterate(self.data.iterative_time.max(1));
                    }
                } else {
                    self.reload = ReloadPhase::Iterate(next);
                }
                self.cool_down();
                return out;
            }
            ReloadPhase::Finish(left) => {
                let next = left.saturating_sub(1);
                if next == 0 {
                    self.reload = ReloadPhase::Idle;
                    out.reload_finished = true;
                    out.iterative_finished = true;
                } else {
                    self.reload = ReloadPhase::Finish(next);
                }
                self.cool_down();
                return out;
            }
        }

        let p = self.active_params();
        let active_mode = p.mode;
        let shoot_delay = p.shoot_delay;
        let ammo_cost = p.ammo_cost;
        let dmg = p.damage;
        let spr = p.spread;
        let rx = p.recoil_x;
        let ry = p.recoil_y;
        let vel = p.velocity;
        let hs = p.headshot;
        let ba = p.bypasses_armor;
        let sr = p.sound_radius;
        let pellets = p.pellets;
        let skey = p.sound_key_idx;
        let hps = p.heat_per_shoot;
        let clear_hold = p.clear_hold_after_shoot;
        let exp_dmg = p.explosion_damage;
        let exp_rad = p.explosion_radius;
        let grav = p.gravity;
        let interval = if p.rpm <= 0.0 { 20.0 } else { 1200.0 / p.rpm };

        let wants = match active_mode {
            FireMode::Semi => self.trigger && !self.latch,
            FireMode::Auto => self.trigger,
            FireMode::Burst => self.burst_left > 0 && self.burst_cooldown_left == 0,
        };
        if !wants {
            self.charge_ticks = self.charge_ticks.saturating_sub(2);
            if !self.trigger && self.burst_left == 0 && self.cooldown < 0.0 {
                self.cooldown = 0.0;
            }
            self.cool_down();
            return out;
        }
        if self.overheated || self.bolt_left > 0 || self.cooldown > 0.0 {
            self.cool_down();
            return out;
        }
        if shoot_delay > 0 {
            self.charge_ticks += 1;
            if self.charge_ticks < shoot_delay {
                self.cool_down();
                return out;
            }
        }

        if self.data.no_magazine {
            if take_reserve(ammo_cost) < ammo_cost {
                out.dry_fire = true;
                self.latch = true;
                self.cool_down();
                return out;
            }
        } else if self.ammo < ammo_cost {
            out.dry_fire = true;
            self.latch = true;
            self.burst_left = 0;
            if self.data.max_energy == 0 && self.ammo == 0 && reserve_available > 0 {
                out.reload_started = self.start_reload();
            }
            self.cool_down();
            return out;
        }

        if !self.data.no_magazine {
            self.ammo -= ammo_cost;
        }
        self.cooldown += interval;
        if clear_hold {
            self.charge_ticks = 0;
            self.latch = true;
        }
        if self.data.bolt_action_time > 0 && (self.ammo > 0 || self.data.no_magazine) {
            self.bolt_left = self.data.bolt_action_time;
            out.bolt_started = true;
        }
        if hps > 0.0 {
            self.heat = (self.heat + hps).min(100.0);
            if self.heat >= 100.0 {
                self.overheated = true;
                out.overheated_now = true;
            }
        }
        match active_mode {
            FireMode::Semi => self.latch = true,
            FireMode::Burst => {
                self.burst_left -= 1;
                if self.burst_left == 0 {
                    self.latch = true;
                    self.burst_cooldown_left = self.data.burst_cooldown;
                }
            }
            FireMode::Auto => {}
        }

        let rec = if rx != 0.0 || ry != 0.0 {
            let u = self.next_unit();
            Recoil { pitch: rx as f32 * (1.0 + 0.15 * u), yaw: ry as f32 * self.next_unit() }
        } else {
            self.next_recoil()
        };

        out.shot = Some(Shot {
            damage: dmg,
            spread: spr,
            recoil: rec,
            ammo_left: self.ammo,
            pellets,
            velocity: vel,
            headshot: hs,
            bypasses_armor: ba,
            sound_radius: sr,
            sound_key_idx: skey,
            explosion_damage: exp_dmg,
            explosion_radius: exp_rad,
            gravity: grav,
        });
        if self.ammo == 0 && !self.data.no_magazine && self.data.max_energy == 0 && reserve_available > 0 {
            out.reload_started = self.start_reload();
        }
        out
    }

    /// xorshift32: deterministik, bagimliliksiz.
    fn next_unit(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn next_recoil(&mut self) -> Recoil {
        let u = self.next_unit();
        Recoil {
            pitch: self.data.recoil_pitch as f32 * (1.0 + 0.15 * u),
            yaw: self.data.recoil_yaw as f32 * self.next_unit(),
        }
    }
}
