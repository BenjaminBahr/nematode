use std::f32::consts::TAU;

use crate::config::NematodeConfig;
use crate::environment::scent::scent;
use crate::environment::world::World;

#[derive(Debug)]
pub struct Nematode {
    pub config: NematodeConfig,
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub speed: f32,
    pub energy: f32,
    pub alive: bool,
}

/// What the nematode perceives of the world, in its own body frame. All
/// values are dimensionless and bounded, so a brain can consume them without
/// knowing anything about world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sensors {
    /// Scent along the body axis, compressed by `s_scent`.
    pub scent_forward: f32,
    /// Scent perpendicular to the body axis, compressed by `s_scent`.
    pub scent_lateral: f32,
    /// `1.0` when a food is within `r_eat`, `0.0` otherwise.
    pub food_near: f32,
    /// Remaining energy as a fraction of `e_max`, clamped to `[0, 1]`.
    pub energy: f32,
}

impl Nematode {
    pub fn new(config: &NematodeConfig, x: f32, y: f32) -> Self {
        Nematode {
            config: config.clone(),
            x,
            y,
            heading: 0.0,
            speed: 0.0,
            energy: config.e_start,
            alive: true,
        }
    }

    /// Sample the world in the body frame.
    pub fn sense(&self, world: &World) -> Sensors {
        let scent_vector = scent(world, self.x, self.y);
        let (sin_h, cos_h) = self.heading.sin_cos();
        let forward = scent_vector[0] * cos_h + scent_vector[1] * sin_h;
        let lateral = -scent_vector[0] * sin_h + scent_vector[1] * cos_h;

        // Compress the magnitude while keeping the direction intact:
        // `v / (s_scent + |v|)`. Zero scent maps to zero.
        let magnitude = (forward * forward + lateral * lateral).sqrt();
        let factor = if magnitude > 0.0 {
            1.0 / (self.config.s_scent + magnitude)
        } else {
            0.0
        };

        Sensors {
            scent_forward: forward * factor,
            scent_lateral: lateral * factor,
            food_near: if self.nearest_food_in_reach(world).is_some() {
                1.0
            } else {
                0.0
            },
            energy: (self.energy / self.config.e_max).clamp(0.0, 1.0),
        }
    }

    /// Turn normalized motor commands into motor state. `turn` is clamped to
    /// `[-1, 1]` and applied as a rate; `speed` is clamped to `[0, 1]` and
    /// applied as a level. A nematode at rest keeps (and can still change) its
    /// heading.
    pub fn apply_control(&mut self, turn: f32, speed: f32) {
        let turn = turn.clamp(-1.0, 1.0);
        let speed = speed.clamp(0.0, 1.0);
        self.heading = (self.heading + turn * self.config.w_max).rem_euclid(TAU);
        self.speed = speed * self.config.v_max;
    }

    /// Move along the current heading.
    pub fn integrate(&mut self) {
        self.x += self.heading.cos() * self.speed;
        self.y += self.heading.sin() * self.speed;
    }

    /// Keep the nematode inside the world. Times out at the boundary are
    /// free; this becomes a death check once walls can be sensed.
    pub fn clamp_to_world(&mut self, world: &World) {
        self.x = self.x.clamp(world.config.x_min, world.config.x_max);
        self.y = self.y.clamp(world.config.y_min, world.config.y_max);
    }

    /// Index of the nearest food within `r_eat`, if any.
    fn nearest_food_in_reach(&self, world: &World) -> Option<usize> {
        let r_eat = self.config.r_eat;
        let mut nearest: Option<(usize, f32)> = None;
        for (i, food) in world.foods.iter().enumerate() {
            let (dx, dy) = (food.x - self.x, food.y - self.y);
            let d2 = dx * dx + dy * dy;
            if d2 > r_eat * r_eat {
                continue;
            }
            if nearest.is_none_or(|(_, best)| d2 < best) {
                nearest = Some((i, d2));
            }
        }
        nearest.map(|(i, _)| i)
    }

    /// Take up to `q_eat_rate` from the nearest food within `r_eat`. A food
    /// that is not drained completely is left to `decay_food`.
    pub fn eat(&mut self, world: &mut World) {
        let Some(i) = self.nearest_food_in_reach(world) else {
            return;
        };

        let taken = world.foods[i].amount.min(self.config.q_eat_rate);
        world.foods[i].amount -= taken;
        if world.foods[i].amount <= 0.0 {
            world.foods.remove(i);
        }
        self.energy = (self.energy + taken).min(self.config.e_max);
    }

    /// Spend energy for one tick. The drain is charged on the commanded speed,
    /// so pushing against a wall is not free. Reaching zero energy kills the
    /// nematode.
    pub fn drain_energy(&mut self) {
        let movement = self.config.c_speed * self.speed.powf(self.config.d_speed);
        self.energy -= self.config.e_basal + movement;
        if self.energy <= 0.0 {
            self.alive = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;
    use crate::environment::world::{Food, World};
    use std::f32::consts::{PI, TAU};

    fn nematode_config() -> NematodeConfig {
        NematodeConfig {
            r_eat: 5.0,
            q_eat_rate: 20.0,
            e_start: 100.0,
            e_max: 150.0,
            e_basal: 0.1,
            c_speed: 0.05,
            d_speed: 1.5,
            v_max: 4.0,
            w_max: 0.1,
            s_scent: 5.0,
        }
    }

    fn world() -> World {
        let config = WorldConfig {
            x_min: 0.0,
            x_max: 100.0,
            y_min: 0.0,
            y_max: 100.0,
            p_food_spawn: 0.0,
            ..WorldConfig::default()
        };
        World::new_seeded(&config, 1)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn new_starts_at_rest_with_full_energy() {
        let nematode = Nematode::new(&nematode_config(), 10.0, 20.0);

        assert_eq!((nematode.x, nematode.y), (10.0, 20.0));
        assert_eq!(nematode.heading, 0.0);
        assert_eq!(nematode.speed, 0.0);
        assert_eq!(nematode.energy, 100.0);
        assert!(nematode.alive);
    }

    #[test]
    fn config_is_a_copy() {
        let mut config = nematode_config();
        let nematode = Nematode::new(&config, 0.0, 0.0);

        config.v_max = 1.0;
        config.r_eat = 0.0;

        assert_eq!(nematode.config.v_max, 4.0);
        assert_eq!(nematode.config.r_eat, 5.0);
    }

    #[test]
    fn senses_food_ahead() {
        let mut world = world();
        world.foods.push(Food {
            x: 60.0,
            y: 50.0,
            amount: 100.0,
        });
        let nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        let sensors = nematode.sense(&world);

        // raw scent 100 / 10 = 10, compressed by 10 / (5 + 10)
        assert!(close(sensors.scent_forward, 10.0 / 15.0), "{sensors:?}");
        assert!(close(sensors.scent_lateral, 0.0), "{sensors:?}");
        assert_eq!(sensors.food_near, 0.0); // 10 px away, r_eat is 5
    }

    #[test]
    fn scent_is_rotated_into_the_body_frame() {
        let mut world = world();
        world.foods.push(Food {
            x: 60.0,
            y: 50.0,
            amount: 100.0,
        });
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);
        nematode.heading = PI / 2.0;

        let sensors = nematode.sense(&world);

        // food is to the right of a nematode facing +y
        assert!(close(sensors.scent_forward, 0.0), "{sensors:?}");
        assert!(close(sensors.scent_lateral, -10.0 / 15.0), "{sensors:?}");
    }

    #[test]
    fn no_scent_is_zero() {
        let world = world();
        let nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        let sensors = nematode.sense(&world);

        assert_eq!(sensors.scent_forward, 0.0);
        assert_eq!(sensors.scent_lateral, 0.0);
        assert_eq!(sensors.food_near, 0.0);
    }

    #[test]
    fn scent_input_is_bounded() {
        let mut world = world();
        for _ in 0..10 {
            world.foods.push(Food {
                x: 51.0,
                y: 50.0,
                amount: 100.0,
            });
        }
        let nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        let sensors = nematode.sense(&world);

        assert!(sensors.scent_forward < 1.0, "{sensors:?}");
        assert!(sensors.scent_forward > 0.0, "{sensors:?}");
        assert!(sensors.scent_lateral.abs() < 0.01, "{sensors:?}");
    }

    #[test]
    fn scent_direction_is_preserved() {
        let mut world = world();
        world.foods.push(Food {
            x: 53.0,
            y: 54.0,
            amount: 100.0,
        });
        let nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        let sensors = nematode.sense(&world);

        // direction (3, 4) normalized is (0.6, 0.8), magnitude unchanged by scaling
        let ratio = sensors.scent_lateral / sensors.scent_forward;
        assert!(close(ratio, 4.0 / 3.0), "{sensors:?}");
    }

    #[test]
    fn s_scent_scales_the_input() {
        let mut world = world();
        world.foods.push(Food {
            x: 60.0,
            y: 50.0,
            amount: 100.0,
        });
        let mut config = nematode_config();
        let mut nematode = Nematode::new(&config, 50.0, 50.0);
        assert!(close(nematode.sense(&world).scent_forward, 10.0 / 15.0));

        config.s_scent = 15.0;
        nematode.config.s_scent = 15.0;

        assert!(close(nematode.sense(&world).scent_forward, 10.0 / 25.0));
    }

    #[test]
    fn food_near_uses_r_eat() {
        for (distance, expected) in [(4.0, 1.0), (5.0, 1.0), (5.5, 0.0)] {
            let mut world = world();
            world.foods.push(Food {
                x: 50.0 + distance,
                y: 50.0,
                amount: 100.0,
            });
            let nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

            let sensors = nematode.sense(&world);

            assert_eq!(sensors.food_near, expected, "distance {distance}");
        }
    }

    #[test]
    fn energy_is_a_clamped_fraction() {
        let world = world();
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        nematode.energy = 50.0;
        assert!(close(nematode.sense(&world).energy, 50.0 / 150.0));

        nematode.energy = 200.0;
        assert_eq!(nematode.sense(&world).energy, 1.0);

        nematode.energy = -10.0;
        assert_eq!(nematode.sense(&world).energy, 0.0);
    }

    #[test]
    fn turn_advances_heading() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);

        nematode.apply_control(0.5, 0.0);

        assert!(
            close(nematode.heading, 0.05),
            "heading {}",
            nematode.heading
        );
    }

    #[test]
    fn zero_turn_keeps_heading() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);
        nematode.heading = 1.0;

        nematode.apply_control(0.0, 1.0);

        assert!(close(nematode.heading, 1.0));
    }

    #[test]
    fn speed_scales_with_v_max() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);

        nematode.apply_control(0.0, 0.5);

        assert!(close(nematode.speed, 2.0), "speed {}", nematode.speed);
    }

    #[test]
    fn speed_is_clamped_forward() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);

        nematode.apply_control(0.0, -1.0);
        assert_eq!(nematode.speed, 0.0);

        nematode.apply_control(0.0, 2.0);
        assert!(close(nematode.speed, 4.0), "speed {}", nematode.speed);
    }

    #[test]
    fn turn_is_clamped() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);

        nematode.apply_control(2.0, 0.0);
        assert!(close(nematode.heading, 0.1), "heading {}", nematode.heading);

        nematode.heading = 0.0;
        nematode.apply_control(-2.0, 0.0);
        assert!(
            close(nematode.heading, TAU - 0.1),
            "heading {}",
            nematode.heading
        );
    }

    #[test]
    fn heading_wraps_up() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);
        nematode.heading = TAU - 0.05;

        nematode.apply_control(1.0, 0.0);

        assert!(
            close(nematode.heading, 0.05),
            "heading {}",
            nematode.heading
        );
    }

    #[test]
    fn heading_wraps_down() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);
        nematode.heading = 0.05;

        nematode.apply_control(-1.0, 0.0);

        assert!(nematode.heading >= 0.0 && nematode.heading < TAU);
        assert!(
            close(nematode.heading, TAU - 0.05),
            "heading {}",
            nematode.heading
        );
    }

    #[test]
    fn heading_changes_at_zero_speed() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);

        nematode.apply_control(1.0, 0.0);

        assert!(close(nematode.heading, 0.1), "heading {}", nematode.heading);
        assert_eq!(nematode.speed, 0.0);
    }

    #[test]
    fn moves_along_heading() {
        for (heading, expect_x, expect_y) in [
            (0.0, 2.0, 0.0),
            (PI / 2.0, 0.0, 2.0),
            (PI, -2.0, 0.0),
            (3.0 * PI / 2.0, 0.0, -2.0),
        ] {
            let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);
            nematode.heading = heading;
            nematode.speed = 2.0;

            nematode.integrate();

            assert!(
                close(nematode.x, 50.0 + expect_x) && close(nematode.y, 50.0 + expect_y),
                "heading {heading} gave ({}, {})",
                nematode.x,
                nematode.y
            );
        }
    }

    #[test]
    fn zero_speed_does_not_move() {
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);
        nematode.heading = 1.0;

        nematode.integrate();

        assert_eq!((nematode.x, nematode.y), (50.0, 50.0));
    }

    #[test]
    fn integrate_does_not_clamp() {
        let mut nematode = Nematode::new(&nematode_config(), 99.0, 50.0);
        nematode.speed = 4.0;

        nematode.integrate();

        assert!(close(nematode.x, 103.0), "x {}", nematode.x);
    }

    #[test]
    fn clamps_each_wall_independently() {
        let world = world();
        for (x, y, expect_x, expect_y) in [
            (150.0, 50.0, 100.0, 50.0),
            (-50.0, 50.0, 0.0, 50.0),
            (50.0, 150.0, 50.0, 100.0),
            (50.0, -50.0, 50.0, 0.0),
        ] {
            let mut nematode = Nematode::new(&nematode_config(), x, y);

            nematode.clamp_to_world(&world);

            assert!(
                close(nematode.x, expect_x) && close(nematode.y, expect_y),
                "({x}, {y}) gave ({}, {})",
                nematode.x,
                nematode.y
            );
        }
    }

    #[test]
    fn inside_world_is_untouched() {
        let world = world();
        let mut nematode = Nematode::new(&nematode_config(), 40.0, 60.0);

        nematode.clamp_to_world(&world);

        assert_eq!((nematode.x, nematode.y), (40.0, 60.0));
    }

    #[test]
    fn boundary_position_is_unchanged() {
        let world = world();
        let mut nematode = Nematode::new(&nematode_config(), 100.0, 0.0);

        nematode.clamp_to_world(&world);

        assert_eq!((nematode.x, nematode.y), (100.0, 0.0));
    }

    #[test]
    fn takes_q_eat_rate_from_partial_food() {
        let mut world = world();
        world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 50.0,
        });
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        nematode.eat(&mut world);

        assert!(close(world.foods[0].amount, 30.0));
        assert!(close(nematode.energy, 120.0), "energy {}", nematode.energy);
    }

    #[test]
    fn removes_food_smaller_than_rate() {
        let mut world = world();
        world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 10.0,
        });
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        nematode.eat(&mut world);

        assert!(world.foods.is_empty());
        assert!(close(nematode.energy, 110.0), "energy {}", nematode.energy);
    }

    #[test]
    fn removes_food_equal_to_rate() {
        let mut world = world();
        world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 20.0,
        });
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        nematode.eat(&mut world);

        assert!(world.foods.is_empty());
        assert!(close(nematode.energy, 120.0), "energy {}", nematode.energy);
    }

    #[test]
    fn nearest_food_is_eaten_without_spillover() {
        let mut world = world();
        world.foods.push(Food {
            x: 52.0,
            y: 50.0,
            amount: 10.0,
        });
        world.foods.push(Food {
            x: 53.0,
            y: 50.0,
            amount: 100.0,
        });
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        nematode.eat(&mut world);

        assert_eq!(world.foods.len(), 1);
        assert!(close(world.foods[0].amount, 100.0));
        assert!(close(nematode.energy, 110.0), "energy {}", nematode.energy);
    }

    #[test]
    fn eating_radius_is_inclusive() {
        let mut at_radius = world();
        at_radius.foods.push(Food {
            x: 55.0,
            y: 50.0,
            amount: 100.0,
        });
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        nematode.eat(&mut at_radius);

        assert!(close(at_radius.foods[0].amount, 80.0));

        let mut outside = world();
        outside.foods.push(Food {
            x: 55.5,
            y: 50.0,
            amount: 100.0,
        });
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        nematode.eat(&mut outside);

        assert!(close(outside.foods[0].amount, 100.0));
        assert!(close(nematode.energy, 100.0));
    }

    #[test]
    fn eating_without_food_is_a_noop() {
        let mut world = world();
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);

        nematode.eat(&mut world);

        assert!(world.foods.is_empty());
        assert!(close(nematode.energy, 100.0));
    }

    #[test]
    fn energy_is_capped_at_e_max() {
        let mut world = world();
        world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 50.0,
        });
        let mut nematode = Nematode::new(&nematode_config(), 50.0, 50.0);
        nematode.energy = 145.0;

        nematode.eat(&mut world);

        assert!(close(nematode.energy, 150.0), "energy {}", nematode.energy);
        assert!(close(world.foods[0].amount, 30.0));
    }

    #[test]
    fn resting_costs_basal_energy() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);

        nematode.drain_energy();

        assert!(close(nematode.energy, 99.9), "energy {}", nematode.energy);
        assert!(nematode.alive);
    }

    #[test]
    fn movement_cost_follows_the_exponent() {
        let mut linear = nematode_config();
        linear.d_speed = 1.0;
        let mut linear = Nematode::new(&linear, 0.0, 0.0);
        linear.speed = 4.0;

        linear.drain_energy();

        assert!(close(linear.energy, 99.7), "energy {}", linear.energy);

        let mut quadratic = nematode_config();
        quadratic.d_speed = 2.0;
        let mut quadratic = Nematode::new(&quadratic, 0.0, 0.0);
        quadratic.speed = 4.0;

        quadratic.drain_energy();

        assert!(close(quadratic.energy, 99.1), "energy {}", quadratic.energy);
    }

    #[test]
    fn dies_at_exactly_zero_energy() {
        let mut config = nematode_config();
        config.e_start = 0.1;
        let mut nematode = Nematode::new(&config, 0.0, 0.0);

        nematode.drain_energy();

        assert_eq!(nematode.energy, 0.0);
        assert!(!nematode.alive);
    }

    #[test]
    fn survives_with_energy_left() {
        let mut config = nematode_config();
        config.e_start = 0.2;
        let mut nematode = Nematode::new(&config, 0.0, 0.0);

        nematode.drain_energy();

        assert!(nematode.energy > 0.0, "energy {}", nematode.energy);
        assert!(nematode.alive);
    }

    #[test]
    fn energy_can_go_negative() {
        let mut nematode = Nematode::new(&nematode_config(), 0.0, 0.0);
        nematode.energy = 0.05;

        nematode.drain_energy();

        assert!(nematode.energy < 0.0, "energy {}", nematode.energy);
        assert!(!nematode.alive);
    }
}
