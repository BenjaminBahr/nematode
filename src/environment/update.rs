use crate::environment::config::Config;
use crate::environment::world::{Food, World};
use rand::RngExt;

pub fn spawn_food(config: &Config, world: &mut World) {
    if world.rng.random::<f32>() < config.p_food_spawn {
        let cfg = &world.config;
        let x = cfg.x_min + world.rng.random::<f32>() * (cfg.x_max - cfg.x_min);
        let y = cfg.y_min + world.rng.random::<f32>() * (cfg.y_max - cfg.y_min);
        let amount = config.q_food_base + world.rng.random::<f32>() * config.q_food_range
            - (config.q_food_range / 2.0);

        world.foods.push(Food { x, y, amount });
    }
}

pub fn decay_food(config: &Config, world: &mut World) {
    world.foods.retain_mut(|food| {
        food.amount *= config.d_food;
        food.amount >= 1.0
    });
}

pub fn update_world(config: &Config, world: &mut World) {
    spawn_food(config, world);
    decay_food(config, world);
}
