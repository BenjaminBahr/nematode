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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::update::spawn_food;

    fn config() -> WorldConfig {
        WorldConfig {
            p_food_spawn: 1.0,
            ..WorldConfig::default()
        }
    }

    #[test]
    fn same_seed_reproduces_spawns() {
        // given
        let mut a = World::new_seeded(&config(), 42);
        let mut b = World::new_seeded(&config(), 42);

        // when
        for _ in 0..50 {
            spawn_food(&mut a);
            spawn_food(&mut b);
        }

        // then
        assert_eq!(a.foods.len(), 50);
        for (food_a, food_b) in a.foods.iter().zip(b.foods.iter()) {
            assert_eq!(
                (food_a.x, food_a.y, food_a.amount),
                (food_b.x, food_b.y, food_b.amount)
            );
        }
    }
}
