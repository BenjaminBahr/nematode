mod checkpoint;
mod record;

pub use checkpoint::{Checkpoint, CheckpointError};
pub use record::Recorder;

use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::brain::{self, Brain};
use crate::config::ConfigFile;
use crate::simulation::{RunReport, Simulation};

/// The brain stream and the world stream must not be the same stream.
const SEED_MIX: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug)]
pub struct Evolution {
    config: ConfigFile,
    rng: StdRng,
    population: Vec<Individual>,
    generation: u64,
    best_ever: Option<BestEver>,
}

#[derive(Debug)]
struct Individual {
    brain: Brain,
    report: RunReport,
}

#[derive(Debug)]
struct BestEver {
    generation: u64,
    world_seed: u64,
    report: RunReport,
    brain: Brain,
}

/// What one generation produced, for the console and for the record.
#[derive(Debug, Clone)]
pub struct GenerationReport {
    pub generation: u64,
    pub world_seed: u64,
    pub population: usize,
    pub max_ticks: u64,
    pub max_age: u64,
    pub mean_age: f64,
    pub at_cap: usize,
    pub top: Vec<RunReport>,
    pub best_ever: RunReport,
    pub best_ever_generation: u64,
    pub best_ever_world_seed: u64,
    pub new_best: bool,
}

impl Individual {
    fn new(brain: Brain) -> Self {
        Individual {
            brain,
            report: RunReport::default(),
        }
    }

    fn random(config: &ConfigFile, rng: &mut StdRng) -> Self {
        let brain = brain::mutate(&Brain::new(&config.brain), config.simulation.w_init, rng);
        Individual::new(brain)
    }
}

impl Evolution {
    pub fn new(config: &ConfigFile) -> Self {
        let evolution = &config.evolution;
        assert!(evolution.population > 0, "population must be positive");
        assert!(evolution.n_elite > 0, "n_elite must be positive");
        assert!(
            evolution.n_fresh <= evolution.population,
            "n_fresh cannot exceed the population"
        );
        assert!(
            evolution.population - evolution.n_fresh >= evolution.n_elite,
            "not enough slots for one copy of every elite"
        );
        assert!(evolution.record_top > 0, "record_top must be positive");

        let mut rng = StdRng::seed_from_u64(config.simulation.seed ^ SEED_MIX);
        let population = (0..evolution.population)
            .map(|_| Individual::random(config, &mut rng))
            .collect();

        Evolution {
            config: config.clone(),
            rng,
            population,
            generation: 0,
            best_ever: None,
        }
    }

    /// Evaluate the current generation, record its best, and breed the next.
    pub fn step(&mut self) -> GenerationReport {
        let world_seed = self.world_seed(self.generation);
        let reports = evaluate_population(&self.config, &self.population, world_seed);
        for (individual, report) in self.population.iter_mut().zip(reports) {
            individual.report = report;
        }
        rank_population(&mut self.population);

        let population = self.population.len();
        let top_n = self.config.evolution.record_top.min(population);
        let top = self.population[..top_n]
            .iter()
            .map(|individual| individual.report)
            .collect();
        let max_age = self.population[0].report.age;
        let mean_age = self
            .population
            .iter()
            .map(|individual| individual.report.age as f64)
            .sum::<f64>()
            / population as f64;
        let at_cap = self
            .population
            .iter()
            .filter(|individual| individual.report.age == self.config.simulation.max_ticks)
            .count();

        let current_best = self.population[0].report;
        let new_best = self
            .best_ever
            .as_ref()
            .is_none_or(|best| is_better(&current_best, &best.report));
        if new_best {
            self.best_ever = Some(BestEver {
                generation: self.generation,
                world_seed,
                report: current_best,
                brain: self.population[0].brain.clone(),
            });
        }

        let best = self.best_ever.as_ref().expect("a step always has a best");
        let report = GenerationReport {
            generation: self.generation,
            world_seed,
            population,
            max_ticks: self.config.simulation.max_ticks,
            max_age,
            mean_age,
            at_cap,
            top,
            best_ever: best.report,
            best_ever_generation: best.generation,
            best_ever_world_seed: best.world_seed,
            new_best,
        };

        self.population = breed(&self.population, &self.config, &mut self.rng);
        self.generation += 1;
        report
    }

    /// The genome of the best individual seen so far.
    pub fn best_brain(&self) -> Option<&Brain> {
        self.best_ever.as_ref().map(|best| &best.brain)
    }

    fn world_seed(&self, generation: u64) -> u64 {
        self.config.simulation.seed.wrapping_add(generation)
    }
}

fn rank_population(population: &mut [Individual]) {
    population.sort_by(|a, b| {
        b.report
            .age
            .cmp(&a.report.age)
            .then_with(|| b.report.energy_gained.total_cmp(&a.report.energy_gained))
    });
}

fn is_better(candidate: &RunReport, current: &RunReport) -> bool {
    candidate.age > current.age
        || (candidate.age == current.age && candidate.energy_gained > current.energy_gained)
}

/// Keep one unmutated copy of every elite, fill the rest with mutated children,
/// and add fresh random brains. The parent copy is one of that parent's
/// children, so `n_elite * children_per_elite + n_fresh` is exactly the
/// population.
fn breed(population: &[Individual], config: &ConfigFile, rng: &mut StdRng) -> Vec<Individual> {
    let evolution = &config.evolution;
    let total_children = evolution.population - evolution.n_fresh;
    let children_per_elite = total_children / evolution.n_elite;
    let remainder = total_children % evolution.n_elite;

    let mut next = Vec::with_capacity(evolution.population);
    for (index, parent) in population.iter().take(evolution.n_elite).enumerate() {
        let children = children_per_elite + usize::from(index < remainder);
        next.push(Individual::new(parent.brain.clone()));
        for _ in 1..children {
            next.push(Individual::new(brain::mutate(
                &parent.brain,
                evolution.w_mut,
                rng,
            )));
        }
    }
    for _ in 0..evolution.n_fresh {
        next.push(Individual::random(config, rng));
    }

    assert_eq!(
        next.len(),
        evolution.population,
        "breeding must refill the population"
    );
    next
}

fn evaluate(config: &ConfigFile, brain: &Brain, world_seed: u64) -> RunReport {
    let mut genome = brain.clone();
    genome.state.fill(0.0);
    let mut simulation = Simulation::with_brain(config, genome, world_seed);
    simulation.run(config.simulation.max_ticks)
}

fn evaluate_population(
    config: &ConfigFile,
    population: &[Individual],
    world_seed: u64,
) -> Vec<RunReport> {
    if population.is_empty() {
        return Vec::new();
    }

    let requested = if config.evolution.threads == 0 {
        std::thread::available_parallelism()
            .map(|threads| threads.get())
            .unwrap_or(1)
    } else {
        config.evolution.threads
    };
    let threads = requested.max(1).min(population.len());
    if threads == 1 {
        return population
            .iter()
            .map(|individual| evaluate(config, &individual.brain, world_seed))
            .collect();
    }

    let chunk_size = population.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let handles: Vec<_> = population
            .chunks(chunk_size)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|individual| evaluate(config, &individual.brain, world_seed))
                        .collect::<Vec<_>>()
                })
            })
            .collect();

        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("evaluation thread panicked"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BrainConfig;
    use rand::SeedableRng;

    fn test_config() -> ConfigFile {
        let mut config = ConfigFile::default();
        config.world.x_max = 100.0;
        config.world.y_max = 100.0;
        config.world.p_food_spawn = 0.0;
        config.world.q_food_range = 0.0;
        config.simulation.max_ticks = 20;
        config.evolution.population = 8;
        config.evolution.n_elite = 2;
        config.evolution.n_fresh = 2;
        config.evolution.threads = 2;
        config.evolution.record_top = 3;
        config
    }

    fn individual(age: u64, energy_gained: f32) -> Individual {
        Individual {
            brain: Brain::new(&BrainConfig::default()),
            report: RunReport {
                age,
                energy_gained,
                ..RunReport::default()
            },
        }
    }

    #[test]
    fn ranking_orders_by_age_then_energy_gained() {
        // given
        let mut population = vec![
            individual(5, 100.0),
            individual(10, 1.0),
            individual(10, 9.0),
        ];

        // when
        rank_population(&mut population);

        // then
        let order: Vec<(u64, f32)> = population
            .iter()
            .map(|individual| (individual.report.age, individual.report.energy_gained))
            .collect();
        assert_eq!(order, vec![(10, 9.0), (10, 1.0), (5, 100.0)]);
    }

    #[test]
    fn breeding_keeps_one_copy_of_each_elite_and_fills_the_population() {
        // given two distinguishable parents and a population of ten
        let mut config = test_config();
        config.evolution.population = 10;
        config.evolution.n_elite = 2;
        config.evolution.n_fresh = 2;

        let mut first = Brain::new(&config.brain);
        first.weights[[0, 0]] = 1.0;
        let mut second = Brain::new(&config.brain);
        second.weights[[0, 0]] = 2.0;
        let parents = vec![Individual::new(first), Individual::new(second)];
        let mut rng = StdRng::seed_from_u64(1);

        // when
        let next = breed(&parents, &config, &mut rng);

        // then
        assert_eq!(next.len(), 10);
        assert_eq!(next[0].brain.weights[[0, 0]], 1.0);
        assert_eq!(next[4].brain.weights[[0, 0]], 2.0);
    }

    #[test]
    fn same_seed_reproduces_a_generation_across_thread_counts() {
        // given two evolutions with the same seed but different thread counts
        let mut one_thread = test_config();
        one_thread.evolution.threads = 1;
        let mut two_threads = test_config();
        two_threads.evolution.threads = 2;
        let mut a = Evolution::new(&one_thread);
        let mut b = Evolution::new(&two_threads);

        // when
        let report_a = a.step();
        let report_b = b.step();

        // then
        assert_eq!(report_a.max_age, report_b.max_age);
        assert_eq!(report_a.mean_age, report_b.mean_age);
        assert_eq!(report_a.top.len(), report_b.top.len());
        for (left, right) in report_a.top.iter().zip(&report_b.top) {
            assert_eq!(left.age, right.age);
            assert_eq!(left.energy_gained, right.energy_gained);
        }
        assert_eq!(
            a.best_brain().expect("best brain").weights,
            b.best_brain().expect("best brain").weights
        );
    }
}
