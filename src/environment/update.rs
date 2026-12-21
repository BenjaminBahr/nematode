use crate::environment::world::{Food, World};
use rand::RngExt;

pub fn spawn_food(world: &mut World) {
    if world.rng.random::<f32>() < world.config.p_food_spawn {
        let cfg = &world.config;
        let x = cfg.x_min + world.rng.random::<f32>() * (cfg.x_max - cfg.x_min);
        let y = cfg.y_min + world.rng.random::<f32>() * (cfg.y_max - cfg.y_min);
        let amount = cfg.q_food_base + world.rng.random::<f32>() * cfg.q_food_range
            - (cfg.q_food_range / 2.0);

        world.foods.push(Food { x, y, amount });
    }
}

pub fn decay_food(world: &mut World) {
    world.foods.retain_mut(|food| {
        food.amount *= world.config.d_food;
        food.amount >= 1.0
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;

    fn world(d_food: f32, p_food_spawn: f32) -> World {
        let config = WorldConfig {
            x_min: 0.0,
            x_max: 100.0,
            y_min: 0.0,
            y_max: 100.0,
            q_food_base: 100.0,
            q_food_range: 50.0,
            p_food_spawn,
            d_food,
            d_scent_min: 5.0,
        };
        World::new_seeded(&config, 12345)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn decay_multiplies_amount() {
        let mut world = world(0.8, 0.0);
        world.foods.push(Food {
            x: 10.0,
            y: 10.0,
            amount: 100.0,
        });

        decay_food(&mut world);

        assert!(close(world.foods[0].amount, 80.0), "{:?}", world.foods[0]);
    }

    #[test]
    fn decay_applies_to_every_food() {
        let mut world = world(0.5, 0.0);
        for amount in [10.0, 20.0, 40.0] {
            world.foods.push(Food {
                x: 1.0,
                y: 1.0,
                amount,
            });
        }

        decay_food(&mut world);

        let amounts: Vec<f32> = world.foods.iter().map(|food| food.amount).collect();
        assert!(
            amounts
                .iter()
                .zip([5.0, 10.0, 20.0])
                .all(|(a, e)| close(*a, e)),
            "{amounts:?}"
        );
    }

    #[test]
    fn decay_removes_food_below_one() {
        let mut world = world(0.8, 0.0);
        world.foods.push(Food {
            x: 1.0,
            y: 1.0,
            amount: 1.2,
        });

        decay_food(&mut world);

        assert!(world.foods.is_empty(), "{:?}", world.foods);
    }

    #[test]
    fn decay_keeps_exactly_one() {
        let mut world = world(1.0, 0.0);
        world.foods.push(Food {
            x: 1.0,
            y: 1.0,
            amount: 1.0,
        });
        world.foods.push(Food {
            x: 2.0,
            y: 1.0,
            amount: 0.999,
        });

        decay_food(&mut world);

        assert_eq!(world.foods.len(), 1);
        assert_eq!(world.foods[0].x, 1.0);
    }

    #[test]
    fn decay_empty_world_is_a_noop() {
        let mut world = world(0.8, 0.0);

        decay_food(&mut world);

        assert!(world.foods.is_empty());
    }

    #[test]
    fn no_spawn_at_zero_probability() {
        let mut world = world(0.8, 0.0);

        for _ in 0..1000 {
            spawn_food(&mut world);
        }

        assert!(world.foods.is_empty());
    }

    #[test]
    fn spawns_once_per_call_at_full_probability() {
        let mut world = world(0.8, 1.0);

        for _ in 0..500 {
            spawn_food(&mut world);
        }

        assert_eq!(world.foods.len(), 500);
    }

    #[test]
    fn spawned_food_is_inside_the_world() {
        let mut world = world(0.8, 1.0);

        for _ in 0..2000 {
            spawn_food(&mut world);
        }

        for food in &world.foods {
            assert!(food.x >= 0.0 && food.x <= 100.0, "{food:?}");
            assert!(food.y >= 0.0 && food.y <= 100.0, "{food:?}");
        }
    }

    #[test]
    fn spawned_amount_within_configured_range() {
        let mut fixed = world(0.8, 1.0);
        fixed.config.q_food_range = 0.0;
        for _ in 0..100 {
            spawn_food(&mut fixed);
            assert_eq!(fixed.foods.last().unwrap().amount, 100.0);
        }

        let mut ranged = world(0.8, 1.0);
        for _ in 0..2000 {
            spawn_food(&mut ranged);
            let amount = ranged.foods.last().unwrap().amount;
            assert!(amount >= 75.0 && amount <= 125.0, "amount {amount}");
        }
    }

    #[test]
    fn spawn_uses_the_worlds_config() {
        let mut world = world(0.8, 1.0);
        spawn_food(&mut world);
        assert_eq!(world.foods.len(), 1);

        world.config.p_food_spawn = 0.0;
        for _ in 0..100 {
            spawn_food(&mut world);
        }

        assert_eq!(world.foods.len(), 1);
    }

    #[test]
    fn spawns_are_spread_over_the_world() {
        let mut world = world(0.8, 1.0);
        for _ in 0..10_000 {
            spawn_food(&mut world);
        }

        let mut quadrants = [0usize; 4];
        for food in &world.foods {
            let index = usize::from(food.x >= 50.0) + 2 * usize::from(food.y >= 50.0);
            quadrants[index] += 1;
        }
        for count in quadrants {
            assert!(count > 2200 && count < 2800, "quadrants {quadrants:?}");
        }

        let min_x = world.foods.iter().map(|f| f.x).fold(f32::MAX, f32::min);
        let max_x = world.foods.iter().map(|f| f.x).fold(f32::MIN, f32::max);
        assert!(min_x < 25.0 && max_x > 75.0, "x range {min_x}..{max_x}");

        let min_amount = world
            .foods
            .iter()
            .map(|f| f.amount)
            .fold(f32::MAX, f32::min);
        let max_amount = world
            .foods
            .iter()
            .map(|f| f.amount)
            .fold(f32::MIN, f32::max);
        assert!(
            min_amount < 85.0 && max_amount > 115.0,
            "amount range {min_amount}..{max_amount}"
        );
    }
}
