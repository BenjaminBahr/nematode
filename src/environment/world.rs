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
    fn new_starts_empty() {
        let world = World::new_seeded(&config(), 1);

        assert!(world.foods.is_empty());
    }

    #[test]
    fn config_is_a_copy() {
        let mut config = WorldConfig::default();
        let world = World::new_seeded(&config, 1);

        config.x_max = 1.0;
        config.d_food = 0.0;

        assert_eq!(world.config.x_max, 1600.0);
        assert_eq!(world.config.d_food, 0.8);
    }

    #[test]
    fn same_seed_reproduces_spawns() {
        let mut a = World::new_seeded(&config(), 42);
        let mut b = World::new_seeded(&config(), 42);

        for _ in 0..50 {
            spawn_food(&mut a);
            spawn_food(&mut b);
        }

        assert_eq!(a.foods.len(), 50);
        for (food_a, food_b) in a.foods.iter().zip(b.foods.iter()) {
            assert_eq!(
                (food_a.x, food_a.y, food_a.amount),
                (food_b.x, food_b.y, food_b.amount)
            );
        }
    }

    #[test]
    fn different_seeds_diverge() {
        let mut a = World::new_seeded(&config(), 1);
        let mut b = World::new_seeded(&config(), 2);

        for _ in 0..20 {
            spawn_food(&mut a);
            spawn_food(&mut b);
        }

        assert!(
            a.foods
                .iter()
                .zip(b.foods.iter())
                .any(|(fa, fb)| fa.x != fb.x),
            "different seeds produced identical spawns"
        );
    }

    #[test]
    fn unseeded_world_spawns() {
        let mut world = World::new(&config());

        spawn_food(&mut world);

        assert_eq!(world.foods.len(), 1);
    }
}
