//! Opaque single scattering. Method and units in docs/direct-light.md.
use super::{fresnel, Vec3};

/// Return pi * BRDF * NoL to keep Still's diffuse-white intensity convention.
pub(super) fn response(n: Vec3, v: Vec3, l: Vec3, base: Vec3, rough: f32, metal: f32) -> Vec3 {
    let nv = n.dot(v).clamp(0., 1.);
    let nl = n.dot(l).clamp(0., 1.);
    if nv == 0. || nl == 0. {
        return Vec3::ZERO;
    }
    let h = (v + l).normalize_or_zero();
    let nh2 = n.dot(h).clamp(0., 1.).powi(2);
    let a2 = rough.clamp(0.08, 1.).powi(4);
    // Avoid cancellation at the peak. Fold NoL into correlated Smith visibility.
    let distribution = a2 / (1. - nh2 + nh2 * a2).powi(2);
    let projected = |x: f32| (a2 + (1. - a2) * x * x).sqrt();
    let visibility = 0.5 * nl / (nl * projected(nv) + nv * projected(nl));
    let m = metal.clamp(0., 1.);
    let f0 = Vec3::splat(0.04).lerp(base, m);
    let f = f0.lerp(Vec3::ONE, (1. - v.dot(h).clamp(0., 1.)).powi(5));
    // Light crosses the dielectric boundary twice. No multiple-scatter gain.
    let diffuse = base * ((1. - m) * (1. - fresnel(nv)) * (1. - fresnel(nl)));
    diffuse * nl + f * (distribution * visibility)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Mat4, Sampler, Still};

    fn direction(z: f32) -> Vec3 {
        Vec3::new((1. - z * z).sqrt(), 0., z)
    }

    #[test]
    fn peak_reciprocity_and_horizon() {
        let n = Vec3::Z;
        let v = direction(0.1);
        for rough in [0.08_f32, 0.25, 0.5, 1.] {
            let eval = |v, l| response(n, v, l, Vec3::ONE, rough, 1.);
            let expected = 0.25 / rough.powi(4);
            assert!((eval(n, n).x / expected - 1.).abs() < 1e-5);
            assert_eq!(eval(v, -n), Vec3::ZERO);
            assert_eq!(eval(Vec3::X, n), Vec3::ZERO);
            assert!(eval(v, n).distance(eval(n, v) / v.z) < 1e-5);
            let near = direction(1e-6);
            assert!(eval(near, Vec3::new(-near.x, 0., near.z)).is_finite());
        }
    }

    #[test]
    fn white_furnace_midpoint_quadrature() {
        // Integrate in cos(theta) and azimuth. Sharp peaks are checked analytically above.
        const N: usize = 256;
        for rough in [0.5, 1.] {
            for metal in [0., 1.] {
                for nv in [0.1, 0.5, 1.] {
                    let mut sum = 0_f64;
                    for i in 0..N {
                        let l = direction((i as f32 + 0.5) / N as f32);
                        for j in 0..N {
                            let phi = std::f32::consts::TAU * (j as f32 + 0.5) / N as f32;
                            let wi = Vec3::new(l.x * phi.cos(), l.x * phi.sin(), l.z);
                            let c = response(Vec3::Z, direction(nv), wi, Vec3::ONE, rough, metal);
                            assert!(c.is_finite() && c.min_element() >= 0.);
                            sum += c.x as f64;
                        }
                    }
                    let energy = sum * 2. / (N * N) as f64;
                    eprintln!("furnace r={rough} m={metal} nv={nv} energy={energy}");
                    assert!(energy > 0. && energy <= 1.);
                    if metal == 1. && rough == 1. && nv == 1. {
                        assert!((energy - (1. - std::f64::consts::LN_2)).abs() < 1e-5);
                    }
                }
            }
        }
    }

    #[test]
    fn frame_rollback() {
        let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
        params.extend([0., 0., -1., 1., 1., 8., 8., 0., 10., 0., 0., 1., 0., 1.]);
        let mut vertices = vec![];
        for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
            vertices.extend([x, y, 1., 0., 0., -1., 0.6, 0.7, 0.8, 1., 0., 0.5]);
        }
        let mut image = Still::new(&vertices, vec![0, 0, 0, 255], 1, &params);
        let frame = |s: &Still| s.strip(0, 8, 16, false);
        let legacy = frame(&image);
        image.set_unified_direct(true);
        image.set_frame(&params, vec![], 1);
        let candidate = frame(&image);
        let changed = legacy.iter().zip(&candidate).filter(|(a, b)| a != b).count();
        eprintln!("direct changed bytes {changed}/{}", legacy.len());
        assert!(changed > 0);
        image.set_unified_direct(false);
        assert_eq!(frame(&image), legacy);
        if !cfg!(debug_assertions) {
            for enabled in [false, true, true, false] {
                image.set_unified_direct(enabled);
                let start = std::time::Instant::now();
                for _ in 0..64 {
                    std::hint::black_box(frame(&image));
                }
                eprintln!("direct enabled={enabled} 64 frames {:?}", start.elapsed());
            }
        }

    }

    #[test]
    fn equal_incident_across_angles_and_materials() {
        for nv in [1., 0.1] {
            let d = direction(nv);
            let p = Vec3::Z - d;
            let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
            params.extend([d.x, 0., -d.z, 1., 1., 8., 8., 0., 10., 0., 0., 1., 0., 1.]);
            for rough in [0.08, 0.25, 0.5, 1.] {
                for metal in [0., 1.] {
                    let mut vertices = vec![];
                    for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
                        vertices.extend([x, y, 1., 0., 0., -1., 0.6, 0.7, 0.8, 1., metal, rough]);
                    }
                    let mut image = Still::new(&vertices, vec![0, 0, 0, 255], 1, &params);
                    let l = (image.sun + Sampler(37).disk(image.sun) * 0.00465).normalize();
                    let sample = |s: &Still| s.sample(p, d, &mut Sampler(37)).0;
                    image.set_unified_direct(true);
                    image.sun_color = Vec3::ONE;
                    let sun = sample(&image);
                    image.sun_color = Vec3::ZERO;
                    let dark = sample(&image);
                    image.set_fixtures(&[l.x, l.y, 1. + l.z, 1., 0., 0., 1., 0.,
                                         1., 1., 1., 0., 0., 0., 0., 0.]);
                    let fixture = sample(&image);
                    assert!((sun - dark).min_element() > 0.);
                    // Unit-vector re-normalization can move a sharp GGX peak by an ulp in NoH.
                    let error = fixture.distance(sun) / (sun - dark).length();
                    eprintln!("nv={nv} rough={rough} metal={metal} relative={error}");
                    assert!(error < 0.01);
                }
            }
        }
    }
}
