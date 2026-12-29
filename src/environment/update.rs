use crate::environment::world::World;

/// Advance the chemical world by one tick, including any scheduled value flip.
pub fn advance(world: &mut World) {
    world.advance_tick();
}
