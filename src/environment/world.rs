use crate::config::WorldConfig;
use rand::rngs::ThreadRng;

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
    pub rng: ThreadRng,
}

impl World {
    pub fn new(config: &WorldConfig) -> Self {
        World {
            config: config.clone(),
            foods: Vec::new(),
            rng: rand::rng(),
        }
    }
}
