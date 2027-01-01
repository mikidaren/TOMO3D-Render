use std::time::Instant;
use tomo_render_core::*;
fn layers(count: usize) -> Scene {
    Scene::new(
        (0..count)
            .map(|index| {
                let z = index as f64;
                Triangle {
                    id: index as u64,
                    material: Material::Diffuse(V::ONE),
                    vertices: [V(-1., -1., z), V(1., -1., z), V(0., 1., z)],
                }
            })
            .collect(),
    )
    .unwrap()
}
#[test]
fn opposing_rays_find_nearest_layer() {
    const N: usize = 2048;
    let scene = layers(N);
    for (start, dir, expected) in [(-1., 1., 0), (N as f64, -1., N - 1)] {
        let now = Instant::now();
        for i in 0..1024 {
            let x = (i as f64 / 1024. - 0.5) * 0.5;
            let hit = scene
                .intersect(V(x, 0., start), V(0., 0., dir))
                .unwrap()
                .unwrap();
            assert_eq!(hit.index, expected);
            assert_eq!(hit.distance, 1.);
        }
        println!("dir {dir}, 1024 rays over {N} layers {:?}", now.elapsed());
    }
}
#[test]
fn equal_distance_across_children_preserves_original_index() {
    // Both leaf groups cover the ray. Face 0 must win from either direction.
    let scene = Scene::new(
        (0..16)
            .map(|i| {
                let x = if i % 2 == 0 { -1. } else { 1. };
                Triangle {
                    id: i,
                    material: Material::Mirror(V::ONE),
                    vertices: [V(-3. + x, -1., 0.), V(3. + x, -1., 0.), V(x, 1., 0.)],
                }
            })
            .collect(),
    )
    .unwrap();
    for x in [-0.1, 0.1] {
        let hit = scene
            .intersect(V(-x, 0., 1.), V(x, 0., -1.))
            .unwrap()
            .unwrap();
        assert_eq!(hit.id, 0);
    }
}
