use crate::environment::config::Config;
use rand::rngs::ThreadRng;

#[derive(Debug, Clone)]
pub struct Food {
    pub x: f32,
    pub y: f32,
    pub amount: f32,
}

#[derive(Debug)]
pub struct World {
    pub config: Config,
    pub foods: Vec<Food>,
    pub rng: ThreadRng,
}

impl World {
    pub fn new(config: &Config) -> Self {
        World {
            config: config.clone(),
            foods: Vec::new(),
            rng: rand::rng(),
        }
    }
}
