fn sbw_car_bound_at(
    mob: &crate::mobs::Mob,
    position: horizon_core::geometry::Vec3,
) -> std::ops::ControlFlow<Aabb> {
    use crate::mobs::sbw_vehicle_defs::{car_bounds, vehicle};
    if let Some(def) = vehicle(&mob.kind.id) {
        std::ops::ControlFlow::Break(car_bounds(def, position, mob.yaw))
    } else {
        std::ops::ControlFlow::Continue(())
    }
}
