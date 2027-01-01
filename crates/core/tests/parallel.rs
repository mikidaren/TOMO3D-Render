use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use tomo_render_core::*;

fn inputs() -> (Scene, Camera, Light, Settings) {
    let t = Triangle {
        id: 1,
        vertices: [V(-2., -2., -2.), V(2., -2., -2.), V(0., 2., -2.)],
        material: Material::Diffuse(V(0.2, 0.4, 0.8)),
    };
    (
        Scene::new(vec![t]).unwrap(),
        Camera {
            eye: V::ZERO,
            forward: V(0., 0., -1.),
            up: V(0., 1., 0.),
            vertical_fov_deg: 75.,
        },
        Light {
            sky: V::ONE,
            toward_sun: V(1., 1., 1.),
            sun: V::ONE,
        },
        Settings {
            width: 37,
            height: 19,
            samples: 7,
            max_bounces: 3,
            seed: 123,
        },
    )
}

#[test]
fn fixed_seed_matches_across_uneven_chunks() {
    let (scene, c, l, s) = inputs();
    let reference = scene.render(c, l, s).unwrap();
    assert!(reference.linear.windows(2).any(|w| w[0] != w[1]));
    for workers in [1, 2, 3, 8, usize::MAX] {
        let frame = scene
            .render_with(c, l, s, workers, &AtomicBool::new(false))
            .unwrap();
        assert_eq!(frame.linear, reference.linear);
    }
}

#[test]
fn reject_invalid_workers_and_discard_cancelled_frame() {
    let (scene, c, l, s) = inputs();
    let cancel = AtomicBool::new(false);
    assert_eq!(
        scene.render_with(c, l, s, 0, &cancel).unwrap_err(),
        Error::Settings
    );
    cancel.store(true, Ordering::Relaxed);
    assert_eq!(
        scene.render_with(c, l, s, 4, &cancel).unwrap_err(),
        Error::Cancelled
    );
    assert!(scene.render(c, l, s).is_ok());
}

#[test]
fn cancellation_during_long_sample_loop() {
    let (scene, c, l, s) = inputs();
    let cancel = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            cancel.store(true, Ordering::Relaxed)
        });
        let result = scene.render_with(
            c,
            l,
            Settings {
                width: 2,
                height: 1,
                samples: 10_000_000,
                ..s
            },
            2,
            &cancel,
        );
        assert_eq!(result.unwrap_err(), Error::Cancelled);
    });
}

#[test]
fn timing_with_pixel_comparison() {
    let (scene, c, l, s) = inputs();
    let s = Settings {
        width: 320,
        height: 180,
        samples: 16,
        ..s
    };
    let mut previous = None;
    for workers in [1, 4] {
        let start = Instant::now();
        let frame = scene
            .render_with(c, l, s, workers, &AtomicBool::new(false))
            .unwrap();
        println!("requested {workers} threads, elapsed {:?}", start.elapsed());
        if let Some(old) = previous {
            assert_eq!(frame.linear, old)
        }
        previous = Some(frame.linear);
    }
}
