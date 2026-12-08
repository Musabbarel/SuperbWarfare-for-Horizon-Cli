//! Araç çok oyunculu mesajları (kayıt 35): istemci girdisi, binici beslemesi, araç görsel durumu, termal kutular.
//! Saf Rust; istemci verisi doğrulanır (yanlış uzunluk/sonsuz sayı `None`).

/// İstemci -> sunucu: binerken her tick araç girdisi.
pub const CH_VINPUT: &str = "sbw:vinput";
/// İstemci -> sunucu: binilen aracın envanter menüsünü aç (`G` tuşu; LAN uyumlu).
pub const CH_VMENU: &str = "sbw:vmenu";
/// Çift yönlü el sıkışma: protokol ve mod sürümü doğrulaması (LAN uyum kontrolü).
pub const CH_HELLO: &str = "sbw:hello";
pub const PROTO_VERSION: u16 = 2;
pub const MOD_VERSION: &str = "0.2.2";

pub fn encode_hello(proto: u16, ver: &str) -> Vec<u8> {
    let vb = ver.as_bytes();
    let n = vb.len().min(32);
    let mut out = Vec::with_capacity(3 + n);
    out.extend_from_slice(&proto.to_be_bytes());
    out.push(n as u8);
    out.extend_from_slice(&vb[..n]);
    out
}

pub fn decode_hello(d: &[u8]) -> Option<(u16, String)> {
    if d.len() < 3 {
        return None;
    }
    let proto = u16::from_be_bytes([d[0], d[1]]);
    let n = usize::from(d[2]);
    if n > 32 || d.len() != 3 + n {
        return None;
    }
    let ver = std::str::from_utf8(&d[3..3 + n]).ok()?.to_owned();
    Some((proto, ver))
}
/// Sunucu -> binici: besleme + HUD satırı + manuel kilit.
pub const CH_VFEED: &str = "sbw:vfeed";
/// Sunucu -> yakındaki oyuncular: araç görsel durumları.
pub const CH_VSTATE: &str = "sbw:vstate";
/// Sunucu -> binici: termal/gece görüşü çerçeveleri.
pub const CH_THERMAL: &str = "sbw:thermal";

/// Sunucu -> binici: radar temasları (araca göre konum) + karıştırma durumu.
pub const CH_RADAR: &str = "sbw:radar";
/// `sbw:radar` en çok temas (13 bayt/temas).
pub const MAX_RADAR: usize = 1500;
/// Radar teması bayrakları.
pub const RADAR_AIR: u8 = 1;
pub const RADAR_DISCOVERED: u8 = 2;
pub const RADAR_VEHICLE: u8 = 4;
pub const RADAR_PLAYER: u8 = 8;

/// Sunucu -> aynı boyuttaki oyuncular: yerleştirilmiş C4/mayınlar.
pub const CH_DEPLOY: &str = "sbw:deploy";
/// Sunucu -> aynı boyuttaki diğer oyuncular: silah altı 3B lazer / IR ışınları (G3).
pub const CH_LASERS: &str = "sbw:lasers";
pub const MAX_LASERS: usize = 32;
pub const LASER_LEN: usize = 1 + 24 + 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaserBeam {
    pub kind: u8,
    pub from: [f64; 3],
    pub to: [f64; 3],
}

pub fn encode_lasers(items: &[LaserBeam]) -> Vec<u8> {
    let n = items.len().min(MAX_LASERS);
    let mut out = Vec::with_capacity(1 + n * LASER_LEN);
    out.push(n as u8);
    for it in &items[..n] {
        out.push(it.kind);
        for c in it.from {
            out.extend_from_slice(&c.to_be_bytes());
        }
        for c in it.to {
            out.extend_from_slice(&c.to_be_bytes());
        }
    }
    out
}

pub fn decode_lasers(d: &[u8]) -> Option<Vec<LaserBeam>> {
    let n = usize::from(*d.first()?);
    if n > MAX_LASERS || d.len() != 1 + n * LASER_LEN {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let s = &d[1 + i * LASER_LEN..1 + (i + 1) * LASER_LEN];
        let kind = s[0];
        let mut from = [0.0f64; 3];
        let mut to = [0.0f64; 3];
        for j in 0..3 {
            let a = f64::from_be_bytes(s[1 + j * 8..9 + j * 8].try_into().ok()?);
            let b = f64::from_be_bytes(s[25 + j * 8..33 + j * 8].try_into().ok()?);
            if !a.is_finite() || !b.is_finite() {
                return None;
            }
            from[j] = a;
            to[j] = b;
        }
        out.push(LaserBeam { kind, from, to });
    }
    Some(out)
}

pub const MAX_TURRETS: usize = 4;
/// `sbw:deploy` en çok öğe (29 bayt/öğe).
pub const MAX_DEPLOY: usize = 900;
pub const MAX_WEAPONS: usize = 8;
/// `sbw:vstate` toplu mesajında en çok araç (≈80 bayt/araç, 30 000 bayt sınırı).
pub const MAX_VSTATE_BATCH: usize = 300;
pub const MAX_THERMAL_BOXES: usize = 256;
/// Koltuk isteği yok.
pub const NO_SEAT: u8 = u8::MAX;

#[derive(Default)]
struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) { self.0.push(v); }
    fn b(&mut self, v: bool) { self.0.push(u8::from(v)); }
    fn u16(&mut self, v: u16) { self.0.extend_from_slice(&v.to_be_bytes()); }
    fn u32(&mut self, v: u32) { self.0.extend_from_slice(&v.to_be_bytes()); }
    fn u128(&mut self, v: u128) { self.0.extend_from_slice(&v.to_be_bytes()); }
    fn f32(&mut self, v: f32) { self.0.extend_from_slice(&v.to_be_bytes()); }
    fn f64(&mut self, v: f64) { self.0.extend_from_slice(&v.to_be_bytes()); }
    fn v3(&mut self, v: [f64; 3]) { v.iter().for_each(|&x| self.f64(x)); }
    fn s(&mut self, v: &str) {
        let mut end = v.len().min(255);
        while !v.is_char_boundary(end) {
            end -= 1;
        }
        self.u8(end as u8);
        self.0.extend_from_slice(&v.as_bytes()[..end]);
    }
}

struct R<'a>(&'a [u8]);

impl R<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = (self.0.get(..n)?, self.0.get(n..)?);
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn b(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    fn u16(&mut self) -> Option<u16> { Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?)) }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?)) }
    fn u128(&mut self) -> Option<u128> { Some(u128::from_be_bytes(self.take(16)?.try_into().ok()?)) }
    fn f32(&mut self) -> Option<f32> {
        let v = f32::from_be_bytes(self.take(4)?.try_into().ok()?);
        v.is_finite().then_some(v)
    }
    fn f64(&mut self) -> Option<f64> {
        let v = f64::from_be_bytes(self.take(8)?.try_into().ok()?);
        v.is_finite().then_some(v)
    }
    fn v3(&mut self) -> Option<[f64; 3]> { Some([self.f64()?, self.f64()?, self.f64()?]) }
    fn s(&mut self) -> Option<String> {
        let n = usize::from(self.u8()?);
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
    fn done(&self) -> bool { self.0.is_empty() }
}

/// İstemcinin araç girdisi. Kenar olayları (duman, askı kilidi) sayaçla: kayıp paket olayı yutmaz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VInput {
    pub fire: bool,
    pub aim: bool,
    /// X: manuel kilit basılı.
    pub lock: bool,
    /// İstenen koltuk (0..); `NO_SEAT` = değişiklik yok.
    pub seat: u8,
    pub weapon: u8,
    pub ammo: [u8; MAX_WEAPONS],
    /// 0 kapalı, 1 termal, 2 gece görüşü.
    pub vision: u8,
    pub smoke_n: u8,
    pub hover_n: u8,
}

pub const VINPUT_LEN: usize = 6 + MAX_WEAPONS + 2;

impl VInput {
    pub fn encode(&self) -> Vec<u8> {
        let flags = u8::from(self.fire) | u8::from(self.aim) << 1 | u8::from(self.lock) << 2;
        let mut w = W::default();
        w.u8(flags);
        w.u8(self.seat);
        w.u8(self.weapon);
        self.ammo.iter().for_each(|&a| w.u8(a));
        w.u8(self.vision);
        w.u8(self.smoke_n);
        w.u8(self.hover_n);
        w.u8(0);
        w.u8(0);
        w.0
    }

    pub fn decode(d: &[u8]) -> Option<VInput> {
        if d.len() != VINPUT_LEN || d[0] > 7 || d[MAX_WEAPONS + 3] > 2 {
            return None;
        }
        let mut ammo = [0u8; MAX_WEAPONS];
        ammo.copy_from_slice(&d[3..3 + MAX_WEAPONS]);
        Some(VInput {
            fire: d[0] & 1 != 0,
            aim: d[0] & 2 != 0,
            lock: d[0] & 4 != 0,
            seat: d[1],
            weapon: d[2],
            ammo,
            vision: d[MAX_WEAPONS + 3],
            smoke_n: d[MAX_WEAPONS + 4],
            hover_n: d[MAX_WEAPONS + 5],
        })
    }
}

/// X manuel kilit hedefi (HUD kutusu + kurşun önleme).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LockBox {
    pub entity_id: u32,
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// Binicinin beslemesi (mod `sbw_world::VehicleFeed` alanları) + sunucunun HUD durumu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VFeed {
    pub uuid: u128,
    pub vehicle: u32,
    pub weapon: u8,
    pub weapon_idx: u8,
    pub weapon_count: u8,
    pub ammo_idx: u8,
    pub turret_idx: u8,
    pub smoke_origin: [f64; 3],
    pub hull_yaw: f32,
    pub armed_seat: bool,
    pub seat: u8,
    pub seat_count: u8,
    pub armed_mask: u16,
    pub muzzle: [f64; 3],
    pub dir: [f64; 3],
    pub eye: [f64; 3],
    pub look: [f64; 3],
    pub health: f32,
    pub max_health: f32,
    pub broken: bool,
    pub vehicle_pos: [f64; 3],
    pub is_aircraft: bool,
    pub altitude: f32,
    pub fuel_ratio: f32,
    pub is_drone: bool,
    pub hover_locked: bool,
    /// HUD silah satırı (ad, durum, dolum oranı; `None` = çubuk yok).
    pub hud_name: String,
    pub hud_status: String,
    pub hud_reload: Option<f32>,
    pub lock: Option<LockBox>,
    pub drone_bomb_used: bool,
    /// Silahsız kamera dronundayız (sağ tık / Shift: araca dön).
    pub camera_drone: bool,
    /// Araç karıştırılıyor (jammer): kilit, termal, radar kapalı.
    pub jammed: bool,
    /// Gece görüşü / termal ve radar aviyonikleri kapalı (JU-87).
    pub no_avionics: bool,
}

impl VFeed {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W::default();
        w.u128(self.uuid);
        w.u32(self.vehicle);
        for v in [self.weapon, self.weapon_idx, self.weapon_count, self.ammo_idx, self.turret_idx] {
            w.u8(v);
        }
        w.v3(self.smoke_origin);
        w.f32(self.hull_yaw);
        w.b(self.armed_seat);
        w.u8(self.seat);
        w.u8(self.seat_count);
        w.u16(self.armed_mask);
        for v in [self.muzzle, self.dir, self.eye, self.look] {
            w.v3(v);
        }
        w.f32(self.health);
        w.f32(self.max_health);
        w.b(self.broken);
        w.v3(self.vehicle_pos);
        w.b(self.is_aircraft);
        w.f32(self.altitude);
        w.f32(self.fuel_ratio);
        w.b(self.is_drone);
        w.b(self.hover_locked);
        w.s(&self.hud_name);
        w.s(&self.hud_status);
        w.b(self.hud_reload.is_some());
        w.f32(self.hud_reload.unwrap_or(0.0));
        w.b(self.lock.is_some());
        if let Some(l) = self.lock {
            w.u32(l.entity_id);
            for v in [l.pos, l.vel, l.min, l.max] {
                w.v3(v);
            }
        }
        w.b(self.drone_bomb_used);
        w.b(self.camera_drone);
        w.b(self.jammed);
        w.b(self.no_avionics);
        w.0
    }

    pub fn decode(d: &[u8]) -> Option<VFeed> {
        let mut r = R(d);
        let mut f = VFeed { uuid: r.u128()?, vehicle: r.u32()?, ..VFeed::default() };
        f.weapon = r.u8()?;
        f.weapon_idx = r.u8()?;
        f.weapon_count = r.u8()?;
        f.ammo_idx = r.u8()?;
        f.turret_idx = r.u8()?;
        f.smoke_origin = r.v3()?;
        f.hull_yaw = r.f32()?;
        f.armed_seat = r.b()?;
        f.seat = r.u8()?;
        f.seat_count = r.u8()?;
        f.armed_mask = r.u16()?;
        f.muzzle = r.v3()?;
        f.dir = r.v3()?;
        f.eye = r.v3()?;
        f.look = r.v3()?;
        f.health = r.f32()?;
        f.max_health = r.f32()?;
        f.broken = r.b()?;
        f.vehicle_pos = r.v3()?;
        f.is_aircraft = r.b()?;
        f.altitude = r.f32()?;
        f.fuel_ratio = r.f32()?;
        f.is_drone = r.b()?;
        f.hover_locked = r.b()?;
        f.hud_name = r.s()?;
        f.hud_status = r.s()?;
        let has_reload = r.b()?;
        let reload = r.f32()?;
        f.hud_reload = has_reload.then_some(reload);
        if r.b()? {
            f.lock = Some(LockBox { entity_id: r.u32()?, pos: r.v3()?, vel: r.v3()?, min: r.v3()?, max: r.v3()? });
        }
        f.drone_bomb_used = r.b()?;
        f.camera_drone = r.b()?;
        f.jammed = r.b()?;
        f.no_avionics = r.b()?;
        r.done().then_some(f)
    }
}

/// Bir aracın görsel durumu (mod `sbw_world::VehicleView` + broken + atış sayacı).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VState {
    pub id: u32,
    pub turrets: [[f32; 2]; MAX_TURRETS],
    pub wheel: f32,
    pub steer: f32,
    pub speed: f32,
    pub tracks: [f32; 2],
    pub roll_deg: f32,
    pub pitch_deg: f32,
    pub prop_deg: f32,
    pub main_rotor_deg: f32,
    pub tail_rotor_deg: f32,
    pub broken: bool,
    /// Taret atışı sayacı (değişince namlu tepmesi); hangi taret: `shot_turret`.
    pub shots: u8,
    pub shot_turret: u8,
}

pub fn encode_vstate_batch(items: &[VState]) -> Vec<u8> {
    let items = &items[..items.len().min(MAX_VSTATE_BATCH)];
    let mut w = W::default();
    w.u16(items.len() as u16);
    for s in items {
        w.u32(s.id);
        s.turrets.iter().flatten().for_each(|&a| w.f32(a));
        for v in [s.wheel, s.steer, s.speed, s.tracks[0], s.tracks[1], s.roll_deg, s.pitch_deg, s.prop_deg, s.main_rotor_deg, s.tail_rotor_deg] {
            w.f32(v);
        }
        w.b(s.broken);
        w.u8(s.shots);
        w.u8(s.shot_turret);
    }
    w.0
}

pub fn decode_vstate_batch(d: &[u8]) -> Option<Vec<VState>> {
    let mut r = R(d);
    let n = usize::from(r.u16()?);
    if n > MAX_VSTATE_BATCH {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let mut s = VState { id: r.u32()?, ..VState::default() };
        for t in &mut s.turrets {
            *t = [r.f32()?, r.f32()?];
        }
        s.wheel = r.f32()?;
        s.steer = r.f32()?;
        s.speed = r.f32()?;
        s.tracks = [r.f32()?, r.f32()?];
        s.roll_deg = r.f32()?;
        s.pitch_deg = r.f32()?;
        s.prop_deg = r.f32()?;
        s.main_rotor_deg = r.f32()?;
        s.tail_rotor_deg = r.f32()?;
        s.broken = r.b()?;
        s.shots = r.u8()?;
        s.shot_turret = r.u8()?;
        out.push(s);
    }
    r.done().then_some(out)
}

/// Termal çerçeveleri: (min, max) kutuları.
pub fn encode_thermal(boxes: &[([f64; 3], [f64; 3])]) -> Vec<u8> {
    let boxes = &boxes[..boxes.len().min(MAX_THERMAL_BOXES)];
    let mut w = W::default();
    w.u16(boxes.len() as u16);
    for (a, b) in boxes {
        w.v3(*a);
        w.v3(*b);
    }
    w.0
}

pub fn decode_thermal(d: &[u8]) -> Option<Vec<([f64; 3], [f64; 3])>> {
    let mut r = R(d);
    let n = usize::from(r.u16()?);
    if n > MAX_THERMAL_BOXES {
        return None;
    }
    let out = (0..n).map(|_| Some((r.v3()?, r.v3()?))).collect::<Option<Vec<_>>>()?;
    r.done().then_some(out)
}

/// Radar teması: araca göre (dx, dz) yatay, dy dikey (blok), `RADAR_*` bayrakları.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RadarContact {
    pub dx: f32,
    pub dz: f32,
    pub dy: f32,
    pub flags: u8,
}

pub fn encode_radar(contacts: &[RadarContact]) -> Vec<u8> {
    let contacts = &contacts[..contacts.len().min(MAX_RADAR)];
    let mut w = W::default();
    w.u16(contacts.len() as u16);
    for c in contacts {
        w.f32(c.dx);
        w.f32(c.dz);
        w.f32(c.dy);
        w.u8(c.flags);
    }
    w.0
}

pub fn decode_radar(d: &[u8]) -> Option<Vec<RadarContact>> {
    let mut r = R(d);
    let n = usize::from(r.u16()?);
    if n > MAX_RADAR {
        return None;
    }
    let out = (0..n)
        .map(|_| Some(RadarContact { dx: r.f32()?, dz: r.f32()?, dy: r.f32()?, flags: r.u8()? }))
        .collect::<Option<Vec<_>>>()?;
    r.done().then_some(out)
}

/// Yerleştirilmiş patlayıcı: (tür, konum, yaw derece).
pub type DeploySnap = (u8, [f64; 3], f32);

pub fn encode_deploy(items: &[DeploySnap]) -> Vec<u8> {
    let items = &items[..items.len().min(MAX_DEPLOY)];
    let mut w = W::default();
    w.u16(items.len() as u16);
    for &(kind, pos, yaw) in items {
        w.u8(kind);
        w.v3(pos);
        w.f32(yaw);
    }
    w.0
}

pub fn decode_deploy(d: &[u8]) -> Option<Vec<DeploySnap>> {
    let mut r = R(d);
    let n = usize::from(r.u16()?);
    if n > MAX_DEPLOY {
        return None;
    }
    let out = (0..n).map(|_| Some((r.u8()?, r.v3()?, r.f32()?))).collect::<Option<Vec<_>>>()?;
    r.done().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vinput_round_trip_and_validation() {
        let i = VInput { fire: true, lock: true, seat: 2, weapon: 1, ammo: [0, 3, 0, 0, 0, 0, 0, 1], vision: 2, smoke_n: 9, hover_n: 255, ..VInput::default() };
        let e = i.encode();
        assert_eq!(e.len(), VINPUT_LEN);
        assert_eq!(VInput::decode(&e), Some(i));
        assert_eq!(VInput::decode(&e[1..]), None);
        let mut bad = e.clone();
        bad[0] = 8;
        assert_eq!(VInput::decode(&bad), None);
    }

    #[test]
    fn vfeed_round_trip_with_lock_and_utf8() {
        let f = VFeed {
            uuid: u128::MAX - 7,
            vehicle: 42,
            weapon: 5,
            seat: 1,
            armed_seat: true,
            armed_mask: 0b101,
            muzzle: [1.5, -2.0, 3e6],
            health: 120.0,
            fuel_ratio: 0.5,
            hud_name: "2A46 [APFSDS] (1/2)".into(),
            hud_status: "Dolduruluyor 3.5 sn | ASIRI ISINDI!".into(),
            hud_reload: Some(0.25),
            lock: Some(LockBox { entity_id: 7, pos: [1.0; 3], vel: [0.1; 3], min: [0.0; 3], max: [2.0; 3] }),
            drone_bomb_used: true,
            camera_drone: true,
            jammed: true,
            ..VFeed::default()
        };
        let e = f.encode();
        assert_eq!(VFeed::decode(&e), Some(f.clone()));
        assert_eq!(VFeed::decode(&e[..e.len() - 1]), None);
        let mut long = f.clone();
        long.hud_name = "ğ".repeat(200);
        let d = VFeed::decode(&long.encode()).unwrap();
        assert!(d.hud_name.len() <= 255 && d.hud_name.chars().all(|c| c == 'ğ'));
        let plain = VFeed { lock: None, hud_reload: None, ..f };
        assert_eq!(VFeed::decode(&plain.encode()), Some(plain));
    }

    #[test]
    fn vstate_and_thermal_round_trip_and_caps() {
        let s = VState { id: 9, turrets: [[10.0, -5.0], [1.0, 2.0], [0.0; 2], [0.0; 2]], wheel: 33.0, broken: true, shots: 4, shot_turret: 1, ..VState::default() };
        let e = encode_vstate_batch(&[s, VState { id: 10, ..s }]);
        assert_eq!(decode_vstate_batch(&e), Some(vec![s, VState { id: 10, ..s }]));
        let many = vec![s; MAX_VSTATE_BATCH + 5];
        let big = encode_vstate_batch(&many);
        assert!(big.len() <= 30_000);
        assert_eq!(decode_vstate_batch(&big).map(|v| v.len()), Some(MAX_VSTATE_BATCH));
        let mut nan = encode_vstate_batch(&[s]);
        nan[6..10].copy_from_slice(&f32::NAN.to_be_bytes());
        assert_eq!(decode_vstate_batch(&nan), None);

        let boxes = vec![([0.0, 1.0, 2.0], [3.0, 4.0, 5.0]); 3];
        assert_eq!(decode_thermal(&encode_thermal(&boxes)), Some(boxes));
        assert!(encode_thermal(&vec![([0.0; 3], [1.0; 3]); 999]).len() <= 30_000);

        let deps = vec![(0u8, [1.0, 2.0, 3.0], 90.0f32), (4, [-5.0, 64.0, 7.5], -45.0)];
        assert_eq!(decode_deploy(&encode_deploy(&deps)), Some(deps));
        assert!(encode_deploy(&vec![(1, [0.0; 3], 0.0); 2000]).len() <= 30_000);
        assert_eq!(decode_deploy(&[0, 1, 0]), None);

        let radar = vec![RadarContact { dx: -120.5, dz: 33.0, dy: 40.0, flags: RADAR_AIR | RADAR_VEHICLE }];
        assert_eq!(decode_radar(&encode_radar(&radar)), Some(radar));
        assert!(encode_radar(&vec![RadarContact::default(); 5000]).len() <= 30_000);
    }
}
