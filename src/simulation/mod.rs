use crate::config::{NematodeConfig, WorldConfig};
use crate::environment::update::update_world;
use crate::environment::world::World;
use crate::nematode::Nematode;

#[derive(Debug)]
pub struct Simulation {
    pub world: World,
    pub nematode: Nematode,
}

impl Simulation {
    pub fn new(world_config: &WorldConfig, nematode_config: &NematodeConfig) -> Self {
        let world = World::new(world_config);
        let x = (world_config.x_min + world_config.x_max) / 2.0;
        let y = (world_config.y_min + world_config.y_max) / 2.0;
        Simulation {
            world,
            nematode: Nematode::new(nematode_config, x, y),
        }
    }

    /// One tick, in a fixed order: world update, movement, boundary clamp,
    /// eating, energy drain (which may kill the nematode).
    pub fn step(&mut self, turn: f32, speed: f32) {
        if !self.nematode.alive {
            return;
        }
        update_world(&mut self.world);
        self.nematode.apply_control(turn, speed);
        self.nematode.integrate();
        self.nematode.clamp_to_world(&self.world);
        self.nematode.eat(&mut self.world);
        self.nematode.drain_energy();
    }
}
