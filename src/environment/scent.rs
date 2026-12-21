use crate::environment::world::World;

/// Net scent at world position `(x, y)`: sum over all foods of
/// `amount * unit_vector_toward_food / distance`, with the distance in the
/// `1 / distance` factor clamped from below to `d_scent_min`. Closer than
/// that the magnitude saturates at `amount / d_scent_min` instead of
/// diverging, while the direction still points at the food.
pub fn scent(world: &World, x: f32, y: f32) -> [f32; 2] {
    let mut v = [0.0f32; 2];
    let d_scent_min = world.config.d_scent_min;
    for food in &world.foods {
        let (dx, dy) = (food.x - x, food.y - y);
        let d = (dx * dx + dy * dy).sqrt();
        // Standing exactly on the food leaves no direction to sense.
        if d < f32::EPSILON {
            continue;
        }
        let w = food.amount / d.max(d_scent_min);
        v[0] += w * dx / d;
        v[1] += w * dy / d;
    }
    v
}
