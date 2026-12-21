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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;
    use crate::environment::world::Food;

    fn world(d_scent_min: f32, foods: &[(f32, f32, f32)]) -> World {
        let config = WorldConfig {
            d_scent_min,
            ..WorldConfig::default()
        };
        let mut world = World::new_seeded(&config, 1);
        for &(x, y, amount) in foods {
            world.foods.push(Food { x, y, amount });
        }
        world
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn empty_world_smells_nothing() {
        let world = world(5.0, &[]);

        assert_eq!(scent(&world, 10.0, 10.0), [0.0, 0.0]);
    }

    #[test]
    fn single_food_on_axis() {
        let world = world(5.0, &[(10.0, 0.0, 100.0)]);

        let s = scent(&world, 0.0, 0.0);

        assert!(close(s[0], 10.0), "{s:?}");
        assert_eq!(s[1], 0.0);
    }

    #[test]
    fn single_food_behind() {
        let world = world(5.0, &[(10.0, 0.0, 100.0)]);

        let s = scent(&world, 20.0, 0.0);

        assert!(close(s[0], -10.0), "{s:?}");
        assert_eq!(s[1], 0.0);
    }

    #[test]
    fn diagonal_direction_and_magnitude() {
        let world = world(5.0, &[(3.0, 4.0, 50.0)]);

        let s = scent(&world, 0.0, 0.0);

        assert!(close(s[0], 6.0), "{s:?}");
        assert!(close(s[1], 8.0), "{s:?}");
    }

    #[test]
    fn points_at_food_from_all_quadrants() {
        for (food_x, food_y, expect_x, expect_y) in [
            (3.0, 4.0, 6.0, 8.0),
            (-3.0, 4.0, -6.0, 8.0),
            (-3.0, -4.0, -6.0, -8.0),
            (3.0, -4.0, 6.0, -8.0),
        ] {
            let world = world(5.0, &[(food_x, food_y, 50.0)]);

            let s = scent(&world, 0.0, 0.0);

            assert!(
                close(s[0], expect_x) && close(s[1], expect_y),
                "food ({food_x}, {food_y}) gave {s:?}"
            );
        }
    }

    #[test]
    fn saturates_below_minimum_distance() {
        let world = world(5.0, &[(10.0, 0.0, 100.0)]);

        for x in [5.0, 8.0, 9.5] {
            let s = scent(&world, x, 0.0);
            assert!(close(s[0], 20.0), "at x={x} got {s:?}");
        }
    }

    #[test]
    fn zero_on_top_of_food() {
        let world = world(5.0, &[(10.0, 10.0, 100.0)]);

        let s = scent(&world, 10.0, 10.0);

        assert_eq!(s, [0.0, 0.0]);
        assert!(s[0].is_finite() && s[1].is_finite());
    }

    #[test]
    fn no_upper_distance_cap() {
        let world = world(5.0, &[(1000.0, 0.0, 100.0)]);

        let s = scent(&world, 0.0, 0.0);

        assert!(close(s[0], 0.1), "{s:?}");
    }

    #[test]
    fn amount_scales_linearly() {
        let weak = world(5.0, &[(10.0, 0.0, 100.0)]);
        let strong = world(5.0, &[(10.0, 0.0, 200.0)]);

        let weak = scent(&weak, 0.0, 0.0);
        let strong = scent(&strong, 0.0, 0.0);

        assert!(close(strong[0], 2.0 * weak[0]), "{weak:?} {strong:?}");
    }

    #[test]
    fn foods_sum_up() {
        let world = world(5.0, &[(10.0, 0.0, 100.0), (0.0, 10.0, 50.0)]);

        let s = scent(&world, 0.0, 0.0);

        assert!(close(s[0], 10.0), "{s:?}");
        assert!(close(s[1], 5.0), "{s:?}");
    }

    #[test]
    fn uses_the_worlds_config() {
        let mut world = world(5.0, &[(2.0, 0.0, 100.0)]);
        assert!(close(scent(&world, 0.0, 0.0)[0], 20.0));

        world.config.d_scent_min = 1.0;
        assert!(close(scent(&world, 0.0, 0.0)[0], 50.0));
    }
}
