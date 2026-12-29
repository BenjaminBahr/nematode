use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::brain::{self, Brain};
use crate::config::ConfigFile;
use crate::environment::update::advance;
use crate::environment::world::World;
use crate::nematode::Nematode;

#[derive(Debug)]
pub struct Simulation {
    pub world: World,
    pub nematode: Nematode,
}

/// Outcome of one bounded run, used for selection and for the human-readable
/// record. `energy_gained` is the signed, realized chemical energy change:
/// nourishment is positive, depletion is negative, and gain above `e_max` is
/// ignored. Basal and movement costs are not included in this field.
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
        // the world's chemical layout and flip schedule.
        let mut rng = StdRng::seed_from_u64(config.simulation.seed.wrapping_add(1));
        let brain = brain::mutate(
            &Brain::new(&config.brain),
            config.simulation.w_init,
            &mut rng,
        );

        Self::with_brain(config, brain, config.simulation.seed)
    }

    /// A run around a supplied genome. The caller chooses the world seed, so
    /// many individuals can be compared in identical chemical worlds.
    pub fn with_brain(config: &ConfigFile, brain: Brain, world_seed: u64) -> Self {
        let world = World::new_seeded(&config.world, world_seed);
        let x = (config.world.x_min + config.world.x_max) / 2.0;
        let y = (config.world.y_min + config.world.y_max) / 2.0;

        Simulation {
            world,
            nematode: Nematode::new(&config.nematode, brain, x, y),
        }
    }

    /// One tick, in a fixed order: advance the chemical clock and apply any
    /// scheduled flip, sense, let the brain decide, move and clamp, apply the
    /// chemical energy flux at the new position, then spend basal/movement
    /// energy. Sensing therefore describes the position before movement, while
    /// the chemical effect uses the position after movement, just as eating
    /// did in the food world. Returns signed realized chemical energy change.
    pub fn step(&mut self) -> f32 {
        if !self.nematode.alive {
            return 0.0;
        }
        if self.nematode.energy <= 0.0 {
            self.nematode.alive = false;
            return 0.0;
        }

        advance(&mut self.world);

        let sensors = self.nematode.sense(&self.world);
        let (turn, speed) = self.nematode.brain.step(&sensors);

        self.nematode.apply_control(turn, speed);
        self.nematode.integrate();
        self.nematode.clamp_to_world(&self.world);

        let flux = self.world.energy_flux(
            self.nematode.x,
            self.nematode.y,
            self.nematode.config.q_eat_rate,
            self.nematode.config.q_deplete_rate,
        );
        let before = self.nematode.energy;
        let after = before + flux;
        self.nematode.energy = if flux > 0.0 {
            after.min(self.nematode.config.e_max)
        } else {
            after
        };
        let gained = self.nematode.energy - before;

        // Chemical depletion can kill immediately; do not charge another
        // basal/movement drain after that death.
        if self.nematode.energy <= 0.0 {
            self.nematode.alive = false;
            return gained;
        }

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
    use crate::environment::world::{Chemical, ChemicalRegion};

    fn world_config() -> WorldConfig {
        WorldConfig {
            x_min: 0.0,
            x_max: 100.0,
            y_min: 0.0,
            y_max: 100.0,
            n_regions_a: 0,
            n_regions_b: 0,
            region_radius: 5.0,
            scent_strength: 100.0,
            d_scent_min: 5.0,
            ..WorldConfig::default()
        }
    }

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

    fn add_region(world: &mut World, x: f32, y: f32, chemical: Chemical) {
        let radius = world.config.region_radius;
        world
            .regions
            .push(ChemicalRegion::new(x, y, radius, chemical));
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn step_applies_chemical_flux_after_movement() {
        // given
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 1.0);
        add_region(&mut sim.world, 58.0, 50.0, Chemical::A);
        sim.world.nourishing = Chemical::A;

        // when
        let gained = sim.step();

        // then
        assert!(close(sim.nematode.x, 54.0), "x {}", sim.nematode.x);
        assert!(close(gained, 20.0), "gained {gained}");
        assert!(
            close(sim.nematode.energy, 119.5),
            "energy {}",
            sim.nematode.energy
        );
    }

    #[test]
    fn depletion_uses_configured_rate_and_causes_immediate_death() {
        // given
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 0.0);
        sim.nematode.config.q_deplete_rate = -7.0;
        sim.nematode.energy = 7.0;
        add_region(&mut sim.world, 50.0, 50.0, Chemical::A);
        sim.world.nourishing = Chemical::B;

        // when
        let gained = sim.step();

        // then
        assert!(!sim.nematode.alive);
        assert_eq!(sim.nematode.energy, 0.0);
        assert_eq!(gained, -7.0);
    }

    #[test]
    fn zero_energy_cannot_be_revived_by_nourishment() {
        // given
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 0.0);
        sim.nematode.energy = 0.0;
        add_region(&mut sim.world, 50.0, 50.0, Chemical::A);
        sim.world.nourishing = Chemical::A;

        // when
        let gained = sim.step();

        // then
        assert!(!sim.nematode.alive);
        assert_eq!(sim.nematode.energy, 0.0);
        assert_eq!(gained, 0.0);
        assert_eq!(sim.world.tick, 0);
    }

    #[test]
    fn energy_gain_over_cap_is_ignored() {
        // given
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 0.0);
        sim.nematode.energy = 145.0;
        add_region(&mut sim.world, 50.0, 50.0, Chemical::A);
        sim.world.nourishing = Chemical::A;

        // when
        let gained = sim.step();

        // then
        assert!(close(gained, 5.0), "gained {gained}");
        assert!(
            close(sim.nematode.energy, 149.9),
            "energy {}",
            sim.nematode.energy
        );
    }

    #[test]
    fn scheduled_flip_applies_to_the_same_ticks_flux() {
        // given
        let mut config = world_config();
        config.flip_interval_min = 1;
        config.flip_interval_max = 1;
        let mut sim = sim(&config, &nematode_config(), 1, 50.0, 50.0, 0.0);
        add_region(&mut sim.world, 50.0, 50.0, Chemical::A);
        sim.world.nourishing = Chemical::A;

        // when
        let gained = sim.step();

        // then
        assert_eq!(sim.world.nourishing, Chemical::B);
        assert_eq!(gained, -40.0);
        assert!(
            close(sim.nematode.energy, 59.9),
            "energy {}",
            sim.nematode.energy
        );
    }

    #[test]
    fn step_does_not_change_weights_or_biases() {
        // given
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 0.0);
        sim.nematode.brain.weights[[0, 0]] = 0.25;
        sim.nematode.brain.bias[0] = 0.1;
        let weights = sim.nematode.brain.weights.clone();
        let bias = sim.nematode.brain.bias.clone();

        // when
        sim.step();

        // then
        assert_eq!(sim.nematode.brain.weights, weights);
        assert_eq!(sim.nematode.brain.bias, bias);
    }

    #[test]
    fn dead_nematode_freezes_the_world() {
        // given
        let mut config = nematode_config();
        config.e_start = 0.1;
        config.e_basal = 0.1;
        let mut sim = sim(&world_config(), &config, 3, 50.0, 50.0, 0.0);
        sim.step();
        assert!(!sim.nematode.alive);
        let before = (
            sim.world.tick,
            sim.world.next_flip_tick,
            sim.world.nourishing,
            sim.world.flip_count,
            sim.world.regions.len(),
            sim.nematode.energy,
        );

        // when
        let gained = sim.step();

        // then
        assert_eq!(gained, 0.0);
        assert_eq!(
            before,
            (
                sim.world.tick,
                sim.world.next_flip_tick,
                sim.world.nourishing,
                sim.world.flip_count,
                sim.world.regions.len(),
                sim.nematode.energy,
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
        let mut config = nematode_config();
        config.e_start = 2.5;
        config.e_basal = 0.5;

        // when
        let mut to_death = sim(&world_config(), &config, 1, 50.0, 50.0, 0.0);
        let dead = to_death.run(100);
        let mut to_cap = sim(&world_config(), &config, 1, 50.0, 50.0, 0.0);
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
    fn run_reports_signed_chemical_energy() {
        // given a nourishing A region under the nematode
        let mut sim = sim(&world_config(), &nematode_config(), 1, 50.0, 50.0, 0.0);
        add_region(&mut sim.world, 50.0, 50.0, Chemical::A);
        sim.world.nourishing = Chemical::A;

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
