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
    pub rng: StdRng,
}

impl Simulation {
    pub fn new(config: &ConfigFile) -> Self {
        let world = World::new_seeded(&config.world, config.simulation.seed);
        let x = (config.world.x_min + config.world.x_max) / 2.0;
        let y = (config.world.y_min + config.world.y_max) / 2.0;

        // The brain gets its own stream so that weight noise is independent of
        // the world's food sequence.
        let mut rng = StdRng::seed_from_u64(config.simulation.seed.wrapping_add(1));
        let brain = brain::mutate(
            &Brain::new(&config.brain),
            config.simulation.w_init,
            &mut rng,
        );

        Simulation {
            world,
            nematode: Nematode::new(&config.nematode, brain, x, y),
            rng,
        }
    }

    /// One tick, in a fixed order: existing food decays, new food appears, the
    /// nematode senses, its brain decides, and the body moves, eats and spends
    /// energy. Food spawned this tick is at full amount and is only decayed
    /// from the next tick on.
    pub fn step(&mut self) {
        if !self.nematode.alive {
            return;
        }

        decay_food(&mut self.world);
        spawn_food(&mut self.world);

        let sensors = self.nematode.sense(&self.world);
        let (turn, speed) = self.nematode.brain.step(&sensors);

        self.nematode.apply_control(turn, speed);
        self.nematode.integrate();
        self.nematode.clamp_to_world(&self.world);
        self.nematode.eat(&mut self.world);
        self.nematode.drain_energy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BrainConfig, NematodeConfig, WorldConfig};
    use crate::environment::world::{Food, World};
    use rand::SeedableRng;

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
            rng: StdRng::seed_from_u64(seed),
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
}
