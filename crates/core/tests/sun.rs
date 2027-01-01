use std::f64::consts::PI;
use tomo_render_core::*;
const Z: V = V(0., 0., 1.);
fn surface(z: f64, id: u64, material: Material) -> Triangle {
    Triangle {
        id,
        material,
        vertices: [V(-10., -10., z), V(10., -10., z), V(0., 10., z)],
    }
}
fn pane(z: f64, id: u64) -> [Triangle; 2] {
    let glass = Material::Glass {
        ior: 1.5,
        absorption: V(0., 1., 2.),
    };
    let mut front = surface(z, id, glass);
    front.vertices.swap(0, 1);
    [front, surface(z + 0.5, id, glass)]
}
fn measure(mut faces: Vec<Triangle>, dir: V) -> Result<V, Error> {
    faces.push(surface(-1., 0, Material::Diffuse(V::ONE)));
    let frame = Scene::new(faces)?.render(
        Camera {
            eye: V::ZERO,
            forward: -Z,
            up: V(0., 1., 0.),
            vertical_fov_deg: 0.001,
        },
        Light {
            sky: V::ZERO,
            sun: V::ONE * PI,
            toward_sun: dir,
        },
        Settings {
            width: 1,
            height: 1,
            samples: 1,
            max_bounces: 0,
            seed: 22,
        },
    )?;
    Ok(frame.linear[0])
}
#[test]
fn direct_sun_through_separate_panes() {
    for count in 1..=2 {
        let faces = (1..=count).flat_map(|i| pane(i as f64, i)).collect();
        let V(r, g, b) = measure(faces, Z).unwrap();
        let t = 0.96f64.powi(2 * count as i32);
        assert!((r - t).abs() < 1e-10, "{r} vs {t}");
        assert!((g - t * (-0.5 * count as f64).exp()).abs() < 1e-10);
        assert!((b - t * (-(count as f64)).exp()).abs() < 1e-10);
    }
}
#[test]
fn slanted_beam_tracks_refracted_path() {
    let dir = V(1., 0., 1.);
    let mut faces = pane(1., 1).to_vec();
    let V(r, g, _) = measure(faces.clone(), dir).unwrap();
    let ct = (1. - 0.5 / 2.25f64).sqrt();
    assert!(r > 0.6 && (g / r - (-0.5 / ct).exp()).abs() < 1e-10);
    // At z=2, the unrefracted ray would pass x=3, outside this blocker.
    faces.push(Triangle {
        vertices: [V(2.68, -1., 2.), V(2.86, -1., 2.), V(2.77, 1., 2.)],
        ..surface(2., 2, Material::Mirror(V::ONE))
    });
    assert_eq!(measure(faces, dir).unwrap(), V::ZERO);
}
#[test]
fn missing_exit_is_not_open_sky() {
    assert_eq!(measure(vec![pane(1., 1)[0]], Z), Err(Error::Medium));
}
