fn sbw_car_dims(mob: &crate::mobs::Mob) -> std::ops::ControlFlow<(f64, f64, f64)> {
    use crate::mobs::sbw_vehicle_defs::{car_dimensions, vehicle};
    if let Some(def) = vehicle(&mob.kind.id) {
        std::ops::ControlFlow::Break(car_dimensions(def))
    } else {
        std::ops::ControlFlow::Continue(())
    }
}
