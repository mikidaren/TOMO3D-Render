//! Latitude-longitude sky proposals. See docs/sky-importance.md.
use super::{Sampler, Vec3};
use std::f64::consts::{PI, TAU};

// One pixel only. None keeps fixed mixing, including after a visible proposal.
pub(super) struct Pilot(Option<u8>);

impl Pilot {
    pub(super) fn new(enabled: bool) -> Self {
        Self(enabled.then_some(0))
    }

    pub(super) fn mix(&self) -> bool {
        self.0 != Some(3)
    }

    pub(super) fn visible(&mut self) {
        self.0 = None;
    }

    pub(super) fn blocked(&mut self) {
        if let Some(count) = &mut self.0 {
            *count += 1;
        }
    }
}

pub(super) struct Distribution {
    width: usize,
    height: usize,
    cdf: Vec<f64>,
    edges: Vec<f64>,
}

impl Distribution {
    pub(super) fn new(bytes: &[u8], width: usize) -> Self {
        let height = bytes.len() / (4 * width);
        let mut map = Self { width, height, cdf: vec![], edges: vec![] };
        // Keep the enabled state across frame changes, but spend no RNG on flat skies.
        if height == 0 || bytes.chunks_exact(4).all(|p| p[..3] == bytes[..3]) {
            return map;
        }
        map.edges = (0..=height).map(|j| (PI * j as f64 / height as f64).cos()).collect();
        map.cdf.reserve(width * height);
        let luminance = |x: usize, y: usize| {
            let i: usize = 4 * (y * width + x);
            // Still decodes 8 * (channel / 255)^2. The common scale cancels.
            0.2126 * (bytes[i] as f64).powi(2)
                + 0.7152 * (bytes[i + 1] as f64).powi(2)
                + 0.0722 * (bytes[i + 2] as f64).powi(2)
        };
        let mut total = 0.;
        for y in 0..height {
            let area = map.area(y);
            for x in 0..width {
                // Integrate the bilinear tent over a UV cell. Wrap longitude, clamp latitude.
                let row = |j| luminance((x + width - 1) % width, j)
                    + 6. * luminance(x, j) + luminance((x + 1) % width, j);
                total += area * (row(y.saturating_sub(1)) + 6. * row(y) + row((y + 1).min(height - 1)));
                map.cdf.push(total);
            }
        }
        map
    }

    pub(super) fn active(&self) -> bool {
        !self.cdf.is_empty()
    }

    fn area(&self, row: usize) -> f64 {
        (self.edges[row] - self.edges[row + 1]) * TAU / self.width as f64
    }

    fn density(&self, i: usize) -> f64 {
        let prev = if i == 0 { 0. } else { self.cdf[i - 1] };
        (self.cdf[i] - prev) / self.cdf.last().unwrap() / self.area(i / self.width)
    }

    fn cell(&self, d: Vec3) -> usize {
        let u = 0.5 + (d.y as f64).atan2(d.x as f64) / TAU;
        let radial = (d.x as f64).hypot(d.y as f64);
        let v = radial.atan2(d.z as f64) / PI;
        let x = (u * self.width as f64) as usize % self.width;
        let y = ((v * self.height as f64) as usize).min(self.height - 1);
        y * self.width + x
    }

    fn draw(&self, rng: &mut Sampler) -> (Vec3, usize) {
        let u = rng.next() as f64 + rng.next() as f64 / 16777216.;
        let target = u * self.cdf.last().unwrap();
        let i = self.cdf.partition_point(|&end| end <= target);
        let y = i / self.width;
        let phi = TAU * (((i % self.width) as f64 + rng.next() as f64) / self.width as f64 - 0.5);
        let z = self.edges[y] + (self.edges[y + 1] - self.edges[y]) * rng.next() as f64;
        let r = (1. - z * z).max(0.).sqrt();
        (Vec3::new((r * phi.cos()) as f32, (r * phi.sin()) as f32, z as f32), i)
    }

    #[cfg(test)]
    fn bounce(&self, n: Vec3, rng: &mut Sampler) -> Option<(Vec3, f32)> {
        let from_sky = rng.next() < 0.5;
        self.propose(n, rng, from_sky)
    }

    pub(super) fn propose(&self, n: Vec3, rng: &mut Sampler, from_sky: bool) -> Option<(Vec3, f32)> {
        let (d, i) = if from_sky {
            self.draw(rng)
        } else {
            let d = rng.diffuse(n);
            (d, self.cell(d))
        };
        let cosine = n.dot(d) as f64 / PI;
        if cosine <= 0. {
            return None;
        }
        // One continuation, no additional energy on a miss or a second surface.
        Some((d, (2. * cosine / (cosine + self.density(i))) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Mat4, Still};

    fn patch(i: usize) -> Vec<u8> {
        let mut data = vec![0; 16 * 8 * 4];
        data[4 * i..4 * i + 3].fill(255);
        data
    }

    fn frame(data: Vec<u8>) -> (Still, Vec<f32>) {
        let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
        params.extend([0., 0., 1., 1., 1., 8., 8., 0., 10., 0., 0., 1., 0., 1.]);
        let mut vertices = vec![];
        for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
            vertices.extend([x, y, 1., 0., 0., -1., 0.8, 0.8, 0.8, 1., 0., 0.8]);
        }
        (Still::new(&vertices, data, 16, &params), params)
    }

    #[test]
    fn poles_seams_and_zero_mass() {
        assert!(!Distribution::new(&[0; 4], 1).active());
        let mut rng = Sampler(123);
        for i in [0, 15, 112, 127] {
            let pdf = Distribution::new(&patch(i), 16);
            let area: f64 = (0..8).map(|y| pdf.area(y) * 16.).sum();
            let mass: f64 = (0..128).map(|k| pdf.density(k) * pdf.area(k / 16)).sum();
            assert!((mass - 1.).abs() < 1e-12 && (area - 4. * PI).abs() < 1e-12);
            assert!(pdf.density(i ^ 15) > 0.);
            for _ in 0..1024 {
                let (d, index) = pdf.draw(&mut rng);
                assert!(pdf.density(index) > 0.);
                assert_eq!(index, pdf.cell(d));
            }
        }
    }

    #[test]
    fn backlit_draws_are_zero_not_resampled() {
        let pdf = Distribution::new(&patch(112), 16);
        let mut rng = Sampler(17);
        let mut accepted = 0;
        let mut sum = 0.;
        for _ in 0..8192 {
            if let Some((_, w)) = pdf.bounce(Vec3::Z, &mut rng) {
                accepted += 1;
                sum += w;
            }
        }
        // Integrate a unit secondary surface. Only the cosine proposal contributes.
        assert!((3800..4400).contains(&accepted));
        assert!((sum / 8192. - 1.).abs() < 0.06);
    }

    #[test]
    fn reuse_replace_and_disable() {
        let render = |s: &Still| s.strip(0, 8, 16, false);
        let (mut image, params) = frame(patch(96));
        let original = render(&image);
        image.set_sky_importance(true);
        let changed = render(&image);
        assert_ne!(original, changed);
        image.set_frame(&params, vec![], 16);
        assert_eq!(changed, render(&image));
        for value in [0, 80] {
            let flat = vec![value; 512];
            image.set_frame(&params, flat.clone(), 16);
            assert!(!image.sky_sampling.as_ref().unwrap().active());
            assert_eq!(render(&image), render(&frame(flat).0));
        }
        image.set_frame(&params, patch(96), 16);
        assert_eq!(render(&image), changed);
        image.set_adaptive_sky(true);
        let adaptive = render(&image);
        assert_eq!(adaptive, [image.strip(0, 4, 16, false), image.strip(4, 4, 16, false)].concat());
        image.set_frame(&params, vec![], 16);
        assert!(image.adapt_sky);
        assert_eq!(adaptive, render(&image));
        image.set_adaptive_sky(false);
        assert_eq!(changed, render(&image));
        image.set_sky_importance(false);
        assert_eq!(render(&image), original);
    }

    // Integral of the triangular bilinear basis against sin(2 theta) / width.
    // Rows 2 and 5 are mirror images about the equator.
    fn window_reference() -> f64 {
        let step = PI / 8.;
        8. / 16. * (5. * step).sin() * step.sin().powi(2) / step
    }

    #[test]
    fn window_mean_and_variance() {
        let (image, _) = frame(patch(32));
        let pdf = Distribution::new(&image.sky, 16);
        let reference = window_reference();
        let mut original = 0.;
        for enabled in [false, true] {
            let start = std::time::Instant::now();
            let mut means = vec![];
            for seed in 0..32 {
                let mut rng = Sampler(seed * 7919);
                let mut sum = 0.;
                for _ in 0..4096 {
                    let (d, w) = if enabled {
                        let Some(pair) = pdf.bounce(Vec3::Z, &mut rng) else { continue };
                        pair
                    } else {
                        (rng.diffuse(Vec3::Z), 1.)
                    };
                    assert!((0. ..=2.).contains(&w));
                    sum += (w * image.environment(d).x) as f64;
                }
                means.push(sum / 4096.);
            }
            let mean = means.iter().sum::<f64>() / 32.;
            let variance = means.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 31.;
            eprintln!("sky enabled={enabled} mean={mean} reference={reference} variance={variance} elapsed={:?}", start.elapsed());
            assert!((mean - reference).abs() < 5. * (variance / 32.).sqrt() + 1e-6);
            if enabled {
                assert!(variance < original);
            } else {
                original = variance;
            }
        }
    }

    // Exercise the real integrator: a sky miss and a secondary emitter hit are
    // mutually exclusive contributions. Neither should receive extra direct sky.
    #[test]
    fn mixture_tracks_visible_and_occluded_window_through_still() {
        let (_, params) = frame(patch(80));
        let mut vertices = vec![];
        for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
            vertices.extend([x, y, 1., 0., 0., -1., 0.8, 0.8, 0.8, 1., 0., 1.]);
        }
        // At roughness one both legacy lobes generate cosine directions.
        // Normal incidence selects white reflection 4% and grey diffuse 96%.
        let gain = 0.04 + 0.96 * 0.8;
        let window = window_reference();
        for scenario in ["open", "blocked", "edge"] {
            let mut vertices = vertices.clone();
            let blocked = scenario != "open";
            if blocked {
                // Covers the negative-X half-plane to radius >= 512/sqrt(2).
                // The whole bilinear window lies behind this black metal emitter.
                for (x, y) in [(0., -512.), (0., 512.), (-512., 0.)] {
                    // Rotate the half-plane boundary through the window centre for 50% coverage.
                    let (x, y) = if scenario == "edge" {
                        let (s, c) = (std::f32::consts::PI * 9. / 16.).sin_cos();
                        (c * x - s * y, s * x + c * y)
                    } else {
                        (x, y)
                    };
                    vertices.extend([x, y, -1., 0., 0., 1., 0., 0., 0., 1., 1., 1.]);
                }
            }
            let mut image = Still::new(&vertices, patch(80), 16, &params);
            image.sun_color = Vec3::ZERO;
            if blocked {
                image.emission(vec![0., 0., 0., 1., 1., 1.]);
            }
            let reference = gain * match scenario {
                "blocked" => 0.5,
                "edge" => 0.5 + 0.5 * window,
                _ => window,
            };
            // Missing cosine tail <= 4 / (4 + 512^2 / 2) at distance two.
            let truncation = if blocked { 0.000031 } else { 0. };
            let mut baseline = 0.;
            for (enabled, adapt) in [(false, false), (true, false), (true, true)] {
                image.set_sky_importance(enabled);
                image.set_adaptive_sky(adapt);
                let mut switched = 0;
                let start = std::time::Instant::now();
                let mut means = [0_f64; 32];
                for (seed, mean) in means.iter_mut().enumerate() {
                    let mut rng = Sampler(seed as u32 * 7919);
                    let mut pilot = Pilot::new(image.adapt_sky);
                    for _ in 0..4096 {
                        let (rgb, _) = image.sample_path(Vec3::ZERO, Vec3::Z, &mut rng, &mut pilot);
                        assert!(rgb.is_finite() && rgb.min_element() >= 0.);
                        *mean += rgb.x as f64 / 4096.;
                    }
                    if !pilot.mix() { switched += 1; }
                }
                let mean = means.iter().sum::<f64>() / 32.;
                let variance = means.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 31.;
                eprintln!("path scenario={scenario} enabled={enabled} adapt={adapt} switched={switched} mean={mean} target={reference} variance={variance} elapsed={:?}", start.elapsed());
                assert!((mean - reference).abs() < 5. * (variance / 32.).sqrt() + truncation + 1e-6);
                if adapt && scenario == "open" { assert_eq!(switched, 0); }
                if adapt && scenario == "blocked" { assert_eq!(switched, 32); }
                if !enabled {
                    baseline = variance;
                } else if !blocked {
                    assert!(variance < baseline);
                }
            }
        }
    }
}
