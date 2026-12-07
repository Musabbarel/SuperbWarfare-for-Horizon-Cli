//! `horizon:mod_net` mesajlarinin bayt bicimi (kanal adlari + kodlama). Saf Rust, test edilebilir.
//! Kanallar `modid:name` bicimindedir (docs/native-mods.md "Mod messages"; veri <= 30 000 bayt).

/// Istemci -> sunucu: tetik/yeniden doldurma/mod/nisan/taki girdisi.
pub const CH_INPUT: &str = "sbw:input";
/// Sunucu -> istemci: silah durumu (HUD + ses).
pub const CH_STATE: &str = "sbw:state";
/// Sunucu -> istemci: mermi izi segmenti.
pub const CH_TRACER: &str = "sbw:tracer";
/// Sunucu -> istemci: silah seviye, XP ve takilar.
pub const CH_META: &str = "sbw:meta";
/// Sunucu -> istemci: ucus halindeki roket/fuze/el bombasi anlik goruntuleri.
pub const CH_ORDNANCE: &str = "sbw:ordnance";
/// Sunucu -> istemci: gudum kilitlenme durumu.
pub const CH_LOCK: &str = "sbw:lock";
/// Sunucu -> istemci: patlama ses/efekt bildirimi.
pub const CH_BLAST: &str = "sbw:blast";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    TriggerUp,
    TriggerDown,
    Reload,
    CycleMode,
    AimUp,
    AimDown,
    CycleAttachment(u8),
    BowDraw,
    BowRelease,
    BowCancel,
    ToggleUnderbarrel,
}

impl Input {
    pub fn encode(self) -> Vec<u8> {
        match self {
            Input::TriggerUp => vec![0],
            Input::TriggerDown => vec![1],
            Input::Reload => vec![2],
            Input::CycleMode => vec![3],
            Input::AimUp => vec![4],
            Input::AimDown => vec![5],
            Input::CycleAttachment(slot) => vec![6, slot],
            Input::BowDraw => vec![7],
            Input::BowRelease => vec![8],
            Input::BowCancel => vec![9],
            Input::ToggleUnderbarrel => vec![10],
        }
    }
    /// Istemci verisi dogrulanmaz (docs): yanlis uzunluk/deger `None`.
    pub fn decode(data: &[u8]) -> Option<Input> {
        match data {
            [0] => Some(Input::TriggerUp),
            [1] => Some(Input::TriggerDown),
            [2] => Some(Input::Reload),
            [3] => Some(Input::CycleMode),
            [4] => Some(Input::AimUp),
            [5] => Some(Input::AimDown),
            [6, slot] if *slot < 6 => Some(Input::CycleAttachment(*slot)),
            [7] => Some(Input::BowDraw),
            [8] => Some(Input::BowRelease),
            [9] => Some(Input::BowCancel),
            [10] => Some(Input::ToggleUnderbarrel),
            _ => None,
        }
    }
}

pub const FLAG_FIRED: u8 = 1;
pub const FLAG_RELOADING: u8 = 2;
pub const FLAG_DRY: u8 = 4;
pub const FLAG_RELOAD_STARTED: u8 = 8;
pub const FLAG_RELOAD_DONE: u8 = 16;
pub const FLAG_RELOAD_EMPTY: u8 = 32;
pub const FLAG_BOLT: u8 = 64;
pub const FLAG_OVERHEAT: u8 = 128;

pub const EXTRA_ITER_LOAD: u8 = 1;
pub const EXTRA_ITER_FINISH: u8 = 2;
pub const EXTRA_SILENCED: u8 = 4;
pub const EXTRA_UNDERBARREL_ON: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub ammo: u32,
    pub capacity: u32,
    pub reserve: u32,
    pub flags: u8,
    pub extra: u8,
    /// 0 Semi, 1 Burst, 2 Auto.
    pub mode: u8,
    pub mode_idx: u8,
    pub sound_key: u8,
    pub heat: u8,
    pub recoil_pitch: f32,
    pub recoil_yaw: f32,
}

pub const STATE_LEN: usize = 4 + 4 + 4 + 1 + 1 + 1 + 1 + 1 + 1 + 4 + 4;

impl State {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(STATE_LEN);
        v.extend_from_slice(&self.ammo.to_be_bytes());
        v.extend_from_slice(&self.capacity.to_be_bytes());
        v.extend_from_slice(&self.reserve.to_be_bytes());
        v.push(self.flags);
        v.push(self.extra);
        v.push(self.mode);
        v.push(self.mode_idx);
        v.push(self.sound_key);
        v.push(self.heat);
        v.extend_from_slice(&self.recoil_pitch.to_be_bytes());
        v.extend_from_slice(&self.recoil_yaw.to_be_bytes());
        v
    }

    pub fn decode(d: &[u8]) -> Option<State> {
        if d.len() != STATE_LEN {
            return None;
        }
        Some(State {
            ammo: u32::from_be_bytes([d[0], d[1], d[2], d[3]]),
            capacity: u32::from_be_bytes([d[4], d[5], d[6], d[7]]),
            reserve: u32::from_be_bytes([d[8], d[9], d[10], d[11]]),
            flags: d[12],
            extra: d[13],
            mode: d[14],
            mode_idx: d[15],
            sound_key: d[16],
            heat: d[17],
            recoil_pitch: f32::from_be_bytes([d[18], d[19], d[20], d[21]]),
            recoil_yaw: f32::from_be_bytes([d[22], d[23], d[24], d[25]]),
        })
    }

    pub fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }

    pub fn has_extra(&self, flag: u8) -> bool {
        self.extra & flag != 0
    }
}

pub const META_LEN: usize = 2 + 4 + 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetaMsg {
    pub level: u16,
    pub xp: u32,
    pub att: [u8; 6],
}

impl Default for MetaMsg {
    fn default() -> Self {
        Self { level: 1, xp: 0, att: [0; 6] }
    }
}

impl MetaMsg {
    pub fn encode(&self) -> [u8; META_LEN] {
        let mut out = [0u8; META_LEN];
        out[0..2].copy_from_slice(&self.level.to_be_bytes());
        out[2..6].copy_from_slice(&self.xp.to_be_bytes());
        out[6..12].copy_from_slice(&self.att);
        out
    }

    pub fn decode(d: &[u8]) -> Option<MetaMsg> {
        if d.len() != META_LEN {
            return None;
        }
        Some(MetaMsg {
            level: u16::from_be_bytes([d[0], d[1]]),
            xp: u32::from_be_bytes([d[2], d[3], d[4], d[5]]),
            att: [d[6], d[7], d[8], d[9], d[10], d[11]],
        })
    }
}

pub const TRACER_FIRST: u8 = 1;
pub const TRACER_SELF: u8 = 2;
pub const TRACER_SPECIAL: u8 = 4;
pub const TRACER_LEN: usize = 1 + 6 * 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TracerMsg {
    pub flags: u8,
    pub from: [f64; 3],
    pub to: [f64; 3],
}

impl TracerMsg {
    pub fn encode(&self) -> [u8; TRACER_LEN] {
        let mut out = [0u8; TRACER_LEN];
        out[0] = self.flags;
        let coords = [self.from[0], self.from[1], self.from[2], self.to[0], self.to[1], self.to[2]];
        for (i, c) in coords.iter().enumerate() {
            let start = 1 + i * 8;
            out[start..start + 8].copy_from_slice(&c.to_be_bytes());
        }
        out
    }

    pub fn decode(d: &[u8]) -> Option<TracerMsg> {
        if d.len() != TRACER_LEN {
            return None;
        }
        let mut coords = [0.0f64; 6];
        for (i, c) in coords.iter_mut().enumerate() {
            let start = 1 + i * 8;
            let mut b = [0u8; 8];
            b.copy_from_slice(&d[start..start + 8]);
            let val = f64::from_be_bytes(b);
            if !val.is_finite() {
                return None;
            }
            *c = val;
        }
        Some(TracerMsg {
            flags: d[0],
            from: [coords[0], coords[1], coords[2]],
            to: [coords[3], coords[4], coords[5]],
        })
    }
}

pub const MAX_TRACER_BATCH: usize = 24;

pub fn encode_tracer_batch(items: &[TracerMsg]) -> Vec<u8> {
    let n = items.len().min(MAX_TRACER_BATCH);
    let mut out = Vec::with_capacity(1 + n * TRACER_LEN);
    out.push(n as u8);
    for it in &items[..n] {
        out.extend_from_slice(&it.encode());
    }
    out
}

pub fn decode_tracer_batch(d: &[u8]) -> Option<Vec<TracerMsg>> {
    if d.len() == TRACER_LEN {
        return Some(vec![TracerMsg::decode(d)?]);
    }
    let n = usize::from(*d.first()?);
    if n > MAX_TRACER_BATCH || d.len() != 1 + n * TRACER_LEN {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let s = &d[1 + i * TRACER_LEN..1 + (i + 1) * TRACER_LEN];
        out.push(TracerMsg::decode(s)?);
    }
    Some(out)
}

pub const SOUND_LEN: usize = 27;
pub const MAX_SOUND_BATCH: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundMsg {
    pub gun_idx: u8,
    pub pos: [f64; 3],
    pub sound_key: u8,
    pub silenced: bool,
}

impl SoundMsg {
    pub fn encode(&self) -> [u8; SOUND_LEN] {
        let mut out = [0u8; SOUND_LEN];
        out[0] = self.gun_idx;
        for (i, c) in self.pos.iter().enumerate() {
            out[1 + i * 8..9 + i * 8].copy_from_slice(&c.to_be_bytes());
        }
        out[25] = self.sound_key;
        out[26] = u8::from(self.silenced);
        out
    }

    pub fn decode(d: &[u8]) -> Option<Self> {
        if d.len() != 25 && d.len() != SOUND_LEN {
            return None;
        }
        let pos = [read_f64_be(d, 1)?, read_f64_be(d, 9)?, read_f64_be(d, 17)?];
        let sound_key = if d.len() == SOUND_LEN { d[25] } else { 0 };
        let silenced = d.len() == SOUND_LEN && d[26] != 0;
        Some(Self { gun_idx: d[0], pos, sound_key, silenced })
    }
}

pub fn encode_sound_batch(items: &[SoundMsg]) -> Vec<u8> {
    let n = items.len().min(MAX_SOUND_BATCH);
    let mut out = Vec::with_capacity(1 + n * SOUND_LEN);
    out.push(n as u8);
    for it in &items[..n] {
        out.extend_from_slice(&it.encode());
    }
    out
}

pub fn decode_sound_batch(d: &[u8]) -> Option<Vec<SoundMsg>> {
    if d.len() == 25 || d.len() == SOUND_LEN {
        return Some(vec![SoundMsg::decode(d)?]);
    }
    let n = usize::from(*d.first()?);
    if n > MAX_SOUND_BATCH || d.len() != 1 + n * SOUND_LEN {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let s = &d[1 + i * SOUND_LEN..1 + (i + 1) * SOUND_LEN];
        out.push(SoundMsg::decode(s)?);
    }
    Some(out)
}

pub const ORDNANCE_FLAG_SMOKING: u8 = 1;
pub const ORDNANCE_SNAP_LEN: usize = 4 + 1 + 1 + 24 + 12;
pub const MAX_ORDNANCE_BATCH: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OrdnanceSnap {
    pub id: u32,
    pub kind: u8,
    pub flags: u8,
    pub pos: [f64; 3],
    pub vel: [f32; 3],
}

fn read_f64_be(d: &[u8], off: usize) -> Option<f64> {
    let v = f64::from_be_bytes(d.get(off..off + 8)?.try_into().ok()?);
    v.is_finite().then_some(v)
}

fn read_f32_be(d: &[u8], off: usize) -> Option<f32> {
    let v = f32::from_be_bytes(d.get(off..off + 4)?.try_into().ok()?);
    v.is_finite().then_some(v)
}

pub fn encode_ordnance_batch(items: &[OrdnanceSnap]) -> Vec<u8> {
    let count = items.len().min(MAX_ORDNANCE_BATCH);
    let mut out = Vec::with_capacity(1 + count * ORDNANCE_SNAP_LEN);
    out.push(count as u8);
    for it in &items[..count] {
        out.extend_from_slice(&it.id.to_be_bytes());
        out.push(it.kind);
        out.push(it.flags);
        for p in it.pos {
            out.extend_from_slice(&p.to_be_bytes());
        }
        for v in it.vel {
            out.extend_from_slice(&v.to_be_bytes());
        }
    }
    out
}

pub fn decode_ordnance_batch(d: &[u8]) -> Option<Vec<OrdnanceSnap>> {
    let &count_b = d.first()?;
    let count = count_b as usize;
    if count > MAX_ORDNANCE_BATCH || d.len() != 1 + count * ORDNANCE_SNAP_LEN {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let s = &d[1 + i * ORDNANCE_SNAP_LEN..1 + (i + 1) * ORDNANCE_SNAP_LEN];
        let id = u32::from_be_bytes([s[0], s[1], s[2], s[3]]);
        let kind = s[4];
        let flags = s[5];
        let pos = [read_f64_be(s, 6)?, read_f64_be(s, 14)?, read_f64_be(s, 22)?];
        let vel = [read_f32_be(s, 30)?, read_f32_be(s, 34)?, read_f32_be(s, 38)?];
        out.push(OrdnanceSnap { id, kind, flags, pos, vel });
    }
    Some(out)
}

pub const LOCK_LEN: usize = 3 + 24 + 12;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LockMsg {
    pub state: u8,
    pub progress: u8,
    pub has_target: bool,
    pub target_pos: [f64; 3],
    pub target_half: [f32; 3],
}

impl LockMsg {
    pub fn encode(&self) -> [u8; LOCK_LEN] {
        let mut out = [0u8; LOCK_LEN];
        out[0] = self.state;
        out[1] = self.progress;
        out[2] = u8::from(self.has_target);
        for (i, p) in self.target_pos.iter().enumerate() {
            let start = 3 + i * 8;
            out[start..start + 8].copy_from_slice(&p.to_be_bytes());
        }
        for (i, h) in self.target_half.iter().enumerate() {
            let start = 27 + i * 4;
            out[start..start + 4].copy_from_slice(&h.to_be_bytes());
        }
        out
    }

    pub fn decode(d: &[u8]) -> Option<LockMsg> {
        if d.len() != LOCK_LEN {
            return None;
        }
        let has_target = match d[2] {
            0 => false,
            1 => true,
            _ => return None,
        };
        let target_pos = [read_f64_be(d, 3)?, read_f64_be(d, 11)?, read_f64_be(d, 19)?];
        let target_half = [read_f32_be(d, 27)?, read_f32_be(d, 31)?, read_f32_be(d, 35)?];
        Some(LockMsg {
            state: d[0],
            progress: d[1],
            has_target,
            target_pos,
            target_half,
        })
    }
}

pub const BLAST_LEN: usize = 1 + 4 + 24;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlastMsg {
    pub kind: u8,
    pub radius: f32,
    pub pos: [f64; 3],
}

impl BlastMsg {
    pub fn encode(&self) -> [u8; BLAST_LEN] {
        let mut out = [0u8; BLAST_LEN];
        out[0] = self.kind;
        out[1..5].copy_from_slice(&self.radius.to_be_bytes());
        for (i, p) in self.pos.iter().enumerate() {
            let start = 5 + i * 8;
            out[start..start + 8].copy_from_slice(&p.to_be_bytes());
        }
        out
    }

    pub fn decode(d: &[u8]) -> Option<BlastMsg> {
        if d.len() != BLAST_LEN {
            return None;
        }
        let radius = read_f32_be(d, 1)?;
        let pos = [read_f64_be(d, 5)?, read_f64_be(d, 13)?, read_f64_be(d, 21)?];
        Some(BlastMsg { kind: d[0], radius, pos })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proto_ordnance_lock_blast_round_trips_and_validates() {
        assert_eq!(CH_ORDNANCE, "sbw:ordnance");
        assert_eq!(CH_LOCK, "sbw:lock");
        assert_eq!(CH_BLAST, "sbw:blast");

        let snaps = vec![
            OrdnanceSnap {
                id: 42,
                kind: 4,
                flags: ORDNANCE_FLAG_SMOKING,
                pos: [100.5, 64.25, -20.75],
                vel: [1.5, 0.25, -2.0],
            },
            OrdnanceSnap {
                id: 7,
                kind: 0,
                flags: 0,
                pos: [0.0, 70.0, 0.0],
                vel: [4.0, 0.0, 0.0],
            },
        ];
        let enc = encode_ordnance_batch(&snaps);
        assert_eq!(enc.len(), 1 + 2 * ORDNANCE_SNAP_LEN);
        assert_eq!(ORDNANCE_SNAP_LEN, 42);
        assert_eq!(decode_ordnance_batch(&enc), Some(snaps));
        assert_eq!(decode_ordnance_batch(&[]), None);
        assert_eq!(decode_ordnance_batch(&enc[..enc.len() - 1]), None);
        let mut bad_enc = enc.clone();
        bad_enc[7..15].copy_from_slice(&f64::NAN.to_be_bytes());
        assert_eq!(decode_ordnance_batch(&bad_enc), None);
        let many = vec![OrdnanceSnap::default(); 70];
        let many_enc = encode_ordnance_batch(&many);
        assert_eq!(decode_ordnance_batch(&many_enc).unwrap().len(), 64);

        let lk = LockMsg {
            state: 2,
            progress: 100,
            has_target: true,
            target_pos: [12.5, 80.0, -45.25],
            target_half: [0.6, 0.9, 0.6],
        };
        let lk_enc = lk.encode();
        assert_eq!(lk_enc.len(), 39);
        assert_eq!(LockMsg::decode(&lk_enc), Some(lk));
        assert_eq!(LockMsg::decode(&lk_enc[..10]), None);
        let mut lk_bad_bool = lk_enc;
        lk_bad_bool[2] = 2;
        assert_eq!(LockMsg::decode(&lk_bad_bool), None);
        let mut lk_nan = lk_enc;
        lk_nan[27..31].copy_from_slice(&f32::INFINITY.to_be_bytes());
        assert_eq!(LockMsg::decode(&lk_nan), None);

        let bl = BlastMsg {
            kind: 2,
            radius: 6.05,
            pos: [50.0, 64.0, 12.0],
        };
        let bl_enc = bl.encode();
        assert_eq!(bl_enc.len(), 29);
        assert_eq!(BlastMsg::decode(&bl_enc), Some(bl));
        assert_eq!(BlastMsg::decode(&bl_enc[..12]), None);
        let mut bl_nan = bl_enc;
        bl_nan[1..5].copy_from_slice(&f32::NAN.to_be_bytes());
        assert_eq!(BlastMsg::decode(&bl_nan), None);
    }
}
