fn sbw_car_render(
    game: &crate::game::Game<'_>,
    mob: &crate::game::NativeMobRender<'_>,
    draw: &mut crate::game::BlockEntityDraw,
    drawn: &mut bool,
) {
    let Some(def) = horizon_client::mobs::sbw_vehicle_defs::vehicle(mob.kind) else {
        return;
    };
    if *drawn {
        return;
    }
    // shortcut: yalnız Sodayo ailesinin parça pivotları (model px, build_vehicle_content.py çıktısı); yeni araç gelince VehicleDef alanına taşı.
    const PARTS: [(&str, [f32; 3]); 5] = [
        ("wheel_fl", [2.91229, 10.98149, -8.59971]),
        ("wheel_fr", [13.08771, 10.98149, -8.59971]),
        ("wheel_rl", [2.18337, 10.98149, 15.38849]),
        ("wheel_rr", [13.81663, 10.98149, 15.38849]),
        ("steer", [4.57026, 15.56711, -0.51538]),
    ];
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

    // Modelin önü -Z, Horizon mob pozunda ileri yön +Z.
    draw.push();
    draw.rotate_about([0.0, 1.0, 0.0], 180.0 + mob.body_yaw - yaw, [0.0; 3]);
    draw.scale([def.world_scale; 3]);
    let stack = horizon_client::items::ItemStack::new(def.model, 1);
    game.native_draw_item(
        draw,
        &stack,
        horizon_assets::item_model::DisplayContext::None,
        None,
        mob.id as i32,
    );

    // Tekerlek ve direksiyon ayrı parçalar (tools/build_vehicle_content.py PARTS).
    // scratch: [1] tekerlek açısı (derece), [2] direksiyon (-1..1), [3] hız (blok/tick).
    // shortcut: yalnız binilen aracın görsel durumu bilinir (sbw_world::vehicle_view, tek oyunculu);
    // diğer araçlar dururken çizilir. Çok oyunculuda bu alanlar ağ üzerinden taşınmalı.
    let view = if game.riding == Some(mob.id) { crate::game::sbw_world::vehicle_view() } else { [0.0; 5] };
    let (wheel, steer) = (view[2] + view[4] * mob.partial / WHEEL_RADIUS * 57.29578, view[3]);
    for (part, pivot_px) in PARTS {
        // Model pikseli -> çizim uzayı (blok, öğe merkezi 8 px). DOGRULANMADI: native_draw_item None bağlamında -0.5 kaydırıyor varsayımı.
        let pivot = pivot_px.map(|v| (v - 8.0) / 16.0);
        draw.push();
        match part {
            "steer" => draw.rotate_about([0.0, 0.0, 1.0], steer * STEER_WHEEL_DEGREES, pivot),
            _ => {
                if part.starts_with("wheel_f") {
                    draw.rotate_about([0.0, 1.0, 0.0], -steer * FRONT_WHEEL_DEGREES, pivot);
                }
                draw.rotate_about([1.0, 0.0, 0.0], -wheel, pivot);
            }
        }
        let stack = horizon_client::items::ItemStack::new(&format!("{}_{part}", def.model), 1);
        game.native_draw_item(
            draw,
            &stack,
            horizon_assets::item_model::DisplayContext::None,
            None,
            mob.id as i32,
        );
        draw.pop();
    }

    // Taret (yaw) ve namlu (pitch); pivotlar tools/build_vehicle_content.py çıktısı (model px).
    // Dönüş yönleri DOGRULANMADI: yaw pozitif = rotate_about(Y, -yaw) (tekerlek direksiyonuyla aynı kural), pitch yukarı = +X.
    let turret_px = match def.id {
        "sbw:sodayo_pick_up_hmg" => Some(([8.0, 22.20328, 14.98578], [8.0, 22.20327, 14.98577], false)),
        "sbw:sodayo_pick_up_rocket" => Some(([8.0, 18.83254, 15.50779], [8.0, 22.62288, 16.69227], true)),
        "sbw:sodayo_pick_up_tow" => Some(([8.0, 18.3551, 16.74694], [8.0, 19.55557, 16.74694], true)),
        _ => None,
    };
    // Üçüncü alan: taret kemiğinin kendi modeli var mı (HMG'de taretin dışında küp yok, yalnız namlu alt ağacı).
    // Birinci şahıs nişancı: taret/namlu görüşü kapatmasın diye çizilmez (kullanıcı isteği).
    let local_gunner = game.riding == Some(mob.id)
        && game.camera_type.first_person()
        && def.turret.is_some_and(|t| t.controller == crate::game::sbw_car_drive::local_seat());
    let turret_px = turret_px.filter(|_| !local_gunner);
    if let Some((turret_px, barrel_px, has_turret)) = turret_px {
        let (turret_yaw, barrel_pitch) = (view[0], view[1]);
        let turret_pivot = turret_px.map(|v| (v - 8.0) / 16.0);
        let barrel_pivot = barrel_px.map(|v| (v - 8.0) / 16.0);
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], -turret_yaw, turret_pivot);
        if has_turret {
            let stack = horizon_client::items::ItemStack::new(&format!("{}_turret", def.model), 1);
            game.native_draw_item(
                draw,
                &stack,
                horizon_assets::item_model::DisplayContext::None,
                None,
                mob.id as i32,
            );
        }
        draw.push();
        draw.rotate_about([1.0, 0.0, 0.0], barrel_pitch, barrel_pivot);
        // Atışta namlu tepmesi: 80 ms'de geri gelir (modelin önü -Z, geri = +Z).
        let kick = (1.0 - crate::game::sbw_world::turret_shot_age() / 0.08).max(0.0);
        if kick > 0.0 && game.riding == Some(mob.id) {
            draw.translate([0.0, 0.0, 0.06 * kick]);
        }
        let stack = horizon_client::items::ItemStack::new(&format!("{}_barrel", def.model), 1);
        game.native_draw_item(
            draw,
            &stack,
            horizon_assets::item_model::DisplayContext::None,
            None,
            mob.id as i32,
        );
        draw.pop();
        draw.pop();
    }
    draw.pop();

    *drawn = true;
}

