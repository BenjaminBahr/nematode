use crate::config::WorldConfig;
use rand::RngExt;
use rand::SeedableRng;
use rand::rngs::StdRng;

const MAX_PLACEMENT_ATTEMPTS: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chemical {
    A,
    B,
}

impl Chemical {
    pub fn other(self) -> Self {
        match self {
            Chemical::A => Chemical::B,
            Chemical::B => Chemical::A,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChemicalRegion {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub chemical: Chemical,
}

impl ChemicalRegion {
    pub fn new(x: f32, y: f32, radius: f32, chemical: Chemical) -> Self {
        ChemicalRegion {
            x,
            y,
            radius,
            chemical,
        }
    }

    /// Region membership includes the circular boundary.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let dx = self.x - x;
        let dy = self.y - y;
        dx * dx + dy * dy <= self.radius * self.radius
    }
}

#[derive(Debug)]
pub struct World {
    pub config: WorldConfig,
    pub regions: Vec<ChemicalRegion>,
    rng: StdRng,
    /// Number of environmental ticks advanced during this run.
    pub tick: u64,
    /// The first tick on which the next global value flip takes effect.
    pub next_flip_tick: u64,
    /// The chemical whose regions currently nourish the nematode.
    pub nourishing: Chemical,
    pub flip_count: u64,
}

impl World {
    pub fn new(config: &WorldConfig) -> Self {
        World::new_seeded(config, rand::random())
    }

    /// Build a reproducible chemical layout and value-flip schedule.
    pub fn new_seeded(config: &WorldConfig, seed: u64) -> Self {
        validate_config(config);

        let mut rng = StdRng::seed_from_u64(seed);
        let regions = generate_regions(config, &mut rng);
        let mut world = World {
            config: config.clone(),
            regions,
            rng,
            tick: 0,
            next_flip_tick: 0,
            nourishing: Chemical::A,
            flip_count: 0,
        };
        world.nourishing = if world.rng.random::<bool>() {
            Chemical::A
        } else {
            Chemical::B
        };
        world.next_flip_tick = world.sample_flip_interval();
        world
    }

    /// Advance environmental time and apply a scheduled global value flip.
    /// The new value is effective for the whole tick on which it flips.
    pub fn advance_tick(&mut self) {
        self.tick = self.tick.saturating_add(1);
        if self.tick >= self.next_flip_tick {
            self.nourishing = self.nourishing.other();
            self.flip_count = self.flip_count.saturating_add(1);
            let interval = self.sample_flip_interval();
            self.next_flip_tick = self.tick.saturating_add(interval);
        }
    }

    /// Return the chemical at a position, if any. Generated regions are
    /// strictly separated, including their boundaries, so at most one region
    /// can contain a position.
    pub fn chemical_at(&self, x: f32, y: f32) -> Option<Chemical> {
        self.regions
            .iter()
            .find(|region| region.contains(x, y))
            .map(|region| region.chemical)
    }

    pub fn is_nourishing(&self, chemical: Chemical) -> bool {
        self.nourishing == chemical
    }

    /// Signed chemical energy flux at a position. The nourishing and
    /// depleting rates are independent configuration values.
    pub fn energy_flux(&self, x: f32, y: f32, nourishing_rate: f32, depleting_rate: f32) -> f32 {
        assert!(
            nourishing_rate >= 0.0,
            "nourishing rate must be non-negative"
        );
        assert!(depleting_rate <= 0.0, "depleting rate must be non-positive");
        let Some(chemical) = self.chemical_at(x, y) else {
            return 0.0;
        };

        if self.is_nourishing(chemical) {
            nourishing_rate
        } else {
            depleting_rate
        }
    }

    fn sample_flip_interval(&mut self) -> u64 {
        let min = self.config.flip_interval_min;
        let max = self.config.flip_interval_max;
        if min == max {
            min
        } else {
            self.rng.random_range(min..=max)
        }
    }
}

fn validate_config(config: &WorldConfig) {
    assert!(config.x_min < config.x_max, "x_min must be below x_max");
    assert!(config.y_min < config.y_max, "y_min must be below y_max");
    assert!(
        config.region_radius.is_finite() && config.region_radius > 0.0,
        "region_radius must be positive and finite"
    );
    assert!(
        config.scent_strength.is_finite() && config.scent_strength >= 0.0,
        "scent_strength must be non-negative and finite"
    );
    assert!(
        config.d_scent_min.is_finite() && config.d_scent_min > 0.0,
        "d_scent_min must be positive and finite"
    );
    assert!(
        config.flip_interval_min > 0,
        "flip_interval_min must be positive"
    );
    assert!(
        config.flip_interval_max >= config.flip_interval_min,
        "flip_interval_max must not be below flip_interval_min"
    );

    if config.n_regions_a > 0 || config.n_regions_b > 0 {
        let diameter = 2.0 * config.region_radius;
        assert!(
            config.x_max - config.x_min >= diameter && config.y_max - config.y_min >= diameter,
            "the world is too small for the chemical region radius"
        );
    }
}

fn generate_regions(config: &WorldConfig, rng: &mut StdRng) -> Vec<ChemicalRegion> {
    let mut regions = Vec::with_capacity(config.n_regions_a.saturating_add(config.n_regions_b));
    let pairs = config.n_regions_a.max(config.n_regions_b);

    // Interleave the labels so neither chemical is systematically placed first.
    for index in 0..pairs {
        if index < config.n_regions_a {
            regions.push(sample_region(config, rng, &regions, Chemical::A));
        }
        if index < config.n_regions_b {
            regions.push(sample_region(config, rng, &regions, Chemical::B));
        }
    }
    regions
}

fn sample_region(
    config: &WorldConfig,
    rng: &mut StdRng,
    regions: &[ChemicalRegion],
    chemical: Chemical,
) -> ChemicalRegion {
    let radius = config.region_radius;
    let min_x = config.x_min + radius;
    let max_x = config.x_max - radius;
    let min_y = config.y_min + radius;
    let max_y = config.y_max - radius;

    for _ in 0..MAX_PLACEMENT_ATTEMPTS {
        let x = random_coordinate(rng, min_x, max_x);
        let y = random_coordinate(rng, min_y, max_y);
        let overlaps = regions.iter().any(|other| {
            let dx = other.x - x;
            let dy = other.y - y;
            let minimum_distance = radius + other.radius;
            dx * dx + dy * dy <= minimum_distance * minimum_distance
        });

        if !overlaps {
            return ChemicalRegion::new(x, y, radius, chemical);
        }
    }

    panic!(
        "could not place {chemical:?} region after {MAX_PLACEMENT_ATTEMPTS} attempts; \
         reduce the region count or radius"
    );
}

fn random_coordinate(rng: &mut StdRng, min: f32, max: f32) -> f32 {
    if min == max {
        min
    } else {
        rng.random_range(min..=max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> WorldConfig {
        WorldConfig {
            x_max: 100.0,
            y_max: 100.0,
            n_regions_a: 2,
            n_regions_b: 2,
            region_radius: 5.0,
            flip_interval_min: 2,
            flip_interval_max: 2,
            ..WorldConfig::default()
        }
    }

    #[test]
    fn same_seed_reproduces_layout_and_flip_schedule() {
        // given
        let config = config();
        let mut a = World::new_seeded(&config, 42);
        let mut b = World::new_seeded(&config, 42);

        // when
        for _ in 0..5 {
            a.advance_tick();
            b.advance_tick();
        }

        // then
        assert_eq!(a.regions, b.regions);
        assert_eq!(a.nourishing, b.nourishing);
        assert_eq!(a.next_flip_tick, b.next_flip_tick);
        assert_eq!(a.flip_count, b.flip_count);
        assert_eq!(a.tick, b.tick);
    }

    #[test]
    fn generated_regions_have_requested_counts_and_do_not_overlap() {
        // given
        let world = World::new_seeded(&config(), 7);

        // when
        let count_a = world
            .regions
            .iter()
            .filter(|region| region.chemical == Chemical::A)
            .count();
        let count_b = world
            .regions
            .iter()
            .filter(|region| region.chemical == Chemical::B)
            .count();

        // then
        assert_eq!((count_a, count_b), (2, 2));
        for (index, region) in world.regions.iter().enumerate() {
            assert!(region.x - region.radius >= world.config.x_min);
            assert!(region.x + region.radius <= world.config.x_max);
            assert!(region.y - region.radius >= world.config.y_min);
            assert!(region.y + region.radius <= world.config.y_max);
            for other in &world.regions[index + 1..] {
                let dx = region.x - other.x;
                let dy = region.y - other.y;
                let minimum_distance = region.radius + other.radius;
                assert!(dx * dx + dy * dy > minimum_distance * minimum_distance);
            }
        }
    }

    #[test]
    fn scheduled_flip_reverses_the_global_value() {
        // given
        let mut world = World::new_seeded(&config(), 7);
        let initial = world.nourishing;
        assert_eq!(world.next_flip_tick, 2);

        // when
        world.advance_tick();
        world.advance_tick();

        // then
        assert_eq!(world.nourishing, initial.other());
        assert_eq!(world.next_flip_tick, 4);
        assert_eq!(world.flip_count, 1);
    }

    #[test]
    fn chemical_flux_uses_independent_configured_rates() {
        // given
        let mut config = config();
        config.n_regions_a = 0;
        config.n_regions_b = 0;
        let mut world = World::new_seeded(&config, 1);
        world
            .regions
            .push(ChemicalRegion::new(50.0, 50.0, 5.0, Chemical::A));
        world
            .regions
            .push(ChemicalRegion::new(70.0, 50.0, 5.0, Chemical::B));
        world.nourishing = Chemical::A;

        // when
        let a_nourishing = world.energy_flux(50.0, 50.0, 20.0, -7.0);
        let b_depleting = world.energy_flux(70.0, 50.0, 20.0, -7.0);
        world.nourishing = Chemical::B;
        let a_depleting = world.energy_flux(50.0, 50.0, 20.0, -7.0);
        let b_nourishing = world.energy_flux(70.0, 50.0, 20.0, -7.0);

        // then
        assert_eq!((a_nourishing, b_depleting), (20.0, -7.0));
        assert_eq!((a_depleting, b_nourishing), (-7.0, 20.0));
        assert_eq!(world.energy_flux(0.0, 0.0, 20.0, -7.0), 0.0);
    }

    #[test]
    fn region_membership_includes_the_boundary() {
        // given
        let mut config = config();
        config.n_regions_a = 0;
        config.n_regions_b = 0;
        let mut world = World::new_seeded(&config, 1);
        world
            .regions
            .push(ChemicalRegion::new(50.0, 50.0, 5.0, Chemical::A));

        // when
        let on_boundary = world.chemical_at(55.0, 50.0);
        let outside = world.chemical_at(55.01, 50.0);

        // then
        assert_eq!(on_boundary, Some(Chemical::A));
        assert_eq!(outside, None);
    }
}
