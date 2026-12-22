use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::brain::{self, Brain};
use crate::config::ConfigFile;
use crate::environment::update::{decay_food, spawn_food};
use crate::environment::world::World;
use crate::nematode::Nematode;

#[derive(Debug)]
pub struct Simulation {
    pub world: World,
    pub nematode: Nematode,
}

/// Outcome of one bounded run, used for selection and for the human-readable
/// record.
#[derive(Debug, Clone, Copy, Default)]
pub struct RunReport {
    pub age: u64,
    pub energy_gained: f32,
    pub final_energy: f32,
    pub distance: f32,
    pub moving_ticks: u64,
    pub alive: bool,
}

impl Simulation {
    /// A single run with a random brain generated from the simulation seed.
    pub fn new(config: &ConfigFile) -> Self {
        // The brain gets its own stream so that weight noise is independent of
        // the world's food sequence.
        let mut rng = StdRng::seed_from_u64(config.simulation.seed.wrapping_add(1));
        let brain = brain::mutate(
            &Brain::new(&config.brain),
            config.simulation.w_init,
            &mut rng,
        );

        Self::with_brain(config, brain, config.simulation.seed)
    }

    /// A run around a supplied genome. The caller chooses the world seed, so
    /// many individuals can be compared in identical worlds.
    pub fn with_brain(config: &ConfigFile, brain: Brain, world_seed: u64) -> Self {
        let world = World::new_seeded(&config.world, world_seed);
        let x = (config.world.x_min + config.world.x_max) / 2.0;
        let y = (config.world.y_min + config.world.y_max) / 2.0;

        Simulation {
            world,
            nematode: Nematode::new(&config.nematode, brain, x, y),
        }
    }

    /// One tick, in a fixed order: existing food decays, new food appears, the
    /// nematode senses, its brain decides, and the body moves, eats and spends
    /// energy. Food spawned this tick is at full amount and is only decayed
    /// from the next tick on. Returns the energy absorbed from food this tick.
    pub fn step(&mut self) -> f32 {
        if !self.nematode.alive {
            return 0.0;
        }

        decay_food(&mut self.world);
        spawn_food(&mut self.world);

        let sensors = self.nematode.sense(&self.world);
        let (turn, speed) = self.nematode.brain.step(&sensors);

        self.nematode.apply_control(turn, speed);
        self.nematode.integrate();
        self.nematode.clamp_to_world(&self.world);
        let gained = self.nematode.eat(&mut self.world);
        self.nematode.drain_energy();
        gained
    }

    /// Advance until the nematode dies or `max_ticks` ticks have been run.
    pub fn run(&mut self, max_ticks: u64) -> RunReport {
        let mut age = 0;
        let mut energy_gained = 0.0;
        let mut distance = 0.0;
        let mut moving_ticks = 0;

        while self.nematode.alive && age < max_ticks {
            let x = self.nematode.x;
            let y = self.nematode.y;

            energy_gained += self.step();

            let dx = self.nematode.x - x;
            let dy = self.nematode.y - y;
            distance += (dx * dx + dy * dy).sqrt();
            if self.nematode.speed > 0.0 {
                moving_ticks += 1;
            }
            age += 1;
        }

        RunReport {
            age,
            energy_gained,
            final_energy: self.nematode.energy,
            distance,
            moving_ticks,
            alive: self.nematode.alive,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BrainConfig, NematodeConfig, WorldConfig};
    use crate::environment::world::{Food, World};

    fn world_config() -> WorldConfig {
        WorldConfig {
            x_min: 0.0,
            x_max: 100.0,
            y_min: 0.0,
            y_max: 100.0,
            p_food_spawn: 0.0,
            q_food_range: 0.0,
            ..WorldConfig::default()
        }
    }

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

    /// A brain with zero weights whose speed bias is set to `speed`.
    fn sim(
        world_config: &WorldConfig,
        nematode_config: &NematodeConfig,
        seed: u64,
        x: f32,
        y: f32,
        speed: f32,
    ) -> Simulation {
        let brain_config = BrainConfig::default();
        let mut brain = Brain::new(&brain_config);
        brain.bias[brain_config.n_neurons + 1] = speed;

        Simulation {
            world: World::new_seeded(world_config, seed),
            nematode: Nematode::new(nematode_config, brain, x, y),
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn step_decays_existing_food() {
        // given
        let mut world_config = world_config();
        world_config.d_food = 0.5;
        let mut sim = sim(&world_config, &nematode_config(), 1, 10.0, 10.0, 0.0);
        sim.world.foods.push(Food {
            x: 90.0,
            y: 90.0,
            amount: 100.0,
        });

        // when
        sim.step();

        // then
        assert!(
            close(sim.world.foods[0].amount, 50.0),
            "{:?}",
            sim.world.foods[0]
        );
    }

    #[test]
    fn step_spawns_fresh_food_at_full_amount() {
        // given
        let mut world_config = world_config();
        world_config.d_food = 0.5;
        world_config.p_food_spawn = 1.0;
        world_config.q_food_base = 60.0;
        let nematode_config = NematodeConfig {
            r_eat: 0.0,
            ..nematode_config()
        };
        let mut sim = sim(&world_config, &nematode_config, 7, 10.0, 10.0, 0.0);

        // when
        sim.step();

        // then
        assert_eq!(sim.world.foods.len(), 1);
        assert!(
            close(sim.world.foods[0].amount, 60.0),
            "{:?}",
            sim.world.foods[0]
        );
    }

    #[test]
    fn decays_before_eating() {
        // given
        let mut world_config = world_config();
        world_config.d_food = 0.8;
        let mut sim = sim(&world_config, &nematode_config(), 1, 50.0, 50.0, 0.0);
        sim.world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 100.0,
        });

        // when
        sim.step();

        // then
        assert!(
            close(sim.world.foods[0].amount, 60.0),
            "{:?}",
            sim.world.foods[0]
        );
        assert!(
            close(sim.nematode.energy, 119.9),
            "energy {}",
            sim.nematode.energy
        );
    }

    #[test]
    fn moves_then_eats() {
        // given
        let mut world_config = world_config();
        world_config.d_food = 1.0;
        let mut sim = sim(&world_config, &nematode_config(), 1, 50.0, 50.0, 1.0);
        sim.world.foods.push(Food {
            x: 58.0,
            y: 50.0,
            amount: 100.0,
        });

        // when
        sim.step();

        // then
        assert!(close(sim.nematode.x, 54.0), "x {}", sim.nematode.x);
        assert!(
            close(sim.world.foods[0].amount, 80.0),
            "{:?}",
            sim.world.foods[0]
        );
        assert!(
            close(sim.nematode.energy, 119.5),
            "energy {}",
            sim.nematode.energy
        );
    }

    #[test]
    fn clamps_before_eating() {
        // given
        let mut world_config = world_config();
        world_config.d_food = 1.0;
        let mut sim = sim(&world_config, &nematode_config(), 1, 99.0, 50.0, 1.0);
        sim.world.foods.push(Food {
            x: 98.0,
            y: 50.0,
            amount: 100.0,
        });

        // when
        sim.step();

        // then
        assert_eq!(sim.nematode.x, 100.0);
        assert!(
            close(sim.world.foods[0].amount, 80.0),
            "{:?}",
            sim.world.foods[0]
        );
    }

    #[test]
    fn dead_nematode_freezes_everything() {
        // given
        let mut world_config = world_config();
        world_config.p_food_spawn = 1.0;
        world_config.d_food = 0.5;
        let nematode_config = NematodeConfig {
            r_eat: 0.0,
            e_start: 0.1,
            e_basal: 0.1,
            ..nematode_config()
        };
        let mut sim = sim(&world_config, &nematode_config, 3, 50.0, 50.0, 0.0);

        // when
        sim.step();
        let before = (
            sim.nematode.x,
            sim.nematode.y,
            sim.nematode.energy,
            sim.world.foods.len(),
            sim.world.foods[0].amount,
        );
        sim.step();

        // then
        assert!(!sim.nematode.alive);
        assert_eq!(
            before,
            (
                sim.nematode.x,
                sim.nematode.y,
                sim.nematode.energy,
                sim.world.foods.len(),
                sim.world.foods[0].amount,
            )
        );
    }

    #[test]
    fn resting_costs_match_the_tick_count() {
        // given
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 0.0);

        // when
        for _ in 0..10 {
            sim.step();
        }

        // then
        assert!(
            close(sim.nematode.energy, 99.0),
            "energy {}",
            sim.nematode.energy
        );
    }

    #[test]
    fn run_stops_at_death_or_cap() {
        // given a nematode that starves after five ticks
        let nematode_config = NematodeConfig {
            e_start: 2.5,
            e_basal: 0.5,
            ..nematode_config()
        };

        // when
        let mut to_death = sim(&world_config(), &nematode_config, 1, 50.0, 50.0, 0.0);
        let dead = to_death.run(100);
        let mut to_cap = sim(&world_config(), &nematode_config, 1, 50.0, 50.0, 0.0);
        let capped = to_cap.run(3);

        // then
        assert_eq!((dead.age, dead.alive), (5, false));
        assert_eq!((capped.age, capped.alive), (3, true));
    }

    #[test]
    fn run_reports_distance_and_moving_time() {
        // given a nematode driving forward for ten ticks
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 1.0);

        // when
        let report = sim.run(10);

        // then
        assert_eq!(report.moving_ticks, 10);
        assert!(close(report.distance, 40.0), "distance {}", report.distance);
        assert!(
            close(report.final_energy, 95.0),
            "energy {}",
            report.final_energy
        );
    }

    #[test]
    fn run_reports_absorbed_energy() {
        // given a food under the nematode
        let mut world = World::new_seeded(&world_config(), 1);
        world.foods.push(Food {
            x: 50.0,
            y: 50.0,
            amount: 50.0,
        });
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 0.0);
        sim.world = world;

        // when
        let report = sim.run(1);

        // then
        assert!(close(report.energy_gained, 20.0), "{report:?}");
        assert!(
            close(report.final_energy, 119.9),
            "energy {}",
            report.final_energy
        );
    }
}
