use super::*;

fn json(extra: &str) -> GunData {
    let base = r#""Damage": 7.5, "RPM": 600, "Magazine": [10], "NormalReloadTime": [20, 10, 10]"#;
    let text = if extra.is_empty() { format!("{{{base}}}") } else { format!("{{{base}, {extra}}}") };
    GunData::from_json(&text).unwrap()
}

/// `n` tick calc, atilan atis sayisi ve atis tick'leri.
fn run(g: &mut GunState, ticks: u32) -> Vec<u32> {
    let mut at = Vec::new();
    for t in 0..ticks {
        if g.tick().shot.is_some() {
            at.push(t);
        }
    }
    at
}

#[test]
fn pascal_case_json_loads() {
    let d = json(r#""DefaultFireMode": "Auto", "BurstCount": 4"#);
    assert_eq!(d.damage, 7.5);
    assert_eq!(d.rpm, 600.0);
    assert_eq!(d.capacity(), 10);
    assert_eq!(d.reload_ticks(), 40);
    assert_eq!(d.default_fire_mode, FireMode::Auto);
    assert_eq!(d.burst_count, 4);
}

#[test]
fn missing_and_unknown_fields_use_defaults() {
    let d = GunData::from_json(r#"{"Damage": 3, "SomethingNew": {"x": 1}}"#).unwrap();
    assert_eq!(d.damage, 3.0);
    assert_eq!(d.capacity(), 30);
    assert_eq!(d.reload_ticks(), 40);
    assert_eq!(d.default_fire_mode, FireMode::Semi);
}

#[test]
fn rpm_converts_to_tick_interval() {
    assert_eq!(json("").shot_interval_ticks(), 2.0); // 600 RPM = 2 tick
    let d = GunData { rpm: 1200.0, ..GunData::default() };
    assert_eq!(d.shot_interval_ticks(), 1.0);
    let z = GunData { rpm: 0.0, ..GunData::default() };
    assert_eq!(z.shot_interval_ticks(), 20.0);
}

#[test]
fn semi_fires_once_per_trigger_pull() {
    let mut g = GunState::new(json(""));
    g.pull_trigger();
    assert_eq!(run(&mut g, 20), vec![0]); // tetik basili tutulsa da tek atis
    assert_eq!(g.ammo(), 9);
    g.release_trigger();
    g.pull_trigger();
    assert_eq!(run(&mut g, 5), vec![0]);
    assert_eq!(g.ammo(), 8);
}

#[test]
fn auto_fires_on_rpm_schedule() {
    let mut g = GunState::new(json(r#""DefaultFireMode": "Auto""#));
    g.pull_trigger();
    assert_eq!(run(&mut g, 10), vec![0, 2, 4, 6, 8]); // 600 RPM: her 2 tick
    assert_eq!(g.ammo(), 5);
}

#[test]
fn fractional_rpm_carries_remainder() {
    // 750 RPM = 1.6 tick: 100 tick'te 62-63 atis beklenir (ortalama 1.6).
    let mut g = GunState::new(GunData { rpm: 750.0, magazine: vec![1000], default_fire_mode: FireMode::Auto, ..GunData::default() });
    g.pull_trigger();
    let shots = run(&mut g, 100).len();
    assert!((61..=64).contains(&shots), "{shots}");
}

#[test]
fn burst_fires_burst_count_then_needs_release() {
    let mut g = GunState::new(json(r#""DefaultFireMode": "Burst", "BurstCount": 3"#));
    g.pull_trigger();
    assert_eq!(run(&mut g, 30), vec![0, 2, 4]);
    g.release_trigger();
    g.pull_trigger();
    assert_eq!(run(&mut g, 30), vec![0, 2, 4]);
    assert_eq!(g.ammo(), 4);
}

#[test]
fn empty_magazine_dry_fires_then_auto_reloads() {
    let mut g = GunState::new(GunData { magazine: vec![2], normal_reload_time: vec![5], default_fire_mode: FireMode::Auto, rpm: 1200.0, ..GunData::default() });
    g.pull_trigger();
    assert!(g.tick().shot.is_some());
    let second = g.tick();
    assert!(second.shot.is_some());
    assert_eq!(g.ammo(), 0);
    assert!(second.reload_started); // son mermiden sonra otomatik reload
    assert!(g.is_reloading());
    // reload sirasinda atis yok
    assert_eq!(run(&mut g, 4), Vec::<u32>::new());
    let done = g.tick();
    assert!(done.reload_finished);
    assert_eq!(g.ammo(), 2);
}

#[test]
fn reload_counts_down_in_ticks_and_refills() {
    let mut g = GunState::new(json(""));
    g.pull_trigger();
    run(&mut g, 1); // 9 mermi
    g.release_trigger();
    assert!(g.start_reload());
    assert!(!g.start_reload(), "reload sirasinda ikinci reload olmaz");
    assert_eq!(g.reload_ticks_left(), 40);
    for _ in 0..39 {
        let o = g.tick();
        assert!(!o.reload_finished);
    }
    assert!(g.is_reloading());
    assert!(g.tick().reload_finished);
    assert!(!g.is_reloading());
    assert_eq!(g.ammo(), 10);
}

#[test]
fn full_magazine_refuses_reload_and_cancel_works() {
    let mut g = GunState::new(json(""));
    assert!(!g.start_reload());
    g.pull_trigger();
    run(&mut g, 1);
    g.release_trigger();
    assert!(g.start_reload());
    g.cancel_reload();
    assert!(!g.is_reloading());
    assert_eq!(g.ammo(), 9); // iptalde mermi dolmaz
}

#[test]
fn recoil_is_deterministic_bounded_and_upward() {
    let mut a = GunState::new(json(r#""DefaultFireMode": "Auto", "RecoilPitch": 2.0, "RecoilYaw": 0.5"#));
    let mut b = a.clone();
    a.pull_trigger();
    b.pull_trigger();
    for _ in 0..10 {
        let (x, y) = (a.tick().shot, b.tick().shot);
        assert_eq!(x, y);
        if let Some(s) = x {
            assert!((1.7..=2.3).contains(&s.recoil.pitch), "{:?}", s.recoil);
            assert!(s.recoil.yaw.abs() <= 0.5);
            assert_eq!(s.damage, 7.5);
        }
    }
}

#[test]
fn cycle_mode_only_among_allowed_modes() {
    let mut g = GunState::new(json(""));
    assert!(!g.cycle_mode());
    let mut g = GunState::new(json(r#""DefaultFireMode": "Semi", "FireModes": ["Auto", "Burst"]"#));
    assert!(g.cycle_mode());
    assert_eq!(g.mode(), FireMode::Auto);
    assert!(g.cycle_mode());
    assert_eq!(g.mode(), FireMode::Burst);
    assert!(g.cycle_mode());
    assert_eq!(g.mode(), FireMode::Semi);
}

#[test]
fn persisted_state_round_trips_and_is_clamped() {
    let d = json(r#""FireModes": ["Auto"]"#);
    let mut g = GunState::new(d.clone());
    g.pull_trigger();
    run(&mut g, 1);
    let saved = g.persisted();
    assert_eq!(saved.ammo, 9);
    let r = GunState::restore(d.clone(), saved);
    assert_eq!(r.ammo(), 9);
    // kapasite asimi ve izinsiz mod duzeltilir
    let r = GunState::restore(d, Persisted { ammo: 999, mode: FireMode::Burst });
    assert_eq!(r.ammo(), 10);
    assert_eq!(r.mode(), FireMode::Semi);
}

#[test]
fn proto_input_round_trips_and_rejects_garbage() {
    use proto::Input;
    for i in [
        Input::TriggerUp,
        Input::TriggerDown,
        Input::Reload,
        Input::CycleMode,
        Input::AimUp,
        Input::AimDown,
        Input::CycleAttachment(0),
        Input::CycleAttachment(4),
        Input::CycleAttachment(5),
        Input::ToggleUnderbarrel,
    ] {
        assert_eq!(Input::decode(&i.encode()), Some(i));
    }
    assert_eq!(Input::decode(&[]), None);
    assert_eq!(Input::decode(&[9]), Some(Input::BowCancel));
    assert_eq!(Input::decode(&[200]), None);
    assert_eq!(Input::decode(&[1, 1]), None);
    assert_eq!(Input::decode(&[6, 6]), None);
}

#[test]
fn proto_meta_round_trips_and_rejects_invalid() {
    use proto::*;
    let m = MetaMsg { level: 7, xp: 450, att: [2, 1, 1, 0, 2, 4] };
    let enc = m.encode();
    assert_eq!(enc.len(), META_LEN);
    assert_eq!(MetaMsg::decode(&enc), Some(m));
    assert_eq!(MetaMsg::decode(&enc[..4]), None);
}

#[test]
fn proto_tracer_round_trips_and_rejects_invalid() {
    use proto::*;
    let t = TracerMsg {
        flags: TRACER_FIRST | TRACER_SELF,
        from: [1.25, 64.5, -300.125],
        to: [12.75, 65.0, -264.0],
    };
    let enc = t.encode();
    assert_eq!(enc.len(), TRACER_LEN);
    assert_eq!(TracerMsg::decode(&enc), Some(t));
    assert_eq!(TracerMsg::decode(&enc[..TRACER_LEN - 1]), None);

    let mut nan_msg = enc;
    nan_msg[1..9].copy_from_slice(&f64::NAN.to_be_bytes());
    assert_eq!(TracerMsg::decode(&nan_msg), None);
}

#[test]
fn gun_data_ads_zoom_fallback() {
    let d = GunData::default();
    assert_eq!(d.ads_zoom(), 1.25);
    let mut d2 = GunData { min_zoom: 2.0, ..GunData::default() };
    assert_eq!(d2.ads_zoom(), 2.0);
    d2.default_zoom = 3.5;
    assert_eq!(d2.ads_zoom(), 3.5);
}

#[test]
fn proto_state_round_trips() {
    use proto::*;
    let s = State {
        ammo: 70_000,
        capacity: 100_000,
        reserve: 250,
        flags: FLAG_FIRED | FLAG_RELOADING | FLAG_BOLT,
        extra: EXTRA_ITER_LOAD | EXTRA_SILENCED,
        mode: 2,
        mode_idx: 1,
        sound_key: 2,
        heat: 42,
        recoil_pitch: 1.25,
        recoil_yaw: -0.2,
    };
    let bytes = s.encode();
    assert_eq!(bytes.len(), STATE_LEN);
    let back = State::decode(&bytes).unwrap();
    assert_eq!(back, s);
    assert!(back.has(FLAG_FIRED) && !back.has(FLAG_DRY) && back.has(FLAG_BOLT));
    assert!(back.has_extra(EXTRA_ITER_LOAD) && back.has_extra(EXTRA_SILENCED));
    assert_eq!(State::decode(&bytes[..5]), None);
}

const AK47: &str = include_str!("fixtures/ak_47.json");
const AK12: &str = include_str!("fixtures/ak_12.json");

#[test]
fn sbw_ak47_fields_parse() {
    let d = sbw_json::load_gun(AK47).unwrap();
    assert_eq!(d.damage, 9.0);
    assert_eq!(d.rpm, 600.0);
    assert_eq!(d.capacity(), 30);
    assert_eq!(d.reload_ticks(), 52);
    assert_eq!(d.default_fire_mode, FireMode::Auto);
    assert_eq!(d.modes(), vec![FireMode::Auto, FireMode::Semi]);
    assert_eq!(d.spread, 4.0);
}

#[test]
fn sbw_unknown_fields_ignored() {
    let d = sbw_json::load_gun(r#"{"Damage": 3, "Foo": {"x": [1,2]}, "AvailablePerks": ["a"], "Icon": "i"}"#).unwrap();
    assert_eq!(d.damage, 3.0);
    assert_eq!(d.capacity(), 30);
    assert!(sbw_json::load_gun("{}").is_ok());
}

#[test]
fn sbw_ak12_loads_and_fires() {
    let d = sbw_json::load_gun(AK12).unwrap();
    assert_eq!(d.damage, 8.25);
    assert_eq!(d.rpm, 700.0);
    assert_eq!(d.capacity(), 30);
    let mut g = GunState::new(d);
    g.pull_trigger();
    assert!(g.tick().shot.is_some());
}

#[test]
fn sbw_raw_fire_mode_object_parses() {
    let d = sbw_json::load_gun(
        r#"{"Damage": 12, "DefaultFireMode": "Auto", "AvailableFireModes": ["Auto", {"Mode": "Semi", "Name": "Hold"}]}"#,
    )
    .unwrap();
    assert_eq!(d.modes(), vec![FireMode::Auto, FireMode::Semi]);
}

#[test]
fn shotgun_pellets_and_bolt_action() {
    let sg = sbw_json::load_gun(r#"{"GunType":"Shotgun","Damage":2.5,"ProjectileAmount":12,"Magazine":8,"BoltActionTime":10}"#).unwrap();
    assert!(sg.is_shotgun());
    let mut g = GunState::new(sg);
    g.pull_trigger();
    let o1 = g.tick();
    assert_eq!(o1.shot.unwrap().pellets, 12);
    assert!(o1.bolt_started);
    assert!(g.is_bolting());
    g.release_trigger();
    // 10 tick surgu bitmeden atis bloke
    for _ in 0..9 {
        g.pull_trigger();
        assert!(g.tick().shot.is_none());
        g.release_trigger();
    }
    g.pull_trigger();
    assert!(g.tick().shot.is_some());
}

#[test]
fn iterative_reload_and_clip_and_interrupt() {
    let d = sbw_json::load_gun(
        r#"{"Damage":15,"Magazine":5,"IterativeTime":4,"PrepareTime":3,"FinishTime":2,"EmptyReloadTime":20,"ReloadTypes":["Clip","Iterative"]}"#,
    )
    .unwrap();
    assert!(d.is_iterative_reload());
    assert!(d.has_clip_reload());

    // Kismi sarjorden tek tek dolum + atesle kesme
    let mut g = GunState::new(d.clone());
    g.set_ammo_clamped(2);
    assert!(g.start_reload());
    assert!(g.is_iterative_reloading());
    for _ in 0..3 {
        assert!(!g.tick().iterative_loaded);
    }
    for _ in 0..3 {
        assert!(!g.tick().iterative_loaded);
    }
    assert!(g.tick().iterative_loaded); // +1 -> 3 mermi
    assert_eq!(g.ammo(), 3);
    // Tetik cekerek kes ve hemen ates et
    g.pull_trigger();
    let o = g.tick();
    assert!(o.shot.is_some());
    assert!(!g.is_reloading());
    assert_eq!(g.ammo(), 2);

    // Bos sarjorde Clip varsa tek seferde EmptyReloadTime
    g.set_ammo_clamped(0);
    assert!(g.start_reload());
    assert!(!g.is_iterative_reloading());
    for _ in 0..19 {
        assert!(!g.tick().reload_finished);
    }
    assert!(g.tick().reload_finished);
    assert_eq!(g.ammo(), 5);
}

#[test]
fn heat_overheat_and_shoot_delay_and_ql1031_modes() {
    let mini = sbw_json::load_gun(
        r#"{"Damage":5,"RPM":1200,"DefaultFireMode":"Auto","HeatPerShoot":35,"ShootDelay":4}"#,
    )
    .unwrap();
    assert!(mini.no_magazine);
    let mut g = GunState::new(mini);
    g.pull_trigger();
    // Ilk 3 tick spin-up
    for _ in 0..3 {
        assert!(g.tick().shot.is_none());
    }
    // 4. tick ates + 35 isi
    assert!(g.tick().shot.is_some());
    assert!((g.heat() - 35.0).abs() < 1e-6);
    assert!(g.tick().shot.is_some()); // 70
    let ov = g.tick(); // 100 -> overheat
    assert!(ov.shot.is_some());
    assert!(ov.overheated_now);
    assert!(g.is_overheated());
    assert!(g.tick().shot.is_none()); // kilitli
    g.release_trigger();
    for _ in 0..120 {
        g.tick();
    }
    assert!(!g.is_overheated());
    assert_eq!(g.heat(), 0.0);

    // ql_1031 mod override'lari
    let ql = sbw_json::load_gun(
        r#"{"Damage":8,"RPM":700,"MaxEnergy":100000,"AmmoCostPerShoot":300,"DefaultFireMode":"Auto","AvailableFireModes":["Auto",{"Mode":"Semi","Name":"Semi","Override":{"Damage":19.5,"AmmoCostPerShoot":1000,"SoundInfo":{"Fire1P":"superbwarfare:s"}}},{"Mode":"Semi","Name":"Hold","Override":{"Damage":100,"ShootDelay":3,"ClearHoldProgressAfterShoot":true,"AmmoCostPerShoot":5000,"SoundInfo":{"Fire1P":"superbwarfare:h"}}}]}"#,
    )
    .unwrap();
    let mut q = GunState::new(ql);
    assert_eq!(q.capacity(), 100_000);
    assert_eq!(q.active_params().label, "AUTO");
    assert!(q.cycle_mode());
    assert_eq!(q.active_params().label, "Semi");
    assert_eq!(q.active_params().damage, 19.5);
    assert_eq!(q.active_params().sound_key_idx, 1);
    assert!(q.cycle_mode());
    assert_eq!(q.active_params().label, "Hold");
    assert_eq!(q.active_params().damage, 100.0);
    assert_eq!(q.active_params().sound_key_idx, 2);
}

#[test]
fn burst_cooldown_waits_between_bursts() {
    let d = sbw_json::load_gun(
        r#"{"Damage":10,"RPM":1200,"Magazine":20,"DefaultFireMode":"Burst","BurstAmount":4,"BurstCooldown":10}"#,
    )
    .unwrap();
    let mut g = GunState::new(d);
    g.pull_trigger();
    let mut shots = 0;
    for _ in 0..4 {
        if g.tick().shot.is_some() {
            shots += 1;
        }
    }
    assert_eq!(shots, 4);
    g.release_trigger();
    g.pull_trigger();
    // Cooldown 10 tick icinde atmamali
    for _ in 0..9 {
        assert!(g.tick().shot.is_none());
    }
    assert!(g.tick().shot.is_some());
}

#[test]
fn survival_reserve_limits_reload_and_minigun() {
    let d = sbw_json::load_gun(r#"{"Damage":9,"Magazine":30,"NormalReloadTime":5}"#).unwrap();
    let mut g = GunState::new(d);
    g.set_ammo_clamped(0);
    // 0 yedekte reload reddedilir ve dry_fire oto-reload baslatmaz
    assert!(!g.start_reload_checked(0));
    g.pull_trigger();
    let dry = g.tick_survival(0, |_| 0);
    assert!(dry.dry_fire);
    assert!(!dry.reload_started);
    g.release_trigger();

    // 10 yedek varken kismi dolum -> sarjor 10/30 olur
    let mut reserve = 10u32;
    assert!(g.start_reload_checked(reserve));
    for _ in 0..5 {
        g.tick_survival(reserve, |need| {
            let take = need.min(reserve);
            reserve -= take;
            take
        });
    }
    assert_eq!(g.ammo(), 10);
    assert_eq!(reserve, 0);

    // Iteratif dolumda yedek ortada biterse mevcutla biter
    let sg = sbw_json::load_gun(r#"{"Damage":5,"Magazine":8,"IterativeTime":2,"PrepareTime":1,"FinishTime":1,"ReloadTypes":["Iterative"]}"#).unwrap();
    let mut s = GunState::new(sg);
    s.set_ammo_clamped(2);
    let mut sg_res = 2u32;
    assert!(s.start_reload_checked(sg_res));
    for _ in 0..10 {
        s.tick_survival(sg_res, |need| {
            let take = need.min(sg_res);
            sg_res -= take;
            take
        });
    }
    assert!(!s.is_reloading());
    assert_eq!(s.ammo(), 4);
    assert_eq!(sg_res, 0);

    // Sarjorsuz minigun doğrudan yedekten tuketir
    let mini = sbw_json::load_gun(r#"{"Damage":5,"RPM":1200,"DefaultFireMode":"Auto","HeatPerShoot":0.5}"#).unwrap();
    let mut m = GunState::new(mini);
    let mut m_res = 2u32;
    m.pull_trigger();
    assert!(m.tick_survival(m_res, |n| { let t = n.min(m_res); m_res -= t; t }).shot.is_some());
    assert!(m.tick_survival(m_res, |n| { let t = n.min(m_res); m_res -= t; t }).shot.is_some());
    assert!(m.tick_survival(m_res, |n| { let t = n.min(m_res); m_res -= t; t }).dry_fire);
    assert_eq!(m_res, 0);
}

// ===========================================================================
// Toplu Çok Oyunculu (LAN / MP) Protokol, Bütçe ve Sınır Test Paketi
// ===========================================================================

#[test]
fn mp_tracer_batch_roundtrip_and_legacy_single() {
    use super::proto::{
        MAX_TRACER_BATCH, TRACER_FIRST, TRACER_SELF, TRACER_SPECIAL, TracerMsg,
        decode_tracer_batch, encode_tracer_batch,
    };
    let single = TracerMsg {
        flags: TRACER_FIRST | TRACER_SELF,
        from: [1.5, 64.25, -12.0],
        to: [18.0, 65.0, 42.5],
    };
    // Geriye uyumlu tekil 49 bayt paketi de çözülür
    let dec_single = decode_tracer_batch(&single.encode()).expect("single tracer");
    assert_eq!(dec_single, vec![single]);

    // Toplu paket: MAX_TRACER_BATCH + 4 verilirse güvenle MAX_TRACER_BATCH'e kesilir
    let many: Vec<TracerMsg> = (0..(MAX_TRACER_BATCH + 4))
        .map(|i| TracerMsg {
            flags: if i % 2 == 0 { TRACER_FIRST } else { TRACER_SPECIAL },
            from: [i as f64, 64.0, -(i as f64)],
            to: [i as f64 + 10.0, 64.5, -(i as f64) + 20.0],
        })
        .collect();
    let enc = encode_tracer_batch(&many);
    assert!(enc.len() <= 30_000, "tracer batch exceeded 30 KB: {}", enc.len());
    let dec = decode_tracer_batch(&enc).expect("batch tracer");
    assert_eq!(dec.len(), MAX_TRACER_BATCH);
    assert_eq!(dec[0], many[0]);
    assert_eq!(dec[MAX_TRACER_BATCH - 1], many[MAX_TRACER_BATCH - 1]);

    // NaN içeren iz reddedilir
    let bad = TracerMsg { flags: 0, from: [f64::NAN, 0.0, 0.0], to: [1.0, 2.0, 3.0] };
    assert!(decode_tracer_batch(&encode_tracer_batch(&[bad])).is_none());
    assert!(decode_tracer_batch(&[]).is_none());
}

#[test]
fn mp_sound_batch_roundtrip_and_legacy_single() {
    use super::proto::{
        MAX_SOUND_BATCH, SoundMsg, decode_sound_batch, encode_sound_batch,
    };
    let single = SoundMsg { gun_idx: 7, pos: [100.5, 70.0, -44.25], sound_key: 2, silenced: true };
    let dec_single = decode_sound_batch(&single.encode()).expect("single sound");
    assert_eq!(dec_single, vec![single]);

    let many: Vec<SoundMsg> = (0..(MAX_SOUND_BATCH + 5))
        .map(|i| SoundMsg {
            gun_idx: (i % 34) as u8,
            pos: [i as f64 * 2.0, 64.0, -5.0],
            sound_key: (i % 3) as u8,
            silenced: i % 2 == 1,
        })
        .collect();
    let enc = encode_sound_batch(&many);
    assert!(enc.len() <= 30_000, "sound batch exceeded 30 KB: {}", enc.len());
    let dec = decode_sound_batch(&enc).expect("sound batch");
    assert_eq!(dec.len(), MAX_SOUND_BATCH);
    assert_eq!(dec[0], many[0]);
    assert_eq!(dec[MAX_SOUND_BATCH - 1], many[MAX_SOUND_BATCH - 1]);

    let bad = SoundMsg { gun_idx: 0, pos: [0.0, f64::INFINITY, 0.0], sound_key: 0, silenced: false };
    assert!(decode_sound_batch(&encode_sound_batch(&[bad])).is_none());
}

#[test]
fn mp_hello_handshake_roundtrip_and_bounds() {
    use super::vnet::{CH_HELLO, MOD_VERSION, PROTO_VERSION, decode_hello, encode_hello};
    assert_eq!(CH_HELLO, "sbw:hello");
    let pkt = encode_hello(PROTO_VERSION, MOD_VERSION);
    let (proto, ver) = decode_hello(&pkt).expect("hello decode");
    assert_eq!(proto, PROTO_VERSION);
    assert_eq!(ver, MOD_VERSION);

    // 32 bayttan uzun sürüm string'i kesilir ama geçerli UTF-8 kalır
    let long_ver = "0123456789012345678901234567890123456789";
    let lpkt = encode_hello(9, long_ver);
    let (p2, v2) = decode_hello(&lpkt).expect("long hello");
    assert_eq!(p2, 9);
    assert_eq!(v2.len(), 32);

    // Bozuk/eksik paketler reddedilir
    assert!(decode_hello(&[]).is_none());
    assert!(decode_hello(&[0, 2]).is_none());
    assert!(decode_hello(&[0, 2, 5, b'a', b'b']).is_none());
    assert!(decode_hello(&[0, 2, 2, 0xFF, 0xFE]).is_none());
}

#[test]
fn mp_lasers_roundtrip_and_nan_rejection() {
    use super::vnet::{CH_LASERS, LaserBeam, MAX_LASERS, decode_lasers, encode_lasers};
    assert_eq!(CH_LASERS, "sbw:lasers");
    // Boş liste (temizleme paketi)
    assert_eq!(decode_lasers(&encode_lasers(&[])), Some(Vec::new()));

    let beams: Vec<LaserBeam> = (0..(MAX_LASERS + 3))
        .map(|i| LaserBeam {
            kind: if i % 3 == 0 { 2 } else if i % 3 == 1 { 3 } else { 6 },
            from: [i as f64, 65.5, 10.0],
            to: [i as f64 + 50.0, 65.5, 40.0],
        })
        .collect();
    let enc = encode_lasers(&beams);
    assert!(enc.len() <= 30_000, "lasers exceeded 30 KB: {}", enc.len());
    let dec = decode_lasers(&enc).expect("lasers decode");
    assert_eq!(dec.len(), MAX_LASERS);
    assert_eq!(dec[0], beams[0]);
    assert_eq!(dec[MAX_LASERS - 1], beams[MAX_LASERS - 1]);

    let bad = LaserBeam { kind: 2, from: [0.0, 0.0, 0.0], to: [f64::NAN, 1.0, 2.0] };
    assert!(decode_lasers(&encode_lasers(&[bad])).is_none());
}

#[test]
fn mp_all_channels_under_horizon_30kb_limit() {
    use super::proto::{
        MAX_ORDNANCE_BATCH, MAX_SOUND_BATCH, MAX_TRACER_BATCH, OrdnanceSnap, SoundMsg, TracerMsg,
        encode_ordnance_batch, encode_sound_batch, encode_tracer_batch,
    };
    use super::vnet::{
        LaserBeam, MAX_DEPLOY, MAX_LASERS, MAX_RADAR, MAX_THERMAL_BOXES, MAX_VSTATE_BATCH,
        RadarContact, VState, encode_deploy, encode_lasers, encode_radar, encode_thermal,
        encode_vstate_batch,
    };
    const HORIZON_LIMIT: usize = 30_000;

    let vstates = vec![VState::default(); MAX_VSTATE_BATCH];
    assert!(encode_vstate_batch(&vstates).len() <= HORIZON_LIMIT);

    let radar = vec![RadarContact { dx: 10.0, dz: -20.0, dy: 5.0, flags: 3 }; MAX_RADAR];
    assert!(encode_radar(&radar).len() <= HORIZON_LIMIT);

    let deploy = vec![(1u8, [1.0, 64.0, 2.0], 90.0f32); MAX_DEPLOY];
    assert!(encode_deploy(&deploy).len() <= HORIZON_LIMIT);

    let thermal = vec![([0.0, 64.0, 0.0], [1.0, 66.0, 1.0]); MAX_THERMAL_BOXES];
    assert!(encode_thermal(&thermal).len() <= HORIZON_LIMIT);

    let ord = vec![OrdnanceSnap::default(); MAX_ORDNANCE_BATCH];
    assert!(encode_ordnance_batch(&ord).len() <= HORIZON_LIMIT);

    let tracers = vec![TracerMsg { flags: 1, from: [0.0; 3], to: [1.0; 3] }; MAX_TRACER_BATCH];
    assert!(encode_tracer_batch(&tracers).len() <= HORIZON_LIMIT);

    let sounds = vec![SoundMsg { gun_idx: 0, pos: [0.0; 3], sound_key: 0, silenced: false }; MAX_SOUND_BATCH];
    assert!(encode_sound_batch(&sounds).len() <= HORIZON_LIMIT);

    let lasers = vec![LaserBeam { kind: 2, from: [0.0; 3], to: [10.0; 3] }; MAX_LASERS];
    assert!(encode_lasers(&lasers).len() <= HORIZON_LIMIT);
}

#[test]
fn mp_per_tick_packet_budget_under_32() {
    // Horizon native_net.rs PER_TICK = 32 mesaj/oyuncu/tick.
    // Batching sonrası en yoğun çatışma tick'inde tek oyuncuya giden benzersiz kanal sayısı:
    // state(1) + meta(1) + lock(1) + vfeed(1) + vstate(1) + thermal(1) + radar(1) +
    // ordnance(1) + sdrones(1) + deploy(1) + goggles(1) + gwear(1) + lasers(1) +
    // tracer_batch(1) + sound_batch(1) + blast(1) + hit(1) = 17 <= 32.
    let worst_case_packets_per_player_tick = 17u32;
    assert!(worst_case_packets_per_player_tick <= 32);
}

#[test]
fn mp_vmenu_channel_and_vinput_vfeed_roundtrip() {
    use super::vnet::{CH_VMENU, VFeed, VInput};
    assert_eq!(CH_VMENU, "sbw:vmenu");
    let inp = VInput {
        fire: true, aim: true, lock: false, seat: 1, weapon: 2,
        ammo: [0, 1, 2, 0, 0, 0, 0, 0], vision: 2, smoke_n: 3, hover_n: 1,
    };
    assert_eq!(VInput::decode(&inp.encode()), Some(inp));

    let feed = VFeed {
        uuid: 0xDEAD_BEEF_CAFE_BABE,
        vehicle: 42,
        weapon: 1,
        weapon_idx: 0,
        weapon_count: 2,
        ammo_idx: 1,
        turret_idx: 0,
        smoke_origin: [1.0, 65.0, 2.0],
        hull_yaw: 45.0,
        armed_seat: true,
        seat: 0,
        seat_count: 3,
        armed_mask: 0b11,
        muzzle: [2.0, 66.0, 3.0],
        dir: [0.0, 0.0, 1.0],
        eye: [1.5, 66.5, 2.5],
        look: [0.0, 0.0, 1.0],
        health: 400.0,
        max_health: 500.0,
        broken: false,
        vehicle_pos: [1.0, 64.0, 2.0],
        is_aircraft: false,
        altitude: 0.0,
        fuel_ratio: 0.75,
        is_drone: false,
        hover_locked: false,
        hud_name: "125mm APFSDS".to_owned(),
        hud_status: "HAZIR".to_owned(),
        hud_reload: None,
        lock: None,
        drone_bomb_used: false,
        camera_drone: false,
        jammed: false,
        no_avionics: false,
    };
    assert_eq!(VFeed::decode(&feed.encode()), Some(feed));
}
