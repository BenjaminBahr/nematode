use ndarray::Array1;
use rand::rngs::ThreadRng;
use rand::Rng;

#[derive(Debug, Clone)]
pub struct Food {
    pub x: f32,
    pub y: f32,
    pub amount: f32,
}

#[derive(Debug)]
pub struct World {
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub foods: Vec<Food>,
    pub rng: ThreadRng,
}

impl World {
    pub fn new(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Self {
        World {
            min_x,
            max_x,
            min_y,
            max_y,
            foods: Vec::new(),
            rng: rand::rng(),
        }
    }
}
