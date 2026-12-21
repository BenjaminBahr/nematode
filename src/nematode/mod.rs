use std::f32::consts::TAU;

use crate::config::NematodeConfig;
use crate::environment::world::World;

#[derive(Debug)]
pub struct Nematode {
    pub config: NematodeConfig,
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub speed: f32,
    pub energy: f32,
    pub alive: bool,
}

impl Nematode {
    pub fn new(config: &NematodeConfig, x: f32, y: f32) -> Self {
        Nematode {
            config: config.clone(),
            x,
            y,
            heading: 0.0,
            speed: 0.0,
            energy: config.e_start,
            alive: true,
        }
    }

    /// Turn normalized motor commands (both clamped to `[-1, 1]`) into motor
    /// state. `speed` is clamped to the forward direction, so a nematode at
    /// rest keeps (and can still change) its heading.
    pub fn apply_control(&mut self, turn: f32, speed: f32) {
        let turn = turn.clamp(-1.0, 1.0);
        let speed = speed.clamp(-1.0, 1.0);
        self.heading = (self.heading + turn * self.config.w_max).rem_euclid(TAU);
        self.speed = (speed * self.config.v_max).max(0.0);
    }

    /// Move along the current heading.
    pub fn integrate(&mut self) {
        self.x += self.heading.cos() * self.speed;
        self.y += self.heading.sin() * self.speed;
    }

    /// Keep the nematode inside the world. Times out at the boundary are
    /// free; this becomes a death check once walls can be sensed.
    pub fn clamp_to_world(&mut self, world: &World) {
        self.x = self.x.clamp(world.config.x_min, world.config.x_max);
        self.y = self.y.clamp(world.config.y_min, world.config.y_max);
    }

    /// Take up to `q_eat_rate` from the nearest food within `r_eat`. A food
    /// that is not drained completely is left to `decay_food`.
    pub fn eat(&mut self, world: &mut World) {
        let r_eat = self.config.r_eat;
        let mut nearest: Option<(usize, f32)> = None;
        for (i, food) in world.foods.iter().enumerate() {
            let (dx, dy) = (food.x - self.x, food.y - self.y);
            let d2 = dx * dx + dy * dy;
            if d2 > r_eat * r_eat {
                continue;
            }
            if nearest.is_none_or(|(_, best)| d2 < best) {
                nearest = Some((i, d2));
            }
        }

        let Some((i, _)) = nearest else {
            return;
        };

        let taken = world.foods[i].amount.min(self.config.q_eat_rate);
        world.foods[i].amount -= taken;
        if world.foods[i].amount <= 0.0 {
            world.foods.remove(i);
        }
        self.energy = (self.energy + taken).min(self.config.e_max);
    }

    /// Spend energy for one tick. The drain is charged on the commanded speed,
    /// so pushing against a wall is not free. Reaching zero energy kills the
    /// nematode.
    pub fn drain_energy(&mut self) {
        let movement = self.config.c_speed * self.speed.powf(self.config.d_speed);
        self.energy -= self.config.e_basal + movement;
        if self.energy <= 0.0 {
            self.alive = false;
        }
    }
}
