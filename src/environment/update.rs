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
        // given
        let mut world = world(0.8, 0.0);
        world.foods.push(Food {
            x: 10.0,
            y: 10.0,
            amount: 100.0,
        });

        // when
        decay_food(&mut world);

        // then
        assert!(close(world.foods[0].amount, 80.0), "{:?}", world.foods[0]);
    }

    #[test]
    fn decay_applies_to_every_food() {
        // given
        let mut world = world(0.5, 0.0);
        for amount in [10.0, 20.0, 40.0] {
            world.foods.push(Food {
                x: 1.0,
                y: 1.0,
                amount,
            });
        }

        // when
        decay_food(&mut world);

        // then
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
        // given
        let mut world = world(0.8, 0.0);
        world.foods.push(Food {
            x: 1.0,
            y: 1.0,
            amount: 1.2,
        });

        // when
        decay_food(&mut world);

        // then
        assert!(world.foods.is_empty(), "{:?}", world.foods);
    }

    #[test]
    fn decay_keeps_exactly_one() {
        // given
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

        // when
        decay_food(&mut world);

        // then
        assert_eq!(world.foods.len(), 1);
        assert_eq!(world.foods[0].x, 1.0);
    }

    #[test]
    fn no_spawn_at_zero_probability() {
        // given
        let mut world = world(0.8, 0.0);

        // when
        for _ in 0..10 {
            spawn_food(&mut world);
        }

        // then
        assert!(world.foods.is_empty());
    }

    #[test]
    fn spawns_once_per_call_at_full_probability() {
        // given
        let mut world = world(0.8, 1.0);

        // when
        for _ in 0..5 {
            spawn_food(&mut world);
        }

        // then
        assert_eq!(world.foods.len(), 5);
    }

    #[test]
    fn spawned_food_is_inside_the_world() {
        // given
        let mut world = world(0.8, 1.0);

        // when
        for _ in 0..100 {
            spawn_food(&mut world);
        }

        // then
        for food in &world.foods {
            assert!(food.x >= 0.0 && food.x <= 100.0, "{food:?}");
            assert!(food.y >= 0.0 && food.y <= 100.0, "{food:?}");
        }
    }

    #[test]
    fn spawned_amount_is_base_when_range_is_zero() {
        // given
        let mut world = world(0.8, 1.0);
        world.config.q_food_range = 0.0;

        // when
        for _ in 0..10 {
            spawn_food(&mut world);
        }

        // then
        for food in &world.foods {
            assert_eq!(food.amount, 100.0);
        }
    }

    #[test]
    fn spawned_amount_stays_within_configured_range() {
        // given
        let mut world = world(0.8, 1.0);

        // when
        for _ in 0..200 {
            spawn_food(&mut world);
        }

        // then
        for food in &world.foods {
            assert!(
                food.amount >= 75.0 && food.amount <= 125.0,
                "amount {}",
                food.amount
            );
        }
    }
}
