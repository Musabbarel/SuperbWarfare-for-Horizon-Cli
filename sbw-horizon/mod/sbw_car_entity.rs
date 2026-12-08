use super::Game;
use horizon_client::blocks::Fluid;
use horizon_client::mobs::sbw_vehicle_defs::{Motor, VehicleDef, car_bounds, vehicle};
use horizon_core::geometry::{Aabb, Vec3};
use horizon_world::nbt::{Compound, Tag};

impl Game<'_> {
    pub(super) fn sbw_place_car(&mut self, clicked: [i32; 3], face: [i32; 3]) -> bool {
        let def: &VehicleDef = match self.held() {
            Some(stack) if stack.count > 0 => match vehicle(stack.item.as_ref()) {
                Some(def) => def,
                None => return false,
            },
            _ => return false,
        };
        if face != [0, 1, 0] || !self.may_build() {
            return false;
        }
        let Some(player) = self.native_acting_player() else {
            return false;
        };

        // The clicked block has to support its center. This also places on
        // slabs and other partial blocks at the top of the collision shape.
        // Tekne ise su yüzeyine yerleştirmeye de izin ver.
        let is_boat = matches!(def.motor, Motor::Boat(_)) || def.is_amphibious();
        let top = self
            .native_block_collision(clicked)
            .into_iter()
            .filter(|b| b[0] <= 0.5 && b[3] >= 0.5 && b[2] <= 0.5 && b[5] >= 0.5)
            .map(|b| b[4])
            .reduce(f64::max)
            .or_else(|| {
                is_boat
                    .then(|| self.fluid_height_of(clicked[0], clicked[1], clicked[2], Some(Fluid::Water)))
                    .flatten()
                    .map(|(h, _)| f64::from(h))
            });
        let Some(top) = top else {
            return false;
        };
        let [x, y, z] = clicked.map(f64::from);
        let yaw = player.yaw;
        // The 6.75-long box would otherwise reach back over the player, who
        // counts as an obstacle: start its rear edge at the clicked block.
        let back = def.half_length - def.center_z - 0.5;
        let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
        let mut spawn_y = y + top;
        if is_boat
            && let Some((wh, _)) = self.fluid_height_of(clicked[0], clicked[1] + 1, clicked[2], Some(Fluid::Water))
        {
            spawn_y = y + 1.0 + f64::from(wh) - 0.25;
        }
        let is_airship = matches!(def.motor, Motor::Airship(_));
        let mut position = Vec3::new(x + 0.5 - sin * back, spawn_y, z + 0.5 + cos * back);
        let at_base = [clicked[0], position.y.floor() as i32, clicked[2]];
        let blocked_fluid = if is_boat || is_airship {
            self.native_block(at_base).as_str() == "minecraft:lava"
        } else {
            matches!(self.native_block(at_base).as_str(), "minecraft:water" | "minecraft:lava")
        };
        if blocked_fluid {
            return false;
        }
        let mut placed = false;
        let offsets: &[f64] = if is_airship {
            &[0.0, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0]
        } else {
            &[0.0]
        };
        for &dy in offsets {
            let cand = Vec3::new(position.x, spawn_y + dy, position.z);
            let bounds = car_bounds(def, cand, yaw);
            if self.sbw_car_space_clear(bounds, None) && !self.boat_entity_collision(bounds) {
                position = cand;
                placed = true;
                break;
            }
        }
        if !placed {
            return false;
        }

        let mut nbt = Compound::new();
        nbt.insert(
            "Rotation".into(),
            Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0)]),
        );
        nbt.insert("OnGround".into(), Tag::Byte(1));
        let Some(id) = self.native_summon(
            &player.dimension,
            def.id,
            [position.x, position.y, position.z],
            nbt,
        ) else {
            return false;
        };
        // A join hook can remove a spawn before native_summon returns.
        if !self.mobs.iter().any(|mob| mob.id == id && !mob.removed) {
            return false;
        }
        self.consume_held();
        true
    }

    pub(super) fn sbw_car_space_clear(&self, bounds: Aabb, except: Option<u32>) -> bool {
        let min = bounds.min_position();
        let max = bounds.max_position();
        let (min_y, height) = self.native_world_height();
        if min.y < f64::from(min_y) || max.y > f64::from(min_y + height) {
            return false;
        }
        let x_chunks = (min.x.floor() as i32 >> 4)..=((max.x - 1.0e-7).floor() as i32 >> 4);
        let z_chunks = (min.z.floor() as i32 >> 4)..=((max.z - 1.0e-7).floor() as i32 >> 4);
        for x in x_chunks {
            for z in z_chunks.clone() {
                if !self.world.chunks.contains_key(&(x, z)) {
                    return false;
                }
            }
        }
        self.can_dismount_to(bounds)
            && !self
                .sbw_car_collisions(except)
                .any(|other| bounds.intersects(other))
            && !self.boats.iter().any(|boat| bounds.intersects(boat.bounds()))
            && !self.carts.iter().any(|cart| bounds.intersects(cart.bounds()))
    }

    pub(super) fn sbw_car_collisions(&self, except: Option<u32>) -> impl Iterator<Item = Aabb> + '_ {
        self.mobs
            .iter()
            .filter(move |mob| {
                vehicle(&mob.kind.id).is_some() && !mob.removed && mob.alive() && Some(mob.id) != except
            })
            .map(|mob| mob.bounds())
    }

    pub(super) fn sbw_car_solid(
        &self,
        player_collision: bool,
    ) -> std::ops::ControlFlow<Vec<Aabb>> {
        use horizon_client::mobs::{Species, happy_ghast};
        use std::ops::ControlFlow::{Break, Continue};

        let except = if player_collision { self.riding } else { None };
        let mut cars = self.sbw_car_collisions(except).peekable();
        if cars.peek().is_none() {
            return Continue(());
        }

        // These are the vanilla collision filters, with pickup bodies appended.
        let Some(player_y) = self.player.as_ref().map(|player| player.position.y).or_else(|| {
            (!player_collision).then_some(0.0)
        }) else {
            return Continue(());
        };
        let mobs = self.mobs.iter().filter(|mob| match mob.species() {
            Species::Shulker => mob.alive(),
            Species::HappyGhast if player_collision => {
                Some(mob.id) != except && happy_ghast::collides_with_player(mob, player_y)
            }
            Species::HappyGhast => {
                mob.alive() && !mob.is_baby() && happy_ghast::on_still_timeout(mob)
            }
            _ => false,
        });
        let boats = self.boats.iter().filter(|boat| Some(boat.id) != except);
        let carts = self.carts.iter().filter(|_| !player_collision);
        Break(
            mobs.map(|mob| mob.bounds())
                .chain(boats.map(|boat| boat.bounds()))
                .chain(carts.map(|cart| cart.bounds()))
                .chain(cars)
                .collect(),
        )
    }
}
