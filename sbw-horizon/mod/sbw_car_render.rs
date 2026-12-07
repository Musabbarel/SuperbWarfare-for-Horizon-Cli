fn sbw_car_render(
    game: &crate::game::Game<'_>,
    mob: &crate::game::NativeMobRender<'_>,
    draw: &mut crate::game::BlockEntityDraw,
    drawn: &mut bool,
) {
    if *drawn {
        return;
    }
    // G1: Kapalı araç/tank koltuklarındaki uzak oyuncuların 3. şahıs modeli gövdeden dışarı taşmasın.
    if mob.kind == "minecraft:player" {
        if let Some(vid) = game.mobs.iter().find(|m| m.id == mob.id).and_then(|m| m.extra.mount)
            && let Some(car) = game.mobs.iter().find(|m| m.id == vid)
            && let Some(cdef) = horizon_client::mobs::sbw_vehicle_defs::vehicle(&car.kind.id)
            && cdef.seats.iter().any(|s| s.hide_rider)
        {
            *drawn = true;
        }
        return;
    }
    let Some(def) = horizon_client::mobs::sbw_vehicle_defs::vehicle(mob.kind) else {
        return;
    };
    // 1. şahısta binilen hava aracı veya kapalı/silahlı koltuktayken kendi gövdesi görüşü kapatmasın.
    let riding_now = game.riding == Some(mob.id);
    let local_seat_now = crate::game::sbw_car_drive::local_seat();
    if riding_now
        && game.camera_type.first_person()
        && (def.is_air()
            || def
                .seats
                .get(local_seat_now)
                .is_some_and(|s| !s.weapons.is_empty() || s.hide_rider))
    {
        *drawn = true;
        return;
    }
    const WHEEL_RADIUS: f32 = 0.5;
    const FRONT_WHEEL_DEGREES: f32 = 30.0;
    const STEER_WHEEL_DEGREES: f32 = 120.0;

    // Sürüş ağdaki yRot'u günceller. Gövde açısı dururken başa doğru
    // kayabildiği için hazır çizim pozunu araç yönüne getir.
    let yaw = game.mobs.iter().find(|entity| entity.id == mob.id).map_or(
        mob.body_yaw,
        |entity| {
            entity.previous_yaw
                + horizon_client::mobs::living::wrap(entity.yaw - entity.previous_yaw) * mob.partial
        },
    );

    // Tüm araçların görseli sunucudan (`sbw:vstate`) gelir; çok oyunculuda herkes taret/pervaneyi görür.
    let view = crate::game::sbw_world::client_view(mob.id);
    // Modelin önü -Z, Horizon mob pozunda ileri yön +Z.
    draw.push();
    draw.rotate_about([0.0, 1.0, 0.0], 180.0 + mob.body_yaw - yaw, [0.0; 3]);
    if crate::game::sbw_world::client_broken(mob.id) {
        // Broken (enkaz) durumu: gövde hafif çökmüş ve yana eğilmiş görünür.
        draw.translate([0.0, -0.18, 0.0]);
        draw.rotate_about([0.0, 0.0, 1.0], 7.0, [0.0; 3]);
    } else {
        if view.pitch_deg.abs() > 0.05 {
            draw.rotate_about([1.0, 0.0, 0.0], view.pitch_deg, [0.0; 3]);
        }
        if view.roll_deg.abs() > 0.05 {
            draw.rotate_about([0.0, 0.0, 1.0], view.roll_deg, [0.0; 3]);
        }
    }
    draw.scale([def.world_scale; 3]);
    let stack = horizon_client::items::ItemStack::new(def.model, 1);
    game.native_draw_item(
        draw,
        &stack,
        horizon_assets::item_model::DisplayContext::None,
        None,
        mob.id as i32,
    );

    // Hareketli parçalar (VehicleDef.parts; tools/build_vehicle_content.py PARTS) ayrı eşyalar.
    let (wheel, steer) = (view.wheel + view.speed * mob.partial / WHEEL_RADIUS * 57.29578, view.steer);
    for part in def.parts {
        // Model pikseli -> çizim uzayı (blok, öğe merkezi 8 px). DOGRULANMADI: native_draw_item None bağlamında -0.5 kaydırıyor varsayımı.
        let pivot = part.pivot_px.map(|v| (v - 8.0) / 16.0);
        draw.push();
        match part.kind {
            horizon_client::mobs::sbw_vehicle_defs::PartKind::Steer => {
                draw.rotate_about([0.0, 0.0, 1.0], steer * STEER_WHEEL_DEGREES, pivot);
            }
            horizon_client::mobs::sbw_vehicle_defs::PartKind::Wheel { front } => {
                if front {
                    draw.rotate_about([0.0, 1.0, 0.0], -steer * FRONT_WHEEL_DEGREES, pivot);
                }
                draw.rotate_about([1.0, 0.0, 0.0], -wheel, pivot);
            }
            horizon_client::mobs::sbw_vehicle_defs::PartKind::Track { left } => {
                draw.rotate_about([1.0, 0.0, 0.0], -view.tracks[usize::from(!left)], pivot);
            }
            horizon_client::mobs::sbw_vehicle_defs::PartKind::Rudder => {
                draw.rotate_about([0.0, 1.0, 0.0], -steer * 35.0, pivot);
            }
            horizon_client::mobs::sbw_vehicle_defs::PartKind::Propeller { invert } => {
                let spin = if invert { -view.prop_deg } else { view.prop_deg };
                draw.rotate_about([0.0, 0.0, 1.0], spin, pivot);
            }
            horizon_client::mobs::sbw_vehicle_defs::PartKind::MainRotor => {
                draw.rotate_about([0.0, 1.0, 0.0], view.main_rotor_deg, pivot);
            }
            horizon_client::mobs::sbw_vehicle_defs::PartKind::TailRotor => {
                draw.rotate_about([1.0, 0.0, 0.0], view.tail_rotor_deg, pivot);
            }
            horizon_client::mobs::sbw_vehicle_defs::PartKind::AirProp { axis_y } => {
                let axis = if axis_y { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
                draw.rotate_about(axis, view.prop_deg, pivot);
            }
        }
        let stack = horizon_client::items::ItemStack::new(&format!("{}_{}", def.model, part.name), 1);
        game.native_draw_item(
            draw,
            &stack,
            horizon_assets::item_model::DisplayContext::None,
            None,
            mob.id as i32,
        );
        draw.pop();
    }

    // Taretler (yaw) ve namlular (pitch), iç içe: çocuk taret ebeveynin dönüşü içinde çizilir (yığıtla gezilir).
    // Dönüş yönleri DOGRULANMADI: yaw pozitif = rotate_about(Y, -yaw) (tekerlek direksiyonuyla aynı kural), pitch yukarı = +X.
    // Birinci şahıs: yerel nişancının kendi taret/namlusu görüşü kapatmasın diye çizilmez (kullanıcı isteği).
    let riding = game.riding == Some(mob.id);
    let local_seat = crate::game::sbw_car_drive::local_seat();
    let hide_own = riding && game.camera_type.first_person();
    let shot = crate::game::sbw_world::client_shot(mob.id);
    // (taret, çıkış mı): çıkışta yaw dönüşünün push'u kapatılır.
    let mut pending: Vec<(usize, bool)> =
        def.turrets.iter().enumerate().filter(|(_, t)| t.parent.is_none()).map(|(i, _)| (i, false)).collect();
    while let Some((i, exiting)) = pending.pop() {
        if exiting {
            draw.pop();
            continue;
        }
        let turret = &def.turrets[i];
        let [turret_yaw, barrel_pitch] = view.turrets.get(i).copied().unwrap_or_default();
        let hidden = hide_own && turret.controller == local_seat;
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], -turret_yaw, turret.yaw_px.map(|v| (v - 8.0) / 16.0));
        if let Some(part) = turret.yaw_part.filter(|_| !hidden) {
            let stack = horizon_client::items::ItemStack::new(&format!("{}_{part}", def.model), 1);
            game.native_draw_item(draw, &stack, horizon_assets::item_model::DisplayContext::None, None, mob.id as i32);
        }
        if let Some(part) = turret.pitch_part.filter(|_| !hidden) {
            draw.push();
            draw.rotate_about([1.0, 0.0, 0.0], barrel_pitch, turret.pitch_px.map(|v| (v - 8.0) / 16.0));
            // Atışta namlu tepmesi: 80 ms'de geri gelir (modelin önü -Z, geri = +Z).
            let kick = shot.filter(|&(_, t)| t == i).map_or(0.0, |(age, _)| (1.0 - age / 0.08).max(0.0));
            if kick > 0.0 {
                draw.translate([0.0, 0.0, 0.06 * kick]);
            }
            let stack = horizon_client::items::ItemStack::new(&format!("{}_{part}", def.model), 1);
            game.native_draw_item(draw, &stack, horizon_assets::item_model::DisplayContext::None, None, mob.id as i32);
            draw.pop();
        }
        pending.push((i, true));
        pending.extend(def.turrets.iter().enumerate().filter(|(_, c)| c.parent == Some(i)).map(|(c, _)| (c, false)));
    }
    draw.pop();

    *drawn = true;
}

