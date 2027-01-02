// Modified 2027-01-02 from TOMO3D d3e05ed, AGPL-3.0-only. See docs/frame-history.md.
// Layer, three UV pairs, S/T wrap, cutoff, three vertex opacity factors.
const TILE_STRIDE: usize = 13;
const FINISH_SIDE: usize = 512;
const FINISH_BYTES: usize = FINISH_SIDE * FINISH_SIDE * 4;
#[cfg(any(test, target_arch = "wasm32"))]
mod field;
#[cfg(any(test, target_arch = "wasm32"))]
mod emission;
#[cfg(any(test, target_arch = "wasm32"))]
mod packed_stream;
#[cfg(any(test, target_arch = "wasm32"))]
mod glass;
#[cfg(any(test, target_arch = "wasm32"))]
const SHADER: &str = include_str!("scene.wgsl");
#[cfg(target_arch = "wasm32")]
mod gpu;
#[test]
fn validate_shader() {
    let module = naga::front::wgsl::parse_str(SHADER).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

// Cosine-weighted sky irradiance. RGB is stored as sqrt(radiance / 8).
// Integrate only the incident hemisphere, including equirectangular solid angle.
#[cfg(any(test, target_arch = "wasm32"))]
fn skylight(width: usize, height: usize, data: &[u8]) -> [f32; 4] {
    if height == 1 {
        return [0.52, 0.62, 0.74, 1.];
    }
    let mut sum = [0f64; 3];
    let mut total = 0.;
    for y in (0..height / 2).step_by(4) {
        let angle = std::f64::consts::PI * (y as f64 + 0.5) / height as f64;
        let weight = angle.sin() * angle.cos();
        for x in (0..width).step_by(4) {
            let offset = 4 * (y * width + x);
            for c in 0..3 {
                sum[c] += weight * 8. * (f64::from(data[offset + c]) / 255.).powi(2);
            }
            total += weight;
        }
    }
    let rgb = sum.map(|v| (v / total) as f32);
    [rgb[0], rgb[1], rgb[2], 1.]
}
#[test]
fn ground_does_not_light_the_roof() {
    let mut pixels = [255; 8 * 8 * 4];
    pixels[..8 * 4 * 4].fill(0);
    assert_eq!(skylight(8, 8, &pixels), [0., 0., 0., 1.]);
    pixels.fill(255);
    assert_eq!(skylight(8, 8, &pixels), [8., 8., 8., 1.]);
}
mod instances;
pub mod trace;

// wgpu-hal 24 GLES infers cube textures for square arrays in multiples of
// six and plain 2D for one layer. Pad storage only, preserving all UV slots.
#[cfg(any(test, target_arch = "wasm32"))]
fn finish_capacity(count: u32) -> u32 {
    let layers = count.max(2);
    layers + u32::from(layers % 6 == 0)
}

#[test]
fn square_finish_storage_stays_a_2d_array() {
    for count in [0, 1, 2, 5, 6, 7, 12, 13, 18, 24, 255, 256] {
        let depth = finish_capacity(count);
        assert!(depth >= count && depth >= 2);
        assert_ne!(depth % 6, 0);
        assert!(depth <= (count + 1).max(2));
    }
}

// Only committed images can contribute to the running mean. A caller that
// explicitly starts at weight 1 keeps its own sampling schedule.
#[cfg(any(test, target_arch = "wasm32"))]
mod accumulation {
    use std::cell::Cell;

    #[derive(Clone, Copy, PartialEq)]
    pub(super) struct Look {
        pub exposure_and_sun: [f32; 5],
        pub style: u8,
        pub metres: f32,
    }

    #[derive(Clone, Copy, Default)]
    pub(super) enum Sequence {
        #[default]
        Empty,
        Caller(Look),
        Restarted(Look, u32),
    }

    #[derive(Default)]
    pub(super) struct History(Cell<Sequence>);

    impl History {
        pub fn invalidate(&self) {
            self.0.set(Sequence::Empty);
        }

        pub fn plan(&self, look: Look, moving: bool, requested: f32) -> (f32, Sequence) {
            if moving {
                return (1., Sequence::Empty);
            }
            if requested == 1. {
                return (1., Sequence::Caller(look));
            }
            match self.0.get() {
                Sequence::Caller(prev) if prev == look => (requested, Sequence::Caller(look)),
                Sequence::Restarted(prev, n) if prev == look => {
                    let next = n.saturating_add(1);
                    (1. / next as f32, Sequence::Restarted(look, next))
                }
                _ => (1., Sequence::Restarted(look, 1)),
            }
        }

        pub fn presented(&self, next: Sequence) {
            self.0.set(next);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const LOOK: Look = Look {
            exposure_and_sun: [1., 0., 0., 1., 1.],
            style: 0,
            metres: 1.,
        };

        fn draw(history: &History, moving: bool, requested: f32) -> f32 {
            let (weight, next) = history.plan(LOOK, moving, requested);
            history.presented(next);
            weight
        }

        #[test]
        fn stationary_sequence_keeps_caller_weights_and_explicit_restart() {
            let h = History::default();
            for i in 1..=16 {
                let input = 1. / i as f32;
                assert_eq!(draw(&h, false, input), input);
            }
            assert_eq!(draw(&h, false, 0.37), 0.37);
            h.invalidate();
            assert_eq!(draw(&h, false, 0.2), 1.);
            assert_eq!(draw(&h, false, 1.), 1.);
            assert_eq!(draw(&h, false, 0.37), 0.37);
        }

        #[test]
        fn only_presented_samples_advance_the_mean() {
            let h = History::default();
            assert_eq!(draw(&h, false, 0.25), 1.);
            let (failed, _) = h.plan(LOOK, false, 0.2);
            assert_eq!(failed, 0.5);
            assert_eq!(draw(&h, false, 1. / 6.), 0.5);
            for changed in [
                Look { metres: 0.001, ..LOOK },
                Look { style: 2, ..LOOK },
                Look { exposure_and_sun: [2., 0., 0., 1., 1.], ..LOOK },
                Look { exposure_and_sun: [1., 1., 0., 0., 1.], ..LOOK },
            ] {
                assert_eq!(h.plan(changed, false, 0.1).0, 1.);
            }
        }

        #[test]
        fn motion_resize_and_disocclusion_do_not_retain_old_colour() {
            // Two-colour analytic control for the shader's alpha blend,
            // 8x8, 16 samples at the new view after three old red samples.
            for event in ["motion", "resize", "patch"] {
                let mut h = History::default();
                for i in 1..=3 {
                    draw(&h, false, 1. / i as f32);
                }
                match event {
                    "motion" => {
                        assert_eq!(draw(&h, true, 0.25), 1.);
                        assert_eq!(draw(&h, true, 0.2), 1.);
                    }
                    "resize" => h = History::default(),
                    _ => h.invalidate(),
                }
                let mut old_error = [1_f32; 64];
                let mut new_error = [1_f32; 64];
                for i in 1..=16 {
                    let requested = 1. / (3 + i) as f32;
                    let weight = draw(&h, false, requested);
                    assert_eq!(weight, 1. / i as f32);
                    for (old, new) in old_error.iter_mut().zip(&mut new_error) {
                        *old *= 1. - requested;
                        *new *= 1. - weight;
                    }
                    if i == 1 { assert_eq!(old_error[0], 0.75); }
                    assert_eq!(new_error, [0.; 64]);
                }
                eprintln!("history {event} old_error={} new_error={}", old_error[0], new_error[0]);
                assert!((old_error[0] - 3. / 19.).abs() < 1e-6);
            }
        }
    }
}
