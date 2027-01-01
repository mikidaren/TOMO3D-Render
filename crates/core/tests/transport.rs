use std::f64::consts::PI;
use tomo_render_core::*;
const Z: V = V(0., 0., 1.);
const CAM: Camera = Camera {
    eye: V::ZERO,
    forward: V(0., 0., -1.),
    up: V(0., 1., 0.),
    vertical_fov_deg: 0.001,
};
const SKY: Light = Light {
    sky: V::ONE,
    toward_sun: Z,
    sun: V::ZERO,
};
const S: Settings = Settings {
    width: 1,
    height: 1,
    samples: 1,
    max_bounces: 8,
    seed: 47,
};
fn face(z: f64, material: Material) -> Triangle {
    Triangle {
        id: 1,
        material,
        vertices: [V(-10., -10., z), V(10., -10., z), V(0., 10., z)],
    }
}
fn pixel(f: Vec<Triangle>, l: Light, s: Settings) -> V {
    Scene::new(f).unwrap().render(CAM, l, s).unwrap().linear[0]
}
fn near(x: f64, y: f64, e: f64) {
    assert!((x - y).abs() < e, "{x} vs {y}")
}
#[test]
fn bvh_nearest_axis_parallel_and_miss() {
    let faces = (1..=64)
        .rev()
        .map(|i| Triangle {
            id: i,
            ..face(-(i as f64), Material::Diffuse(V::ONE))
        })
        .collect();
    let scene = Scene::new(faces).unwrap();
    for i in 0..64 {
        let h = scene.intersect(Z * -(i as f64), -Z * 2.).unwrap().unwrap();
        assert_eq!(h.id, i + 1);
        near(h.distance, 1., 1e-10)
    }
    assert!(scene.intersect(V(11., 0., 0.), -Z).unwrap().is_none());
    assert_eq!(scene.intersect(Z, V::ZERO).unwrap_err(), Error::Ray)
}
#[test]
fn lambert_and_shadow() {
    let floor = face(-1., Material::Diffuse(V::ONE * 0.5));
    let l = Light {
        sky: V::ZERO,
        toward_sun: V(1., 0., 1.),
        sun: V::ONE * PI,
    };
    near(pixel(vec![floor], l, S).0, 0.5 / 2f64.sqrt(), 1e-12);
    let block = Triangle {
        vertices: [V(0.25, -1., -0.5), V(1., -1., -0.5), V(0.5, 1., -0.5)],
        ..floor
    };
    assert_eq!(
        pixel(
            vec![floor, block],
            l,
            Settings {
                max_bounces: 0,
                ..S
            }
        ),
        V::ZERO
    )
}
#[test]
fn diffuse_bounce_and_mirror() {
    let a = V(0.25, 0.5, 0.75);
    for mat in [Material::Diffuse(a), Material::Mirror(a)] {
        let t = face(-1., mat);
        assert_eq!(pixel(vec![t], SKY, S), a);
        assert_eq!(
            pixel(
                vec![t],
                SKY,
                Settings {
                    max_bounces: 0,
                    ..S
                }
            ),
            V::ZERO
        );
    }
    let mut back = face(1., Material::Diffuse(V::ONE * 0.5));
    back.vertices.swap(1, 2);
    let l = Light {
        sky: V::ZERO,
        toward_sun: V(1., 0., -0.01),
        sun: V::ONE * PI,
    };
    let pair = vec![face(-1., Material::Mirror(a)), back];
    let first = pixel(
        pair.clone(),
        l,
        Settings {
            max_bounces: 1,
            ..S
        },
    )
    .0;
    near(first, 0.125 * 0.01 / 1.0001f64.sqrt(), 1e-10);
    // Extra paths can illuminate the same diffuse face again.
    let full = pixel(pair, l, S).0;
    assert!(full > first && full <= first / (1. - 0.125) + 1e-12);
}
#[test]
fn fresnel_snell_and_total_internal_reflection() {
    near(dielectric(1., 1., 1.5).unwrap().0, 0.04, 1e-12);
    let (r, t) = dielectric(0.5, 1., 1.5).unwrap();
    assert!(r > 0.04);
    near(t.unwrap(), (2f64 / 3.).sqrt(), 1e-12);
    assert_eq!(dielectric(0.5, 1.5, 1.).unwrap(), (1., None));
    assert_eq!(dielectric(0., 1., 1.).unwrap(), (0., Some(0.)));
    assert!(dielectric(f64::NAN, 1., 1.5).is_err())
}
fn slab(depth: f64, ior: f64) -> Vec<Triangle> {
    let m = Material::Glass {
        ior,
        absorption: V(1., 2., 0.),
    };
    let mut exit = face(-1. - depth, m);
    exit.vertices.swap(1, 2);
    vec![face(-1., m), exit]
}
#[test]
fn beer_lambert_thickness() {
    for depth in [0.25, 1., 2.] {
        let p = pixel(slab(depth, 1.), SKY, S);
        near(p.0, (-depth).exp(), 2e-6);
        near(p.1, (-2. * depth).exp(), 3e-6);
        assert_eq!(p.2, 1.)
    }
}
#[test]
fn multiple_internal_reflections_match_geometric_series() {
    let p = pixel(
        slab(1., 1.5),
        SKY,
        Settings {
            samples: 65536,
            max_bounces: 24,
            ..S
        },
    );
    let a = (-1f64).exp();
    let expected = 0.04 + 0.96f64.powi(2) * a / (1. - 0.04 * a);
    println!("glass measured {:?}, target red {}", p, expected);
    near(p.0, expected, 0.004);
    near(p.2, 1., 1e-9);
}
#[test]
fn invalid_inputs_and_open_glass() {
    let mut bad = face(0., Material::Mirror(V::ONE));
    bad.vertices[0] = bad.vertices[1];
    assert!(matches!(Scene::new(vec![bad]), Err(Error::Geometry)));
    assert!(matches!(
        Scene::new(vec![face(0., Material::Diffuse(-Z))]),
        Err(Error::Material)
    ));
    let scene = Scene::new(vec![slab(1., 1.)[0]]).unwrap();
    assert_eq!(scene.render(CAM, SKY, S).unwrap_err(), Error::Medium);
    assert_eq!(
        scene.render(Camera { up: Z, ..CAM }, SKY, S).unwrap_err(),
        Error::Camera
    );
    assert_eq!(
        scene
            .render(
                CAM,
                SKY,
                Settings {
                    width: u32::MAX,
                    height: u32::MAX,
                    ..S
                }
            )
            .unwrap_err(),
        Error::Settings
    );
    assert_eq!(
        scene.render(CAM, Light { sun: -Z, ..SKY }, S).unwrap_err(),
        Error::Light
    )
}
#[test]
fn hdr_and_display_output() {
    let scene = Scene::new(vec![]).unwrap();
    let l = Light {
        sky: V(2., 0.5, 0.),
        ..SKY
    };
    let s = Settings {
        width: 64,
        height: 32,
        ..S
    };
    let frame = scene.render(CAM, l, s).unwrap();
    let bytes = frame.ppm(0.).unwrap();
    assert!(bytes.starts_with(b"P6\n64 32\n255\n"));
    assert!(bytes.ends_with(&[255, 188, 0]));
    assert_eq!(frame.linear, vec![l.sky; 2048]);
    assert_eq!(bytes, scene.render(CAM, l, s).unwrap().ppm(0.).unwrap());
}
