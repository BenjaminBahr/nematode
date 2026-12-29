use crate::environment::world::{Chemical, World};

/// Net direction field for one chemical at world position `(x, y)`.
///
/// Each persistent region contributes
/// `scent_strength * unit_vector_toward_region / distance²`, with the distance
/// in the inverse-square factor clamped from below to `d_scent_min`. The two
/// chemicals have independent fields; their current nourishing value does not
/// affect these neutral direction signals.
pub fn chemical_scent(world: &World, x: f32, y: f32, chemical: Chemical) -> [f32; 2] {
    let mut v = [0.0f32; 2];
    let d_scent_min = world.config.d_scent_min;
    for region in world
        .regions
        .iter()
        .filter(|region| region.chemical == chemical)
    {
        let (dx, dy) = (region.x - x, region.y - y);
        let d = (dx * dx + dy * dy).sqrt();
        // Standing exactly on a region center leaves no direction to sense.
        if d < f32::EPSILON {
            continue;
        }
        let w = world.config.scent_strength / d.max(d_scent_min).powi(2);
        v[0] += w * dx / d;
        v[1] += w * dy / d;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;
    use crate::environment::world::ChemicalRegion;

    fn world(regions: &[(f32, f32, Chemical)]) -> World {
        let config = WorldConfig {
            x_max: 100.0,
            y_max: 100.0,
            n_regions_a: 0,
            n_regions_b: 0,
            scent_strength: 100.0,
            d_scent_min: 5.0,
            ..WorldConfig::default()
        };
        let mut world = World::new_seeded(&config, 1);
        for &(x, y, chemical) in regions {
            world.regions.push(ChemicalRegion::new(x, y, 5.0, chemical));
        }
        world
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn single_chemical_on_axis() {
        // given
        let world = world(&[(10.0, 0.0, Chemical::A)]);

        // when
        let a = chemical_scent(&world, 0.0, 0.0, Chemical::A);
        let b = chemical_scent(&world, 0.0, 0.0, Chemical::B);

        // then
        assert!(close(a[0], 1.0), "{a:?}");
        assert_eq!(a[1], 0.0);
        assert_eq!(b, [0.0, 0.0]);
    }

    #[test]
    fn chemical_fields_are_independent() {
        // given
        let world = world(&[(10.0, 0.0, Chemical::A), (0.0, 10.0, Chemical::B)]);

        // when
        let a = chemical_scent(&world, 0.0, 0.0, Chemical::A);
        let b = chemical_scent(&world, 0.0, 0.0, Chemical::B);

        // then
        assert!(close(a[0], 1.0) && close(a[1], 0.0), "{a:?}");
        assert!(close(b[0], 0.0) && close(b[1], 1.0), "{b:?}");
    }

    #[test]
    fn same_chemical_regions_sum_up() {
        // given
        let world = world(&[(10.0, 0.0, Chemical::A), (0.0, 10.0, Chemical::A)]);

        // when
        let scent = chemical_scent(&world, 0.0, 0.0, Chemical::A);

        // then
        assert!(close(scent[0], 1.0) && close(scent[1], 1.0), "{scent:?}");
    }

    #[test]
    fn scent_saturates_below_minimum_distance() {
        // given
        let world = world(&[(10.0, 0.0, Chemical::A)]);

        // when
        let scent = chemical_scent(&world, 5.0, 0.0, Chemical::A);

        // then
        assert!(close(scent[0], 4.0), "{scent:?}");
        assert_eq!(scent[1], 0.0);
    }

    #[test]
    fn zero_on_top_of_a_region_center() {
        // given
        let world = world(&[(10.0, 0.0, Chemical::A)]);

        // when
        let scent = chemical_scent(&world, 10.0, 0.0, Chemical::A);

        // then
        assert_eq!(scent, [0.0, 0.0]);
    }
}
