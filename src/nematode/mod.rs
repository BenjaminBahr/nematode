use std::f32::consts::TAU;

use crate::brain::Brain;
use crate::config::NematodeConfig;
use crate::environment::scent::scent;
use crate::environment::world::World;

#[derive(Debug)]
pub struct Nematode {
    pub config: NematodeConfig,
    pub brain: Brain,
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
    pub fn new(config: &NematodeConfig, brain: Brain, x: f32, y: f32) -> Self {
        Nematode {
            config: config.clone(),
            brain,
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

    /// Take up to `q_eat_rate` from the nearest food within `r_eat` and return
    /// the energy actually absorbed. A food that is not drained completely is
    /// left to `decay_food`; eating at `e_max` absorbs nothing.
    pub fn eat(&mut self, world: &mut World) -> f32 {
        let Some(i) = self.nearest_food_in_reach(world) else {
            return 0.0;
        };

        let taken = world.foods[i].amount.min(self.config.q_eat_rate);
        world.foods[i].amount -= taken;
        if world.foods[i].amount <= 0.0 {
            world.foods.remove(i);
        }
        let before = self.energy;
        self.energy = (self.energy + taken).min(self.config.e_max);
        self.energy - before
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
    use crate::brain::Brain;
    use crate::config::{BrainConfig, WorldConfig};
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

    fn nematode_at(x: f32, y: f32) -> Nematode {
        Nematode::new(
            &nematode_config(),
            Brain::new(&BrainConfig::default()),
            x,
            y,
        )
    }

    #[test]
    fn senses_food_ahead() {
        // given
        let mut world = world();
        world.foods.push(Food {
            x: 60.0,
            y: 50.0,
            amount: 100.0,
        });
        let nematode = nematode_at(50.0, 50.0);

        // when
        let sensors = nematode.sense(&world);

        // then
        // raw scent 100 / 10 = 10, compressed by 10 / (5 + 10)
        assert!(close(sensors.scent_forward, 10.0 / 15.0), "{sensors:?}");
        assert!(close(sensors.scent_lateral, 0.0), "{sensors:?}");
    }

    #[test]
    fn scent_is_rotated_into_the_body_frame() {
        // given
        let mut world = world();
        world.foods.push(Food {
            x: 60.0,
            y: 50.0,
            amount: 100.0,
        });
        let mut nematode = nematode_at(50.0, 50.0);
        nematode.heading = PI / 2.0;

        // when
        let sensors = nematode.sense(&world);

        // then
        // food is to the right of a nematode facing +y
        assert!(close(sensors.scent_forward, 0.0), "{sensors:?}");
        assert!(close(sensors.scent_lateral, -10.0 / 15.0), "{sensors:?}");
    }

    #[test]
    fn scent_direction_is_preserved() {
        // given
        let mut world = world();
        world.foods.push(Food {
            x: 53.0,
            y: 54.0,
            amount: 100.0,
        });
        let nematode = nematode_at(50.0, 50.0);

        // when
        let sensors = nematode.sense(&world);

        // then
        // direction (3, 4) normalized is (0.6, 0.8), magnitude unchanged by scaling
        let ratio = sensors.scent_lateral / sensors.scent_forward;
        assert!(close(ratio, 4.0 / 3.0), "{sensors:?}");
    }

    #[test]
    fn s_scent_scales_the_input() {
        // given
        let mut world = world();
        world.foods.push(Food {
            x: 60.0,
            y: 50.0,
            amount: 100.0,
        });
        let config = NematodeConfig {
            s_scent: 15.0,
            ..nematode_config()
        };
        let nematode = Nematode::new(&config, Brain::new(&BrainConfig::default()), 50.0, 50.0);

        // when
        let sensors = nematode.sense(&world);

        // then
        // raw scent 100 / 10 = 10, compressed by 10 / (15 + 10)
        assert!(close(sensors.scent_forward, 10.0 / 25.0), "{sensors:?}");
    }

    #[test]
    fn food_near_uses_r_eat() {
        for (distance, expected) in [(4.0, 1.0), (5.0, 1.0), (5.5, 0.0)] {
            // given
            let mut world = world();
            world.foods.push(Food {
                x: 50.0 + distance,
                y: 50.0,
                amount: 100.0,
            });
            let nematode = nematode_at(50.0, 50.0);

            // when
            let sensors = nematode.sense(&world);

            // then
            assert_eq!(sensors.food_near, expected, "distance {distance}");
        }
    }

    #[test]
    fn energy_is_a_clamped_fraction() {
        for (energy, expected) in [(50.0, 50.0 / 150.0), (200.0, 1.0), (-10.0, 0.0)] {
            // given
            let world = world();
            let mut nematode = nematode_at(50.0, 50.0);
            nematode.energy = energy;

            // when
            let sensors = nematode.sense(&world);

            // then
            assert!(
                close(sensors.energy, expected),
                "energy {energy} gave {sensors:?}"
            );
        }
    }

    #[test]
    fn turn_advances_heading() {
        // given
        let mut nematode = nematode_at(0.0, 0.0);

        // when
        nematode.apply_control(0.5, 0.0);

        // then
        assert!(
            close(nematode.heading, 0.05),
            "heading {}",
            nematode.heading
        );
    }

    #[test]
    fn speed_scales_with_v_max() {
        // given
        let mut nematode = nematode_at(0.0, 0.0);

        // when
        nematode.apply_control(0.0, 0.5);

        // then
        assert!(close(nematode.speed, 2.0), "speed {}", nematode.speed);
    }

    #[test]
    fn speed_is_clamped_forward() {
        for (command, expected) in [(-1.0, 0.0), (2.0, 4.0)] {
            // given
            let mut nematode = nematode_at(0.0, 0.0);

            // when
            nematode.apply_control(0.0, command);

            // then
            assert!(
                close(nematode.speed, expected),
                "command {command} gave {}",
                nematode.speed
            );
        }
    }

    #[test]
    fn turn_is_clamped() {
        for (turn, expected) in [(2.0, 0.1), (-2.0, TAU - 0.1)] {
            // given
            let mut nematode = nematode_at(0.0, 0.0);

            // when
            nematode.apply_control(turn, 0.0);

            // then
            assert!(
                close(nematode.heading, expected),
                "turn {turn} gave {}",
                nematode.heading
            );
        }
    }

    #[test]
    fn heading_wraps_up() {
        // given
        let mut nematode = nematode_at(0.0, 0.0);
        nematode.heading = TAU - 0.05;

        // when
        nematode.apply_control(1.0, 0.0);

        // then
        assert!(
            close(nematode.heading, 0.05),
            "heading {}",
            nematode.heading
        );
    }

    #[test]
    fn heading_wraps_down() {
        // given
        let mut nematode = nematode_at(0.0, 0.0);
        nematode.heading = 0.05;

        // when
        nematode.apply_control(-1.0, 0.0);

        // then
        assert!(nematode.heading >= 0.0 && nematode.heading < TAU);
        assert!(
            close(nematode.heading, TAU - 0.05),
            "heading {}",
            nematode.heading
        );
    }

    #[test]
    fn moves_along_heading() {
        for (heading, expect_x, expect_y) in [
            (0.0, 2.0, 0.0),
            (PI / 2.0, 0.0, 2.0),
            (PI, -2.0, 0.0),
            (3.0 * PI / 2.0, 0.0, -2.0),
        ] {
            // given
            let mut nematode = nematode_at(50.0, 50.0);
            nematode.heading = heading;
            nematode.speed = 2.0;

            // when
            nematode.integrate();

            // then
            assert!(
                close(nematode.x, 50.0 + expect_x) && close(nematode.y, 50.0 + expect_y),
                "heading {heading} gave ({}, {})",
                nematode.x,
                nematode.y
            );
        }
    }

    #[test]
    fn clamps_each_wall_independently() {
        for (x, y, expect_x, expect_y) in [
            (150.0, 50.0, 100.0, 50.0),
            (-50.0, 50.0, 0.0, 50.0),
            (50.0, 150.0, 50.0, 100.0),
            (50.0, -50.0, 50.0, 0.0),
        ] {
            // given
            let world = world();
            let mut nematode = nematode_at(x, y);

            // when
            nematode.clamp_to_world(&world);

            // then
            assert!(
                close(nematode.x, expect_x) && close(nematode.y, expect_y),
                "({x}, {y}) gave ({}, {})",
                nematode.x,
                nematode.y
            );
        }
    }

    #[test]
    fn takes_q_eat_rate_from_partial_food() {
        // given
        let mut world = world();
        world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 50.0,
        });
        let mut nematode = nematode_at(50.0, 50.0);

        // when
        nematode.eat(&mut world);

        // then
        assert!(close(world.foods[0].amount, 30.0));
        assert!(close(nematode.energy, 120.0), "energy {}", nematode.energy);
    }

    #[test]
    fn removes_food_smaller_than_rate() {
        // given
        let mut world = world();
        world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 10.0,
        });
        let mut nematode = nematode_at(50.0, 50.0);

        // when
        nematode.eat(&mut world);

        // then
        assert!(world.foods.is_empty());
        assert!(close(nematode.energy, 110.0), "energy {}", nematode.energy);
    }

    #[test]
    fn removes_food_equal_to_rate() {
        // given
        let mut world = world();
        world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 20.0,
        });
        let mut nematode = nematode_at(50.0, 50.0);

        // when
        nematode.eat(&mut world);

        // then
        assert!(world.foods.is_empty());
        assert!(close(nematode.energy, 120.0), "energy {}", nematode.energy);
    }

    #[test]
    fn eats_the_nearest_food() {
        // given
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
        let mut nematode = nematode_at(50.0, 50.0);

        // when
        nematode.eat(&mut world);

        // then
        assert_eq!(world.foods.len(), 1);
        assert!(close(world.foods[0].amount, 100.0));
    }

    #[test]
    fn does_not_spill_over_to_another_food() {
        // given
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
        let mut nematode = nematode_at(50.0, 50.0);

        // when
        nematode.eat(&mut world);

        // then
        assert!(close(nematode.energy, 110.0), "energy {}", nematode.energy);
    }

    #[test]
    fn eating_radius_is_inclusive() {
        for (distance, expected_amount) in [(5.0, 80.0), (5.5, 100.0)] {
            // given
            let mut world = world();
            world.foods.push(Food {
                x: 50.0 + distance,
                y: 50.0,
                amount: 100.0,
            });
            let mut nematode = nematode_at(50.0, 50.0);

            // when
            nematode.eat(&mut world);

            // then
            assert!(
                close(world.foods[0].amount, expected_amount),
                "distance {distance} left {:?}",
                world.foods[0]
            );
        }
    }

    #[test]
    fn energy_is_capped_at_e_max() {
        // given
        let mut world = world();
        world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 50.0,
        });
        let mut nematode = nematode_at(50.0, 50.0);
        nematode.energy = 145.0;

        // when
        nematode.eat(&mut world);

        // then
        assert!(close(nematode.energy, 150.0), "energy {}", nematode.energy);
        assert!(close(world.foods[0].amount, 30.0));
    }

    #[test]
    fn resting_costs_basal_energy() {
        // given
        let mut nematode = nematode_at(0.0, 0.0);

        // when
        nematode.drain_energy();

        // then
        assert!(close(nematode.energy, 99.9), "energy {}", nematode.energy);
        assert!(nematode.alive);
    }

    #[test]
    fn movement_cost_follows_the_exponent() {
        for (d_speed, expected) in [(1.0, 99.7), (2.0, 99.1)] {
            // given
            let config = NematodeConfig {
                d_speed,
                ..nematode_config()
            };
            let mut nematode =
                Nematode::new(&config, Brain::new(&BrainConfig::default()), 0.0, 0.0);
            nematode.speed = 4.0;

            // when
            nematode.drain_energy();

            // then
            assert!(
                close(nematode.energy, expected),
                "d_speed {d_speed} gave {}",
                nematode.energy
            );
        }
    }

    #[test]
    fn dies_at_exactly_zero_energy() {
        // given
        let mut config = nematode_config();
        config.e_start = 0.1;
        let mut nematode = Nematode::new(&config, Brain::new(&BrainConfig::default()), 0.0, 0.0);

        // when
        nematode.drain_energy();

        // then
        assert_eq!(nematode.energy, 0.0);
        assert!(!nematode.alive);
    }
}
