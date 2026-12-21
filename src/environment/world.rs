use crate::config::WorldConfig;
use rand::SeedableRng;
use rand::rngs::StdRng;

#[derive(Debug, Clone)]
pub struct Food {
    pub x: f32,
    pub y: f32,
    pub amount: f32,
}

#[derive(Debug)]
pub struct World {
    pub config: WorldConfig,
    pub foods: Vec<Food>,
    pub rng: StdRng,
}

impl World {
    pub fn new(config: &WorldConfig) -> Self {
        World::new_seeded(config, rand::random())
    }

    /// Same as [`World::new`], but with a fixed RNG seed, so a run can be
    /// reproduced.
    pub fn new_seeded(config: &WorldConfig, seed: u64) -> Self {
        World {
            config: config.clone(),
            foods: Vec::new(),
            rng: StdRng::seed_from_u64(seed),
        }
    }
}
