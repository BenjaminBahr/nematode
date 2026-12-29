use std::f32::consts::TAU;

use crate::brain::Brain;
use crate::config::NematodeConfig;
use crate::environment::scent::chemical_scent;
use crate::environment::world::{Chemical, World};

/// Number of sensory inputs consumed by the brain.
pub const SENSOR_COUNT: usize = 7;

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

/// What the nematode perceives of the chemical world, in its own body frame.
/// Direction fields are compressed independently for each chemical. Inside
/// signals are binary and energy is a fraction of `e_max` clamped to `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sensors {
    pub scent_a_forward: f32,
    pub scent_a_lateral: f32,
    pub scent_b_forward: f32,
    pub scent_b_lateral: f32,
    /// `1.0` when the worm is inside an A region, including its boundary.
    pub inside_a: f32,
    /// `1.0` when the worm is inside a B region, including its boundary.
    pub inside_b: f32,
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

    /// Sample both chemical fields and region membership in the body frame.
    pub fn sense(&self, world: &World) -> Sensors {
        let (scent_a_forward, scent_a_lateral) = body_frame(
            chemical_scent(world, self.x, self.y, Chemical::A),
            self.heading,
            self.config.s_scent,
        );
        let (scent_b_forward, scent_b_lateral) = body_frame(
            chemical_scent(world, self.x, self.y, Chemical::B),
            self.heading,
            self.config.s_scent,
        );
        let inside = world.chemical_at(self.x, self.y);

        Sensors {
            scent_a_forward,
            scent_a_lateral,
            scent_b_forward,
            scent_b_lateral,
            inside_a: if inside == Some(Chemical::A) {
                1.0
            } else {
                0.0
            },
            inside_b: if inside == Some(Chemical::B) {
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

/// Rotate a world-frame field into the body frame and compress its magnitude
/// while preserving its direction: `v / (s_scent + |v|)`.
fn body_frame(vector: [f32; 2], heading: f32, s_scent: f32) -> (f32, f32) {
    let (sin_h, cos_h) = heading.sin_cos();
    let forward = vector[0] * cos_h + vector[1] * sin_h;
    let lateral = -vector[0] * sin_h + vector[1] * cos_h;
    let magnitude = (forward * forward + lateral * lateral).sqrt();
    let factor = if magnitude > 0.0 {
        1.0 / (s_scent + magnitude)
    } else {
        0.0
    };

    (forward * factor, lateral * factor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::Brain;
    use crate::config::{BrainConfig, WorldConfig};
    use crate::environment::world::ChemicalRegion;
    use std::f32::consts::{PI, TAU};

    fn nematode_config() -> NematodeConfig {
        NematodeConfig {
            q_eat_rate: 20.0,
            q_deplete_rate: -40.0,
            e_start: 100.0,
            e_max: 150.0,
            e_basal: 0.1,
            c_speed: 0.05,
            d_speed: 1.5,
            v_max: 4.0,
            w_max: 0.1,
            s_scent: 0.5,
        }
    }

    fn world() -> World {
        let config = WorldConfig {
            x_min: 0.0,
            x_max: 100.0,
            y_min: 0.0,
            y_max: 100.0,
            n_regions_a: 0,
            n_regions_b: 0,
            scent_strength: 100.0,
            d_scent_min: 5.0,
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

    fn add_region(world: &mut World, x: f32, y: f32, chemical: Chemical) {
        world.regions.push(ChemicalRegion::new(x, y, 5.0, chemical));
    }

    #[test]
    fn senses_chemical_a_ahead() {
        // given
        let mut world = world();
        add_region(&mut world, 60.0, 50.0, Chemical::A);
        let nematode = nematode_at(50.0, 50.0);

        // when
        let sensors = nematode.sense(&world);

        // then
        // Raw A scent is 100 / 10² = 1, compressed by 1 / (0.5 + 1).
        assert!(close(sensors.scent_a_forward, 2.0 / 3.0), "{sensors:?}");
        assert!(close(sensors.scent_a_lateral, 0.0), "{sensors:?}");
        assert_eq!(sensors.scent_b_forward, 0.0);
        assert_eq!(sensors.scent_b_lateral, 0.0);
    }

    #[test]
    fn chemical_scent_is_rotated_into_the_body_frame() {
        // given
        let mut world = world();
        add_region(&mut world, 60.0, 50.0, Chemical::A);
        let mut nematode = nematode_at(50.0, 50.0);
        nematode.heading = PI / 2.0;

        // when
        let sensors = nematode.sense(&world);

        // then
        // The A region is to the right of a nematode facing +y.
        assert!(close(sensors.scent_a_forward, 0.0), "{sensors:?}");
        assert!(close(sensors.scent_a_lateral, -2.0 / 3.0), "{sensors:?}");
    }

    #[test]
    fn s_scent_scales_the_chemical_input() {
        // given
        let mut world = world();
        add_region(&mut world, 60.0, 50.0, Chemical::A);
        let config = NematodeConfig {
            s_scent: 15.0,
            ..nematode_config()
        };
        let nematode = Nematode::new(&config, Brain::new(&BrainConfig::default()), 50.0, 50.0);

        // when
        let sensors = nematode.sense(&world);

        // then
        assert!(close(sensors.scent_a_forward, 1.0 / 16.0), "{sensors:?}");
        assert_eq!(sensors.scent_b_forward, 0.0);
    }

    #[test]
    fn inside_signals_include_the_region_boundary() {
        // given
        let mut world = world();
        add_region(&mut world, 55.0, 50.0, Chemical::A);
        add_region(&mut world, 80.0, 50.0, Chemical::B);
        let nematode = nematode_at(50.0, 50.0);

        // when
        let sensors = nematode.sense(&world);

        // then
        assert_eq!(sensors.inside_a, 1.0);
        assert_eq!(sensors.inside_b, 0.0);
    }

    #[test]
    fn neutral_space_has_no_inside_signal() {
        // given
        let mut world = world();
        add_region(&mut world, 80.0, 80.0, Chemical::A);
        let nematode = nematode_at(50.0, 50.0);

        // when
        let sensors = nematode.sense(&world);

        // then
        assert_eq!(sensors.inside_a, 0.0);
        assert_eq!(sensors.inside_b, 0.0);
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
