use crate::config::{NematodeConfig, WorldConfig};
use crate::environment::update::{decay_food, spawn_food};
use crate::environment::world::World;
use crate::nematode::Nematode;

#[derive(Debug)]
pub struct Simulation {
    pub world: World,
    pub nematode: Nematode,
}

impl Simulation {
    pub fn new(world_config: &WorldConfig, nematode_config: &NematodeConfig) -> Self {
        let world = World::new(world_config);
        let x = (world_config.x_min + world_config.x_max) / 2.0;
        let y = (world_config.y_min + world_config.y_max) / 2.0;
        Simulation {
            world,
            nematode: Nematode::new(nematode_config, x, y),
        }
    }

    /// One tick, in a fixed order: existing food decays, new food appears, then
    /// the nematode moves, eats and spends energy. Food spawned this tick is at
    /// full amount and is only decayed from the next tick on.
    pub fn step(&mut self, turn: f32, speed: f32) {
        if !self.nematode.alive {
            return;
        }
        decay_food(&mut self.world);
        spawn_food(&mut self.world);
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
    use crate::environment::world::{Food, World};
    use std::f32::consts::TAU;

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

    fn seeded_sim(
        world_config: &WorldConfig,
        nematode_config: &NematodeConfig,
        seed: u64,
        x: f32,
        y: f32,
    ) -> Simulation {
        Simulation {
            world: World::new_seeded(world_config, seed),
            nematode: Nematode::new(nematode_config, x, y),
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn new_centers_the_nematode() {
        let sim = Simulation::new(&WorldConfig::default(), &NematodeConfig::default());

        assert!(sim.world.foods.is_empty());
        assert!(sim.nematode.alive);
        assert_eq!((sim.nematode.x, sim.nematode.y), (800.0, 540.0));
    }

    #[test]
    fn existing_food_decays_and_fresh_food_is_full() {
        let mut world_config = world_config();
        world_config.d_food = 0.5;
        world_config.p_food_spawn = 1.0;
        let nematode_config = NematodeConfig {
            r_eat: 0.0,
            ..nematode_config()
        };
        let mut sim = seeded_sim(&world_config, &nematode_config, 7, 10.0, 10.0);
        sim.world.foods.push(Food {
            x: 90.0,
            y: 90.0,
            amount: 100.0,
        });

        sim.step(0.0, 0.0);

        assert_eq!(sim.world.foods.len(), 2);
        let old = sim
            .world
            .foods
            .iter()
            .find(|food| food.x == 90.0 && food.y == 90.0)
            .expect("old food still exists");
        assert!(close(old.amount, 50.0), "old amount {}", old.amount);
        let fresh = sim
            .world
            .foods
            .iter()
            .find(|food| food.x != 90.0 || food.y != 90.0)
            .expect("fresh food exists");
        assert!(close(fresh.amount, 100.0), "fresh amount {}", fresh.amount);
    }

    #[test]
    fn decays_before_eating() {
        let mut world_config = world_config();
        world_config.d_food = 0.8;
        let mut sim = seeded_sim(&world_config, &nematode_config(), 1, 50.0, 50.0);
        sim.world.foods.push(Food {
            x: 51.0,
            y: 50.0,
            amount: 100.0,
        });

        sim.step(0.0, 0.0);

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
        let mut world_config = world_config();
        world_config.d_food = 1.0;
        let mut sim = seeded_sim(&world_config, &nematode_config(), 1, 50.0, 50.0);
        sim.world.foods.push(Food {
            x: 58.0,
            y: 50.0,
            amount: 100.0,
        });

        sim.step(0.0, 1.0);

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
        let mut world_config = world_config();
        world_config.d_food = 1.0;
        let mut sim = seeded_sim(&world_config, &nematode_config(), 1, 99.0, 50.0);
        sim.world.foods.push(Food {
            x: 98.0,
            y: 50.0,
            amount: 100.0,
        });

        sim.step(0.0, 1.0);

        assert_eq!(sim.nematode.x, 100.0);
        assert!(
            close(sim.world.foods[0].amount, 80.0),
            "{:?}",
            sim.world.foods[0]
        );
    }

    #[test]
    fn death_at_zero_energy() {
        let mut nematode_config = nematode_config();
        nematode_config.e_start = 0.1;
        nematode_config.e_basal = 0.1;
        let mut sim = seeded_sim(&world_config(), &nematode_config, 1, 50.0, 50.0);

        sim.step(0.0, 0.0);

        assert_eq!(sim.nematode.energy, 0.0);
        assert!(!sim.nematode.alive);
    }

    #[test]
    fn dead_nematode_freezes_everything() {
        let mut world_config = world_config();
        world_config.p_food_spawn = 1.0;
        world_config.d_food = 0.5;
        let nematode_config = NematodeConfig {
            r_eat: 0.0,
            e_start: 0.1,
            e_basal: 0.1,
            ..nematode_config()
        };
        let mut sim = seeded_sim(&world_config, &nematode_config, 3, 50.0, 50.0);

        sim.step(0.0, 0.0);

        assert!(!sim.nematode.alive);
        assert_eq!(sim.world.foods.len(), 1);
        let before = (
            sim.nematode.x,
            sim.nematode.y,
            sim.nematode.energy,
            sim.world.foods.len(),
            sim.world.foods[0].amount,
        );

        sim.step(0.0, 1.0);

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
        let mut sim = seeded_sim(&world_config(), &nematode_config(), 1, 50.0, 50.0);

        for _ in 0..10 {
            sim.step(0.0, 0.0);
        }

        assert!(
            close(sim.nematode.energy, 99.0),
            "energy {}",
            sim.nematode.energy
        );
    }

    #[test]
    fn long_run_state_stays_valid() {
        let mut world_config = WorldConfig::default();
        world_config.p_food_spawn = 0.01;
        let mut nematode_config = NematodeConfig::default();
        nematode_config.e_start = 1_000_000.0;
        nematode_config.e_max = 1_000_000.0;
        let mut sim = seeded_sim(&world_config, &nematode_config, 99, 800.0, 540.0);

        for tick in 0..5000 {
            let turn = (tick as f32 * 0.01).sin();
            sim.step(turn, 1.0);

            let nematode = &sim.nematode;
            assert!(
                nematode.x.is_finite() && nematode.y.is_finite(),
                "position at tick {tick}"
            );
            assert!(
                nematode.heading.is_finite() && nematode.heading >= 0.0 && nematode.heading <= TAU,
                "heading {} at tick {tick}",
                nematode.heading
            );
            assert!(
                nematode.speed >= 0.0 && nematode.speed <= nematode.config.v_max,
                "speed {} at tick {tick}",
                nematode.speed
            );
            assert!(
                nematode.energy.is_finite() && nematode.energy <= nematode.config.e_max,
                "energy {} at tick {tick}",
                nematode.energy
            );
        }

        assert!(sim.nematode.alive);
    }

    #[test]
    fn long_run_foods_stay_valid() {
        let mut world_config = WorldConfig::default();
        world_config.p_food_spawn = 0.02;
        let mut nematode_config = NematodeConfig::default();
        nematode_config.e_start = 1_000_000.0;
        nematode_config.e_max = 1_000_000.0;
        let mut sim = seeded_sim(&world_config, &nematode_config, 5, 800.0, 540.0);

        for tick in 0..5000 {
            sim.step(0.0, 1.0);

            for food in &sim.world.foods {
                assert!(
                    food.x >= world_config.x_min && food.x <= world_config.x_max,
                    "x {} at tick {tick}",
                    food.x
                );
                assert!(
                    food.y >= world_config.y_min && food.y <= world_config.y_max,
                    "y {} at tick {tick}",
                    food.y
                );
                assert!(
                    food.amount.is_finite() && food.amount > 0.0,
                    "amount {} at tick {tick}",
                    food.amount
                );
                assert!(
                    food.amount
                        <= world_config.q_food_base + world_config.q_food_range / 2.0 + 1e-3,
                    "amount {} at tick {tick}",
                    food.amount
                );
            }
        }
    }
}
