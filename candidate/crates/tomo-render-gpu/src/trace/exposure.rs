//! Relative photographic exposure for Still. See docs/photographic-exposure.md.
use super::Still;

#[derive(Clone, Copy)]
pub(super) struct Photographic {
    pub(super) ev100: f32,
    gain: f32,
}

impl Photographic {
    pub(super) fn new(f_number: f32, seconds: f32, iso: f32) -> Option<Self> {
        if ![f_number, seconds, iso].iter().all(|&x| x.is_finite() && x > 0.) {
            return None;
        }
        // Compute the ratio once, outside the pixel loop. The absolute camera
        // calibration constant cancels against the EV13 reference exposure.
        let ratio = (f_number as f64).powi(2) * 100. / (seconds as f64 * iso as f64);
        let gain = (8192. / ratio) as f32;
        // Reserve room for Still's decoded sky peak (8) in the legacy film
        // curve, whose largest quadratic coefficient is 2.51.
        if !gain.is_normal() || gain > (f32::MAX / 4.).sqrt() / 8. {
            return None;
        }
        Some(Self { ev100: ratio.log2() as f32, gain })
    }
}

impl Still {
    pub(super) fn exposure_gain(&self) -> f32 {
        self.photographic.map_or(self.exposure, |x| x.gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Mat4, Vec3};

    fn chart(gain: f32) -> (Still, Vec<f32>) {
        let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
        params.extend([0., 0., 1., gain, 1., 8., 8., 0., 10., 0., 0., 1., 0., 1.]);
        let mut vertices = vec![];
        for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
            vertices.extend([x, y, 1., 0., 0., -1., 0., 0., 0., 1., 0., 1.]);
        }
        let mut image = Still::new(&vertices, vec![0, 0, 0, 255], 1, &params);
        // Independent channel probes for shadow, middle grey and HDR highlight.
        image.emission(vec![0.01, 0.18, 4.]);
        (image, params)
    }

    fn linear(s: &Still) -> Vec3 {
        s.pixel(4, 4, 16, &|| false).unwrap().radiance
    }

    #[test]
    fn stops_are_applied_once_before_display() {
        let (mut s, _) = chart(0.25);
        assert_eq!(s.photographic_ev100(), None);
        let chart_rgb = Vec3::new(0.01, 0.18, 4.);
        assert!(linear(&s).distance(chart_rgb * 0.25) < 1e-6);
        for (f, t, iso, ev, gain) in [
            (8., 1. / 128., 100., 13., 1.),
            (8., 1. / 256., 200., 13., 1.),
            (8., 1. / 64., 100., 12., 2.),
            (8., 1. / 128., 200., 12., 2.),
            (16., 1. / 128., 100., 15., 0.25),
        ] {
            assert!(s.set_photographic_exposure(f, t, iso));
            assert_eq!(s.photographic_ev100(), Some(ev));
            assert_eq!(s.aperture, 0.);
            let rgb = linear(&s);
            eprintln!("photo ev={ev} gain={gain} rgb={rgb:?}");
            assert!(rgb.distance(chart_rgb * gain) < 1e-6);
            assert_eq!(s.strip(0, 8, 16, false), chart(gain).0.strip(0, 8, 16, false));
        }
    }

    #[test]
    fn failed_edits_keep_the_previous_exposure() {
        let (mut s, _) = chart(1.);
        assert!(s.set_photographic_exposure(8., 1. / 128., 200.));
        for x in [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!s.set_photographic_exposure(x, 1., 100.));
            assert!(!s.set_photographic_exposure(8., x, 100.));
            assert!(!s.set_photographic_exposure(8., 1., x));
        }
        assert!(!s.set_photographic_exposure(1e-9, 1., 100.));
        assert!(!s.set_photographic_exposure(f32::MAX, 1., 100.));
        assert!(!s.set_photographic_exposure(f32::MIN_POSITIVE, 1., 100.));
        assert_eq!(s.photographic_ev100(), Some(12.));
        assert_eq!(s.exposure_gain(), 2.);
    }

    #[test]
    fn frame_reuse_haze_and_byte_rollback() {
        let (mut image, mut params) = chart(1.);
        let render = |s: &Still| s.strip(0, 8, 16, false);
        let original = render(&image);
        assert!(image.set_photographic_exposure(16., 1. / 128., 100.));
        let adjusted = render(&image);
        let changed = original.iter().zip(&adjusted).filter(|(a, b)| a != b).count();
        eprintln!("photo changed={changed}/{}", original.len());
        assert!(changed > 0);
        image.clear_photographic_exposure();
        assert_eq!(render(&image), original);

        assert!(image.set_photographic_exposure(16., 1. / 128., 100.));
        params[19] = 0.5;
        image.set_frame(&params, vec![], 1);
        assert_eq!(render(&image), adjusted);
        let haze = [1., 1., 1., 0., 1., 1., 100., 1.];
        image.grade(&haze);
        let (mut control, _) = chart(0.25);
        control.grade(&haze);
        assert_ne!(render(&image), adjusted);
        assert_eq!(render(&image), render(&control));
        image.clear_photographic_exposure();
        assert_eq!(image.exposure_gain(), 0.5);
        let (mut latest, _) = chart(0.5);
        latest.grade(&haze);
        assert_eq!(render(&image), render(&latest));
        if !cfg!(debug_assertions) {
            for enabled in [false, true, true, false] {
                if enabled {
                    assert!(image.set_photographic_exposure(8., 1. / 256., 100.));
                } else {
                    image.clear_photographic_exposure();
                }
                let start = std::time::Instant::now();
                for _ in 0..64 {
                    std::hint::black_box(render(&image));
                }
                eprintln!("photo enabled={enabled} 64 frames {:?}", start.elapsed());
            }
        }
    }

    #[test]
    fn srgb_transfer_inverts_the_existing_finish_decoder() {
        use super::super::{finish, srgb};
        for (v, expected) in [
            (0., 0.), (0.0031308, 0.040449936), (0.0032, 0.041323359),
            (0.18, 0.46135613), (1., 1.),
        ] {
            assert!((srgb(v) - expected).abs() < 1e-6);
        }
        let mut layer = vec![0; crate::FINISH_BYTES];
        let center = 0.5 / crate::FINISH_SIDE as f32;
        for byte in 0..=255_u8 {
            layer[0] = byte;
            let linear = finish::sample(&layer, center, center).x;
            assert_eq!((srgb(linear) * 255.).round() as u8, byte);
        }
    }

    #[test]
    fn haze_is_mixed_before_film_and_encoded_only_once() {
        let (mut image, params) = chart(1.);
        let render = |s: &Still| s.strip(0, 8, 16, false);
        for (f, expected) in [
            (8., [[12_u8, 141, 252], [186, 202, 248], [219, 222, 226]]),
            (16., [[2, 54, 232], [90, 109, 214], [137, 143, 151]]),
        ] {
            assert!(image.set_photographic_exposure(f, 1. / 128., 100.));
            for (index, density) in [0., std::f32::consts::LN_2, 100.].into_iter().enumerate() {
                let grade = [1., 1., 1., 0., 1., 1., density, 1.];
                image.grade(&grade);
                let before = linear(&image);
                let old = render(&image);
                image.set_linear_haze_srgb(true);
                image.set_frame(&params, vec![], 1);
                image.grade(&grade);
                assert_eq!(linear(&image), before);
                let output = render(&image);
                eprintln!("display f={f} density={density} old={:?} srgb={:?}", &old[..4], &output[..4]);
                for (pixel, previous) in output.chunks_exact(4).zip(old.chunks_exact(4)) {
                    assert_eq!(pixel[..3], expected[index]);
                    assert_eq!(pixel[3], previous[3]);
                }
                for filter in [false, true] {
                    let split = [image.strip(0, 3, 16, filter), image.strip(3, 5, 16, filter)];
                    assert_eq!(image.strip(0, 8, 16, filter), split.concat());
                }
                image.set_linear_haze_srgb(false);
                assert_eq!(render(&image), old);
            }
        }
        if !cfg!(debug_assertions) {
            image.grade(&[1., 1., 1., 0., 1., 1., std::f32::consts::LN_2, 1.]);
            for enabled in [false, true, true, false] {
                image.set_linear_haze_srgb(enabled);
                let start = std::time::Instant::now();
                for _ in 0..64 {
                    std::hint::black_box(render(&image));
                }
                eprintln!("display enabled={enabled} 64 frames {:?}", start.elapsed());
            }
        }
    }
}
