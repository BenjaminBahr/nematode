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

pub fn update_world(world: &mut World) {
    spawn_food(world);
    decay_food(world);
}
