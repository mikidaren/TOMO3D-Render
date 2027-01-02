// Modified 2027-01-02 from TOMO3D d3e05ed, AGPL-3.0-only. See docs/closed-glass.md.
//! Still-only CPU path integrator. The browser runs a snapshot on a worker.
//! Each strip is deterministic, including the reconstruction filter's halo.
mod bvh;
mod bevel;
mod detail;
mod direct;
pub(crate) mod finish;
use finish::Masks;
mod fixtures;
mod linework;
mod passes;
mod science;
mod sky;
mod exposure;
#[cfg(not(target_arch = "wasm32"))]
pub mod parallel;
#[cfg(not(target_arch = "wasm32"))]
pub mod science_packet;
use super::FINISH_BYTES;
use bvh::Scene;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{PI, TAU};
use wasm_bindgen::prelude::*;

struct Sampler(u32);
impl Sampler {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(747796405).wrapping_add(2891336453);
        let word = ((self.0 >> ((self.0 >> 28) + 4)) ^ self.0).wrapping_mul(277803737);
        (((word >> 22) ^ word) >> 8) as f32 / 16777216.
    }
    fn disk(&mut self, n: Vec3) -> Vec3 {
        let (t, b) = n.any_orthonormal_pair();
        let (s, c) = ((TAU * self.next()) as f64).sin_cos();
        let (s, c) = (s as f32, c as f32);
        (s * t + c * b) * self.next().sqrt()
    }
    fn diffuse(&mut self, n: Vec3) -> Vec3 {
        let xy = self.disk(n);
        xy + n * (1. - xy.length_squared()).max(0.).sqrt()
    }
}
fn fresnel(cos: f32) -> f32 {
    0.04 + 0.96 * (1. - cos).powi(5)
}
const GLASS_IOR: f32 = 1.5;

// Mean power reflectance for unpolarized light at a smooth air/glass interface.
// Both cosines refer to the same ray pair regardless of travel direction.
fn glass_reflectance(air: f32, glass: f32) -> f32 {
    let s = (air - GLASS_IOR * glass) / (air + GLASS_IOR * glass);
    let p = (GLASS_IOR * air - glass) / (GLASS_IOR * air + glass);
    0.5 * (s * s + p * p)
}
fn refract(d: Vec3, n: Vec3, entering: bool) -> Option<Vec3> {
    let eta = if entering { 1. / GLASS_IOR } else { GLASS_IOR };
    // glam returns zero under total internal reflection. Keep Still's Option contract.
    let ray = d.refract(n, eta);
    (ray != Vec3::ZERO).then_some(ray)
}
fn sunlight(sun: Vec3) -> Vec3 {
    let day = ((sun.z - 0.06) / 0.61).clamp(0., 1.);
    Vec3::new(1.48, 0.73, 0.34).lerp(Vec3::new(1.32, 1.25, 1.16), day)
}
fn display_linear(x: Vec3, settings: &[f32; 8], highlights: f32) -> Vec3 {
    let x = x * Vec3::from_slice(settings);
    let excess = (x - 0.5).max(Vec3::ZERO);
    let x = x.min(Vec3::splat(0.5)) + excess / (1. + highlights * excess);
    let film = x * (2.51 * x + Vec3::splat(0.03))
        / (x * (2.43 * x + Vec3::splat(0.59)) + Vec3::splat(0.14));
    let y = film.clamp(Vec3::ZERO, Vec3::ONE);
    let luma = y.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let color = Vec3::splat(luma).lerp(y, settings[5]);
    ((color - 0.18) * settings[4] + 0.18).clamp(Vec3::ZERO, Vec3::ONE)
}

fn srgb(v: f32) -> f32 {
    if v <= 0.0031308 {
        12.92 * v
    } else {
        (1.055 * (v as f64).powf(1. / 2.4) - 0.055) as f32
    }
}

fn encode(x: Vec3, settings: &[f32; 8], highlights: f32) -> Vec3 {
    // Retain legacy gamma and quantization order unless explicitly opted in.
    display_linear(x, settings, highlights).map(|v| (v as f64).powf(1. / 2.2) as f32)
}
struct Pixel {
    alpha: f32,
    radiance: Vec3,
    normal: Vec3,
    albedo: Vec3,
    emission: Vec3,
    depth: f32,
    sun: f32,
}
const HALO: usize = 5;
const MAX_EVENTS: usize = 12;
#[wasm_bindgen]
pub struct Still {
    region: [usize; 4],
    atmosphere: [f32; 8],
    highlights: f32,
    scene: Scene,
    detail: detail::Detail,
    atlas: Vec<u8>,
    asset_base: usize,
    tiles: Vec<f32>,
    emitters: Vec<f32>,
    sky: Vec<u8>,
    stride: usize,
    sky_height: usize,
    adapt_sky: bool,
    sky_sampling: Option<sky::Distribution>,
    width: usize,
    height: usize,
    inverse: Mat4,
    forward: Vec3,
    sun: Vec3,
    sun_color: Vec3,
    fixtures: Vec<fixtures::Light>,
    exposure: f32,
    photographic: Option<exposure::Photographic>,
    linear_haze_srgb: bool,
    visible: bool,
    transparent: bool,
    style: u8,
    metres: f32,
    glass_sigma: Option<Vec3>,
    unified_direct: bool,
    aperture: f32,
    focus: f32,
}
impl Still {
    fn environment(&self, d: Vec3) -> Vec3 {
        // Keep HDRI sample coordinates stable across native and WASM math implementations.
        let longitude = (d.y as f64).atan2(d.x as f64) as f32;
        let latitude = (d.z.clamp(-1., 1.) as f64).asin() as f32;
        let u = (0.5 + longitude / TAU) * self.stride as f32 - 0.5;
        let v = ((0.5 - latitude / PI) * self.sky_height as f32 - 0.5).max(0.);
        let x = (u.floor() as isize).rem_euclid(self.stride as isize) as usize;
        let y = v as usize;
        let texel = |i: usize, j: usize| {
            let idx = 4 * (j.min(self.sky_height - 1) * self.stride + i % self.stride);
            let c = Vec3::new(
                self.sky[idx] as f32,
                self.sky[idx + 1] as f32,
                self.sky[idx + 2] as f32,
            ) / 255.;
            8. * c * c
        };
        let line = |j| texel(x, j).lerp(texel(x + 1, j), u - u.floor());
        line(y).lerp(line(y + 1), v.fract())
    }
    fn sun_visibility(&self, p: Vec3, d: Vec3) -> Vec3 {
        self.visibility(p, d, f32::INFINITY)
    }
    fn visibility(&self, mut p: Vec3, d: Vec3, mut distance: f32) -> Vec3 {
        let mut weight = Vec3::ONE;
        let mut entered = None;
        let mut bias = self.scene.epsilon;
        // The final query tests escape only. Never transmit a 13th interface.
        for event in 0..=MAX_EVENTS {
            let Some(hit) = self.cast_from(p, d, bias) else {
                return weight;
            };
            if hit.distance >= distance {
                return weight;
            }
            if event == MAX_EVENTS || hit.face.alpha >= 0.999 {
                return Vec3::ZERO;
            }
            if let Some(sigma) = self.glass_sigma {
                // Straight shadow connections approximate parallel panes.
                // Measure from the actual interface, excluding the origin bias.
                let point = p + hit.distance * d;
                let cosine = hit.normal.dot(d).abs().min(1.);
                let internal_cos = (1. - (1. - cosine * cosine) / (GLASS_IOR * GLASS_IOR)).sqrt();
                weight *= 1. - glass_reflectance(cosine, internal_cos);
                if hit.entering {
                    entered = Some((point, cosine / internal_cos));
                } else if let Some((start, ratio)) = entered.take() {
                    weight *= (-sigma * (point.distance(start) * ratio * self.metres.abs())).exp();
                }
            } else {
                weight *= transmission(hit.face);
            }
            bias = self.interface_bias();
            let step = hit.distance + bias;
            distance -= step;
            p += d * step;
        }
        Vec3::ZERO
    }
    fn cast(&self, p: Vec3, d: Vec3) -> Option<bvh::Hit<'_>> {
        self.cast_from(p, d, self.scene.epsilon)
    }
    // A distant object can push the scene bias above a pane's thickness.
    // Limit only rays leaving physical glass to 0.1 mm, including BVH t_min.
    fn interface_bias(&self) -> f32 {
        if self.glass_sigma.is_some() && self.metres.is_finite() && self.metres != 0. {
            self.scene.epsilon.min(0.0001 / self.metres.abs())
        } else {
            self.scene.epsilon
        }
    }
    fn cast_from(&self, p: Vec3, d: Vec3, bias: f32) -> Option<bvh::Hit<'_>> {
        self.scene.cast_with_bias(p, d, Masks {
            tiles: &self.tiles,
            finishes: &self.atlas[..self.asset_base * FINISH_BYTES],
            maps: &self.atlas[self.asset_base * FINISH_BYTES..],
        }, bias)
    }
    fn model_tint(&self, pos: Vec3) -> Vec3 {
        let p = pos * self.metres;
        match self.style {
            2 => {
                let phase = 33. * p.z + 9. * p.y + 1.7 * (2. * p.x + p.y).sin();
                Vec3::new(0.78, 0.53, 0.29) * (0.94 + 0.06 * phase.sin())
            }
            3 => {
                let grain = (42. * p.x + 17. * p.y).sin() * (31. * p.z - 28. * p.y).sin();
                Vec3::new(0.59, 0.57, 0.53) * (1. + 0.035 * grain)
            }
            _ => Vec3::splat(0.76),
        }
    }
    fn albedo(&self, hit: &bvh::Hit<'_>) -> Vec3 {
        let f = hit.face;
        if self.style != 0 && f.alpha >= 0.999 { return self.model_tint(Vec3::ZERO); }
        let base = f.base + f.color_delta[0] * hit.weights.y + f.color_delta[1] * hit.weights.z;
        if self.tiles.is_empty() {
            return base;
        }
        let tile = &self.tiles[f.index * crate::TILE_STRIDE..];
        if tile[0] == 0. {
            return base;
        }
        let u = hit.weights.dot(Vec3::new(tile[1], tile[3], tile[5]));
        let v = hit.weights.dot(Vec3::new(tile[2], tile[4], tile[6]));
        let (slot, u, v) = if tile[0] < 0. {
            (self.asset_base + (-tile[0]) as usize - 1, finish::uv_wrap(u, tile[7]), finish::uv_wrap(v, tile[8]))
        } else {
            (tile[0] as usize - 1, u, -v)
        };
        base * finish::sample(&self.atlas[slot * FINISH_BYTES..], u, v)
    }
    fn emitted(&self, triangle: usize) -> Vec3 {
        if self.style != 0 || self.emitters.is_empty() {
            Vec3::ZERO
        } else {
            Vec3::from_slice(&self.emitters[triangle * 3..])
        }
    }
    #[cfg(test)]
    fn trace(&self, p: Vec3, d: Vec3, rng: &mut Sampler) -> Vec3 {
        self.sample(p, d, rng).0
    }
    #[cfg(test)]
    fn sample(&self, p: Vec3, d: Vec3, rng: &mut Sampler) -> (Vec3, f32) {
        self.sample_path(p, d, rng, &mut sky::Pilot::new(false))
    }

    fn sample_path(&self, mut p: Vec3, mut d: Vec3, rng: &mut Sampler, pilot: &mut sky::Pilot) -> (Vec3, f32) {
        let mut observe = false;
        // Only uninterrupted transmission can reveal a replacement backdrop.
        let mut backdrop = if self.transparent { 1. } else { 0. };
        let mut throughput = Vec3::ONE;
        let mut light = Vec3::ZERO;
        let mut glass_start: Option<Vec3> = None;
        let mut diffuse_bounces = 0;
        let mut bias = self.scene.epsilon;
        for depth in 0..=MAX_EVENTS {
            let Some(hit) = self.cast_from(p, d, bias) else {
                if observe { pilot.visible(); }
                let sky = if depth == 0 && !self.visible {
                    Vec3::new(0.68, 0.74, 0.82)
                } else {
                    self.environment(d)
                };
                if backdrop > 0. {
                    let alpha = 1. - backdrop;
                    return (light + alpha * throughput * sky, alpha);
                }
                light += throughput * sky;
                break;
            };
            if observe {
                // A transparent interface does not prove the sky is blocked.
                if hit.face.alpha < 0.999 { pilot.visible(); } else { pilot.blocked(); }
                observe = false;
            }
            // A miss after the last event still contributes environment light.
            if depth == MAX_EVENTS {
                break;
            }
            let f = hit.face;
            if let (Some(sigma), Some(start)) = (self.glass_sigma, glass_start) {
                let point = p + hit.distance * d;
                throughput *= (-sigma * (point.distance(start) * self.metres.abs())).exp();
                glass_start = Some(point);
            }
            light += throughput * self.emitted(f.index);
            let (n, surface_rough, metal) = if self.style != 0 {
                (hit.normal, 0.84, 0.)
            } else {
                let (normal, rough, metal) = self.detail.shade(&hit, &self.tiles);
                (self.rounded(&hit, normal), rough, metal)
            };
            let pos = p + d * hit.distance;
            let base = if self.style >= 2 && f.alpha >= 0.999 {
                self.model_tint(pos)
            } else {
                self.albedo(&hit)
            };
            let cos = (-n.dot(d)).clamp(0., 1.);
            let reflect = d + 2. * cos * n;
            if f.alpha < 0.999 {
                if let Some(transmitted) =
                    refract(d, n, hit.entering).filter(|ray| {
                        let other = (-ray.dot(n)).clamp(0., 1.);
                        let (air, glass) = if hit.entering { (cos, other) } else { (other, cos) };
                        let reflected = if self.glass_sigma.is_some() {
                            glass_reflectance(air, glass)
                        } else {
                            fresnel(air)
                        };
                        rng.next() >= reflected
                    })
                {
                    backdrop *= (1. - f.alpha).sqrt();
                    if self.glass_sigma.is_some() {
                        glass_start = hit.entering.then_some(pos);
                    } else {
                        throughput *= transmission(f);
                    }
                    d = transmitted;
                } else {
                    backdrop = 0.;
                    d = reflect;
                }
            } else {
                backdrop = 0.;
                let roughness = surface_rough;
                if self.style != 0 && depth == 0 {
                    let ao = self.contact(pos + self.scene.epsilon * n, n, rng);
                    throughput *= 1. - 0.5 * ao;
                }
                let sun = (self.sun + rng.disk(self.sun) * 0.00465).normalize();
                let nl = n.dot(sun);
                let diffuse = (1. - metal) * base;
                if nl > 0. {
                    let incident =
                        self.sun_color * self.sun_visibility(pos + self.scene.epsilon * hit.normal, sun);
                    if self.unified_direct {
                        light += throughput * incident
                            * direct::response(n, -d, sun, base, roughness, metal);
                    } else {
                        let h = (sun - d).normalize_or_zero();
                        let nh = n.dot(h).clamp(0., 1.);
                        let a2 = roughness.max(0.08).powi(4);
                        let k = (roughness + 1.).powi(2) / 8.;
                        let spec = a2
                            / (4.
                                * (nh * nh * (a2 - 1.) + 1.).powi(2)
                                * (cos * (1. - k) + k)
                                * (nl * (1. - k) + k));
                        let tint = Vec3::splat(fresnel(cos)).lerp(base, metal);
                        light += throughput * incident * nl * (diffuse * 0.96 + tint * spec.min(16.));
                    }
                }
                let mut light_rng = Sampler(rng.0 ^ 0x85eb_ca6b);
                for fixture in &self.fixtures {
                    let jitter = if fixture.is_area() {
                        Vec2::new(light_rng.next(), light_rng.next()) - 0.5
                    } else {
                        Vec2::ZERO
                    };
                    let Some(sample) = fixture.sample(pos, jitter) else { continue };
                    let nl = n.dot(sample.direction).max(0.);
                    if nl == 0. { continue; }
                    let incident = if fixture.casts_shadow {
                        sample.irradiance * self.visibility(
                            pos + self.scene.epsilon * hit.normal, sample.direction,
                            sample.distance - self.scene.epsilon,
                        )
                    } else {
                        sample.irradiance
                    };
                    if self.unified_direct {
                        light += throughput * incident
                            * direct::response(n, -d, sample.direction, base, roughness, metal);
                    } else {
                        let h = (sample.direction - d).normalize_or_zero();
                        let lobe = (2. / roughness.max(0.08).powi(2) - 2.).clamp(1., 256.);
                        let tint = Vec3::splat(fresnel(cos)).lerp(base, metal);
                        let specular = (lobe + 2.) * n.dot(h).max(0.).powf(lobe) * 0.125;
                        light += throughput * incident * nl * (diffuse + tint * specular);
                    }
                }
                let probability = metal + (1. - metal) * fresnel(cos);
                if rng.next() < probability {
                    let rough = roughness * roughness;
                    d = reflect.lerp(rng.diffuse(n), rough).normalize();
                    throughput *= Vec3::ONE.lerp(base, metal);
                } else {
                    if let Some(pdf) = self.sky_sampling.as_ref()
                        .filter(|pdf| pdf.active() && (depth != 0 || pilot.mix()))
                    {
                        let from_sky = rng.next() < 0.5;
                        observe = depth == 0 && from_sky;
                        let Some((wi, weight)) = pdf.propose(n, rng, from_sky) else {
                            if observe { pilot.blocked(); }
                            break;
                        };
                        d = wi;
                        throughput *= base * weight;
                    } else {
                        d = rng.diffuse(n);
                        throughput *= base;
                    }
                    diffuse_bounces += 1;
                }
                if diffuse_bounces >= 3 {
                    let survive = throughput.max_element().clamp(0.1, 0.9);
                    if rng.next() > survive {
                        break;
                    }
                    throughput /= survive;
                }
            }
            // Shading normals shape reflection, never the side of the next ray.
            if f.alpha >= 0.999 && d.dot(hit.normal) < 0. {
                d = d.reflect(hit.normal);
            }
            bias = if f.alpha < 0.999 { self.interface_bias() } else { self.scene.epsilon };
            // Inside glass, a normal offset shortens oblique Beer paths. Keep
            // the next origin on the transmitted or internally reflected ray.
            p = if glass_start.is_some() {
                pos + d * bias
            } else {
                pos + hit.normal * bias * hit.normal.dot(d).signum()
            };
        }
        (light, 1.)
    }
    // Reconstruction follows the transmitted surface. Exported guides and fog
    // depth still use the first intersection, including the outer glass skin.
    fn pane_guide(&self, mut p: Vec3, mut d: Vec3, first: &bvh::Hit<'_>) -> Vec3 {
        let mut hit = first;
        let mut next;
        for event in 0..=MAX_EVENTS {
            if hit.face.alpha >= 0.999 {
                return self.albedo(hit);
            }
            if event == MAX_EVENTS { break; }
            let Some(ray) = refract(d, hit.normal, hit.entering) else { break };
            let bias = self.interface_bias();
            let offset = if self.glass_sigma.is_some() && hit.entering {
                ray * bias
            } else {
                -hit.normal * bias
            };
            p += hit.distance * d + offset;
            d = ray;
            let Some(surface) = self.cast_from(p, d, bias) else { break };
            next = surface;
            hit = &next;
        }
        self.albedo(first)
    }
    fn pixel(&self, x: usize, y: usize, spp: usize, cancelled: &impl Fn() -> bool) -> Option<Pixel> {
        // Keep the camera sequence independent of material-dependent bounce counts.
        let seed = (y * self.width + x) as u32;
        let mut rng = Sampler(seed);
        let mut sum = Vec3::ZERO;
        let mut coverage = 0.;
        let mut pilot = sky::Pilot::new(self.adapt_sky);
        for i in 0..spp {
            // The strip already checked before sample zero. Bound the remaining
            // work on high-spp native jobs without publishing partial pixels.
            if i != 0 && i % 16 == 0 && cancelled() {
                return None;
            }
            let sx = (i as f32 + rng.next()) / spp as f32;
            let sy = ((i as f32 * 0.618034) + rng.next() / spp as f32).fract();
            let clip = Vec3::new(
                2. * (x as f32 + sx) / self.width as f32 - 1.,
                1. - 2. * (y as f32 + sy) / self.height as f32,
                0.,
            );
            let origin = self.inverse.project_point3(clip);
            let d = (self.inverse.project_point3(clip + 0.5 * Vec3::Z) - origin).normalize();
            let offset = rng.disk(self.forward) * self.aperture;
            let ray = (d * self.focus / d.dot(self.forward) - offset).normalize();
            let mut path = Sampler(seed ^ (i as u32 + 1).wrapping_mul(0x9e3779b9));
            let (light, alpha) = self.sample_path(origin + offset, ray, &mut path, &mut pilot);
            sum += light;
            coverage += alpha;
        }
        // Geometry and visibility guide the spatial reconstruction. Gather
        // radiance before tone mapping to keep dark glazing from losing light.
        let clip = Vec3::new(
            2. * (x as f32 + 0.5) / self.width as f32 - 1.,
            1. - 2. * (y as f32 + 0.5) / self.height as f32,
            0.,
        );
        let origin = self.inverse.project_point3(clip);
        let d = (self.inverse.project_point3(clip + 0.5 * Vec3::Z) - origin).normalize();
        let alpha = coverage / spp as f32;
        let radiance = if coverage > 0. { sum * (self.exposure_gain() / coverage) } else { Vec3::ZERO };
        Some(if let Some(hit) = self.cast(origin, d) {
            let p = origin + hit.distance * d + self.scene.epsilon * hit.normal;
            let sun = if hit.face.alpha < 0.999 || hit.normal.dot(self.sun) <= 0. {
                0.
            } else {
                self.sun_visibility(p, self.sun).max_element()
            };
            Pixel {
                alpha,
                radiance,
                normal: hit.normal,
                albedo: self.pane_guide(origin, d, &hit),
                emission: self.emitted(hit.face.index),
                depth: hit.distance,
                sun,
            }
        } else {
            Pixel {
                alpha,
                radiance,
                normal: Vec3::ZERO,
                albedo: Vec3::ZERO,
                emission: Vec3::ZERO,
                depth: 0.,
                sun: 0.,
            }
        })
    }
}
fn transmission(f: &bvh::Triangle) -> Vec3 {
    // Clear panes have two interfaces. Fresnel already accounts for the
    // reflected energy; apply only absorption and tint to the transmitted ray.
    let density = f.alpha * f.alpha;
    Vec3::ONE.lerp(f.base, density * 0.5) * (1. - density).sqrt()
}
#[wasm_bindgen]
impl Still {
    #[wasm_bindgen(constructor)]
    pub fn new(vertices: &[f32], sky: Vec<u8>, stride: usize, params: &[f32]) -> Self {
        Self::placed(vertices, sky, stride, params, &[])
    }
    pub fn placed(vertices: &[f32], sky: Vec<u8>, stride: usize, params: &[f32], placements: &[f32]) -> Self {
        let inverse = Mat4::from_cols_slice(&params[..16]);
        let sun = Vec3::from_slice(&params[16..]);
        Self {
            // Keep projection and sample seeds in full-image coordinates.
            region: if params.len() == 34 {
                std::array::from_fn(|i| params[30 + i] as usize)
            } else { [0, 0, params[21] as usize, params[22] as usize] },
            highlights: 0.,
            atmosphere: [1., 1., 1., 1., 1., 1., 0., 0.],
            scene: Scene::placed(vertices, placements),
            detail: detail::Detail::default(),
            atlas: vec![],
            asset_base: 0,
            tiles: vec![],
            emitters: vec![],
            adapt_sky: false,
            sky_sampling: None,
            sky_height: sky.len() / (stride * 4),
            sky,
            stride,
            inverse,
            sun,
            sun_color: sunlight(sun),
            fixtures: vec![],
            exposure: params[19],
            photographic: None,
            linear_haze_srgb: false,
            transparent: false,
            visible: params[20] > 0.,
            style: params.get(28).copied().unwrap_or_default() as u8,
            glass_sigma: None,
            unified_direct: false,
            metres: params.get(29).copied().unwrap_or(1.),
            width: params[21] as usize,
            height: params[22] as usize,
            aperture: params[23] * 0.0005,
            focus: params[24],
            forward: Vec3::from_slice(&params[25..]),
        }
    }

    /// Opt-in binned BVH. Same inputs as placed, no changes to geometry or materials.
    #[wasm_bindgen(js_name = placed_binned)]
    pub fn placed_binned(vertices: &[f32], sky: Vec<u8>, stride: usize, params: &[f32], placements: &[f32]) -> Self {
        let mut frame = Self::placed(&[], sky, stride, params, &[]);
        frame.scene = Scene::placed_with_bins(vertices, placements, true);
        frame
    }

    /// Mix exposed scene and haze before film, then apply one sRGB transfer.
    pub fn set_linear_haze_srgb(&mut self, enabled: bool) {
        self.linear_haze_srgb = enabled;
    }

    /// Override frame gain at EV100 13 = unity. Shutter duration is in seconds.
    /// This is exposure only, independent of the lens blur radius in params[23].
    pub fn set_photographic_exposure(&mut self, f_number: f32, seconds: f32, iso: f32) -> bool {
        let Some(value) = exposure::Photographic::new(f_number, seconds, iso) else {
            return false;
        };
        self.photographic = Some(value);
        true
    }

    /// Read the active photographic setting, or None in legacy frame mode.
    pub fn photographic_ev100(&self) -> Option<f32> {
        self.photographic.map(|x| x.ev100)
    }

    /// Use the latest frame gain, including changes made while overridden.
    pub fn clear_photographic_exposure(&mut self) {
        self.photographic = None;
    }

    /// Optional first-bounce fallback. Only effective with sky importance enabled.
    pub fn set_adaptive_sky(&mut self, enabled: bool) {
        self.adapt_sky = enabled;
    }

    /// Mix sky importance and cosine proposals for diffuse continuation only.
    pub fn set_sky_importance(&mut self, enabled: bool) {
        if enabled && self.sky_sampling.is_none() {
            self.sky_sampling = Some(sky::Distribution::new(&self.sky, self.stride));
        } else if !enabled {
            self.sky_sampling = None;
        }
    }

    /// Opt in to one opaque direct-light BRDF for sunlight and local fixtures.
    pub fn set_unified_direct(&mut self, enabled: bool) {
        self.unified_direct = enabled;
    }

    /// RGB absorption in inverse metres for closed, non-nested panes.
    /// Pass an empty slice to restore legacy surface tint. Invalid inputs
    /// leave the current setting intact.
    pub fn set_glass_absorption(&mut self, sigma: &[f32]) -> bool {
        self.glass_sigma = match sigma {
            [] => None,
            [r, g, b] if sigma.iter().all(|v| v.is_finite() && *v >= 0.) => {
                Some(Vec3::new(*r, *g, *b))
            }
            _ => return false,
        };
        true
    }

    /// Linear RGB internal transmission at a known path length, excluding
    /// surface reflection. The reference distance is always in metres.
    /// See docs/closed-glass.md for the Yocto/Scene method and attribution.
    pub fn set_glass_transmittance(&mut self, rgb: &[f32], reference_metres: f32) -> bool {
        if rgb.len() != 3 || !reference_metres.is_finite() || reference_metres <= 0.
            || !rgb.iter().all(|&v| v > 0. && v <= 1.)
        {
            return false;
        }
        let sigma = Vec3::from_slice(rgb).map(|v| -v.ln() / reference_metres);
        self.set_glass_absorption(&sigma.to_array())
    }

    /// Switch cameras without rebuilding the acceleration structure or texture layers.
    pub fn set_frame(&mut self, params: &[f32], sky: Vec<u8>, stride: usize) {
        let reuse_pdf = sky.is_empty() && stride == self.stride;
        let sky = if sky.is_empty() {
            std::mem::take(&mut self.sky)
        } else {
            sky
        };
        let mut frame = Self::new(&[], sky, stride, params);
        std::mem::swap(&mut self.scene, &mut frame.scene);
        if reuse_pdf {
            frame.sky_sampling = self.sky_sampling.take();
        } else if self.sky_sampling.take().is_some() {
            frame.set_sky_importance(true);
        }
        frame.linear_haze_srgb = self.linear_haze_srgb;
        frame.photographic = self.photographic;
        frame.adapt_sky = self.adapt_sky;
        frame.unified_direct = self.unified_direct;
        frame.glass_sigma = self.glass_sigma;
        frame.asset_base = self.asset_base;
        frame.atlas = std::mem::take(&mut self.atlas);
        frame.tiles = std::mem::take(&mut self.tiles);
        frame.detail = std::mem::take(&mut self.detail);
        frame.emitters = std::mem::take(&mut self.emitters);
        *self = frame;
    }
    pub fn set_fixtures(&mut self, rows: &[f32]) {
        self.fixtures = rows.chunks_exact(16).map(fixtures::Light::from_row).collect();
    }
    pub fn set_transparent(&mut self, enabled: bool) {
        self.transparent = enabled;
    }
    pub fn grade(&mut self, settings: &[f32]) {
        self.atmosphere.copy_from_slice(&settings[..8]);
        self.highlights = settings.get(8).copied().unwrap_or_default();
        self.sun_color = settings[3] * sunlight(self.sun);
    }
    pub fn surface_detail(&mut self, layers: Vec<u8>, settings: Vec<f32>) {
        self.detail = detail::Detail { layers, settings };
    }
    pub fn emission(&mut self, radiance: Vec<f32>) {
        self.emitters = radiance;
    }
    pub fn textures(&mut self, tiles: Vec<f32>, atlas: Vec<u8>, asset_base: usize) {
        self.asset_base = asset_base;
        self.tiles = tiles;
        self.atlas = atlas;
    }
    pub fn strip(&self, start: usize, rows: usize, spp: usize, denoise: bool) -> Vec<u8> {
        self.strip_until(start, rows, spp, denoise, || false).unwrap()
    }
}

impl Still {
    fn strip_until(&self, start: usize, rows: usize, spp: usize, denoise: bool, cancelled: impl Fn() -> bool) -> Option<Vec<u8>> {
        let [left, top, width, _] = self.region;
        let start = start + top;
        let radius = if denoise { HALO } else { 0 };
        let first = start.saturating_sub(radius);
        let last = (start + rows + radius).min(self.height);
        let x0 = left.saturating_sub(radius);
        let x1 = (left + width + radius).min(self.width);
        let pitch = x1 - x0;
        let mut pixels = Vec::with_capacity((last - first) * pitch);
        for y in first..last {
            for x in x0..x1 {
                if cancelled() { return None; }
                pixels.push(self.pixel(x, y, spp, &cancelled)?);
            }
        }
        let mut out = Vec::with_capacity(rows * width * 4);
        for y in start..start + rows {
            for x in left..left + width {
                if cancelled() { return None; }
                let c = &pixels[(y - first) * pitch + x - x0];
                let mut sum = c.radiance;
                let mut total = 1.;
                if denoise && c.depth > 0. {
                    for j in y.saturating_sub(radius)..(y + radius + 1).min(last) {
                        for i in x.saturating_sub(radius)..(x + radius + 1).min(self.width) {
                            let q = &pixels[(j - first) * pitch + i - x0];
                            if c.normal.dot(q.normal) < 0.94
                                || c.albedo != q.albedo
                                || c.emission != q.emission
                                || q.alpha == 0.
                                || q.depth == 0.
                            {
                                continue;
                            }
                            let distance = (x.abs_diff(i).pow(2) + y.abs_diff(j).pow(2)) as f32;
                            let dz = (q.depth - c.depth) / c.depth;
                            let ds = q.sun - c.sun;
                            let w = 1.
                                / (1. + 0.045 * distance + 800. * dz * dz + 48. * ds * ds).powi(2);
                            sum += w * q.radiance;
                            total += w;
                        }
                    }
                }
                let a = &self.atmosphere;
                let haze = a[7] * (1. - (-c.depth * a[6]).exp());
                let scene = sum / total;
                let sky = Vec3::new(0.68, 0.74, 0.82) * self.exposure_gain();
                let color = if self.linear_haze_srgb {
                    display_linear(scene.lerp(sky, haze), a, self.highlights).map(srgb)
                } else {
                    encode(scene, a, self.highlights).lerp(encode(sky, a, self.highlights), haze)
                };
                out.extend(
                    (color * 255.)
                        .to_array()
                        .map(|v| v.round() as u8),
                );
                out.push((c.alpha * 255.).round() as u8);
            }
        }
        Some(out)
    }
}

#[test]
fn grading_is_snapshot_local_and_reversible() {
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 1., 4., 4., 0., 10., 0., 0., 1.]);
    let mut still = Still::new(&[], vec![60, 22, 10, 255], 1, &params);
    let direct = still.sun_color;
    let original = still.atmosphere;
    let neutral = encode(Vec3::new(0.4, 0.2, 0.1), &original, 0.);
    assert!(neutral.x > neutral.z);
    still.grade(&[1., 1., 1., 0., 1., 0., 0.1, 0.6]);
    let mono = encode(Vec3::new(0.4, 0.2, 0.1), &still.atmosphere, 0.);
    assert_eq!(mono.x, mono.z);
    assert_eq!(still.sun_color, Vec3::ZERO);
    still.grade(&original);
    assert_eq!(still.sun_color, direct);
    assert_eq!(encode(Vec3::new(0.4, 0.2, 0.1), &still.atmosphere, 0.), neutral);
}

#[test]
fn glass_exit_obeys_snell_on_both_sides_of_critical_angle() {
    for i in 0..=4096 {
        let sin = i as f32 / 4096.;
        let incident = Vec3::new(sin, 0., -(1. - sin * sin).sqrt());
        let exit = refract(incident, Vec3::Z, false);
        if 1.5 * sin > 1. {
            assert!(exit.is_none());
        } else {
            let ray = exit.unwrap();
            assert!((ray.x - 1.5 * sin).abs() < 1e-6);
            assert!(ray.z < 0. && ray.is_normalized());
        }
    }
}

#[test]
fn glass_bends_and_has_total_internal_reflection() {
    let d = Vec3::new(0.8, 0., -0.6);
    let through = refract(d, Vec3::Z, true).unwrap();
    assert!(through.x < d.x);
    assert!(refract(through, Vec3::Z, false).unwrap().distance(d) < 1e-5);
    assert!(refract(d, Vec3::Z, false).is_none());
}
#[test]
fn cancel_during_single_pixel_drops_the_whole_strip() {
    use std::cell::Cell;
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 1., 1., 1., 0., 10., 0., 0., 1.]);
    let image = Still::new(&[], vec![32, 80, 64, 255], 1, &params);
    for denoise in [false, true] {
        let reference = image.strip(0, 1, 256, denoise);
        let polls = Cell::new(0);
        let result = image.strip_until(0, 1, 256, denoise, || {
            polls.set(polls.get() + 1);
            polls.get() == 3
        });
        assert!(result.is_none(), "cancel arrived while sampling a single pixel");
        assert_eq!(polls.get(), 3);
        assert_eq!(image.strip(0, 1, 256, denoise), reference);
    }
}

#[test]
fn strips_are_repeatable_and_do_not_seam() {
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 1., 8., 8., 0., 10., 0., 0., 1.]);
    let still = Still::new(&[], vec![32, 80, 64, 255, 50, 66, 80, 255], 1, &params);
    for denoise in [false, true] {
        let full = still.strip(0, 8, 4, denoise);
        assert_eq!(full, [still.strip(0, 4, 4, denoise), still.strip(4, 4, 4, denoise)].concat());
        assert_ne!(full[0], 0);
    }
}

#[test]
fn opaque_and_glazed_sun_paths_differ() {
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 1., 8., 8., 0., 10., 0., 0., 1.]);
    let render = |opacity| {
        let mut v = vec![];
        for (x, y) in [(-1., -1.), (1., -1.), (0., 1.)] {
            v.extend([x, y, 1., 0., 0., -1., 0.4, 0.7, 1., opacity, 0., 0.4]);
        }
        Still::new(&v, vec![32, 80, 64, 255], 1, &params)
    };
    assert_eq!(render(1.).sun_visibility(Vec3::ZERO, Vec3::Z), Vec3::ZERO);
    let glass = render(0.3).sun_visibility(Vec3::ZERO, Vec3::Z);
    assert!(glass.x > 0. && glass.z > glass.x && glass.z < 1.);
}

#[test]
fn mirror_sees_environment_even_when_background_hidden() {
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 0., 8., 8., 0., 10., 0., 0., 1.]);
    let mut v = vec![];
    for (x, y) in [(-1., -1.), (1., -1.), (0., 1.)] {
        v.extend([x, y, 1., 0., 0., -1., 1., 1., 1., 1., 1., 0.]);
    }
    let scene = Still::new(&v, vec![100, 40, 20, 255], 1, &params);
    let reflected = scene.trace(Vec3::ZERO, Vec3::Z, &mut Sampler(3));
    assert_eq!(reflected, scene.environment(-Vec3::Z));
    assert_ne!(
        reflected,
        scene.trace(Vec3::ZERO, -Vec3::Z, &mut Sampler(3))
    );
}

#[test]
fn finishes_interpolate_unwrapped_uv_before_sampling_layers() {
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 0., 8., 8., 0., 10., 0., 0., 1.]);
    let mut vertices = vec![];
    for (x, y) in [(-1., -1.), (1., -1.), (0., 1.)] {
        vertices.extend([x, y, 1., 0., 0., -1., 1., 1., 1., 1., 0., 0.5]);
    }
    let mut still = Still::new(&vertices, vec![100, 40, 20, 255], 1, &params);
    let mut atlas = vec![0; 17 * FINISH_BYTES];
    let slots = [(0, Vec3::X), (5, Vec3::Y), (12, Vec3::Z), (16, Vec3::ONE)];
    for (slot, color) in slots {
        let start = slot * FINISH_BYTES;
        atlas[start..start + 3].copy_from_slice(&(color * 255.).to_array().map(|c| c as u8));
    }
    // Place the central hit exactly on the first texel centre.
    let h = 0.5 / super::FINISH_SIDE as f32;
    still.textures(
        vec![1., -1. + h, -1. - h, 1. + h, -1. - h, h, 1. - h, 0., 0., 0., 0., 0., 0.],
        atlas,
        0,
    );
    let center = still.scene.cast(Vec3::ZERO, Vec3::Z).unwrap();
    let edge = still.scene.cast(Vec3::new(-0.25, 0., 0.), Vec3::Z).unwrap();
    for (slot, expected) in slots {
        still.tiles[0] = (slot + 1) as f32;
        assert_eq!(still.albedo(&center), expected);
        assert_eq!(still.albedo(&edge), Vec3::ZERO);
    }
}

#[test]
fn reconstruction_is_optional_and_preserves_strip_boundaries() {
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., -1., 1., 1., 16., 16., 0., 10., 0., 0., 1.]);
    let mut v = vec![];
    for (x, y) in [(-4., -4.), (4., -4.), (0., 4.)] {
        v.extend([x, y, 1., 0., 0., -1., 0.4, 0.7, 1., 1., 0., 0.4]);
    }
    let still = Still::new(&v, vec![255, 40, 20, 255, 5, 30, 120, 255], 2, &params);
    let raw = still.strip(0, 16, 4, false);
    let clean = still.strip(0, 16, 4, true);
    assert_ne!(raw, clean);
    for (filter, expected) in [(false, raw), (true, clean)] {
        let bands = [still.strip(0, 6, 4, filter), still.strip(6, 10, 4, filter)];
        assert_eq!(expected, bands.concat());
    }
}

#[test]
fn emissive_surface_lights_a_receiver_and_clay_disables_emission() {
    let mut vertices = Vec::new();
    for z in [0., 2.] {
        for [x, y] in [[-8., -8.], [8., -8.], [8., 8.], [-8., -8.], [8., 8.], [-8., 8.]] {
            vertices.extend([x, y, z, 0., 0., 1., 0.6, 0.6, 0.6, 1., 0., 1.]);
        }
    }
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 1., 4., 4., 0., 10., 0., 0., 1.]);
    let mut still = Still::new(&vertices, vec![0, 0, 0, 255], 1, &params);
    still.grade(&[1., 1., 1., 0., 1., 1., 0., 0.]);
    still.emission(vec![0., 0., 0., 0., 0., 0., 3., 0.4, 0., 3., 0.4, 0.]);
    let eye = Vec3::Z;
    let measure = |s: &Still, d| {
        (0..64).map(|seed| s.trace(eye, d, &mut Sampler(seed))).sum::<Vec3>() / 64.
    };
    let panel = measure(&still, Vec3::Z);
    let receiver = measure(&still, -Vec3::Z);
    assert!(panel.x >= 3.);
    assert!(receiver.x > 1. && receiver.x > receiver.y * 5.);
    assert_eq!(receiver.z, 0.);
    still.style = 1;
    assert_eq!(measure(&still, Vec3::Z), Vec3::ZERO);
    assert_eq!(measure(&still, -Vec3::Z), Vec3::ZERO);
}

#[test]
fn asset_layers_keep_sampler_modes_and_stay_after_architectural_finishes() {
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 0., 4., 4., 0., 10., 0., 0., 1.]);
    let mut vertices = Vec::new();
    for [x, y] in [[-1., -1.], [1., -1.], [0., 1.]] {
        vertices.extend([x, y, 1., 0., 0., 1., 1., 1., 1., 1., 0., 1.]);
    }
    let mut still = Still::new(&vertices, vec![0, 0, 0, 255], 1, &params);
    let mut atlas = vec![0u8; 2 * FINISH_BYTES];
    for (i, pixel) in atlas.chunks_exact_mut(4).enumerate() {
        let y = (i / crate::FINISH_SIDE) % crate::FINISH_SIDE;
        let x = i % crate::FINISH_SIDE;
        let color = if i < FINISH_BYTES / 4 || y != 0 {
            [0, 255, 0, 255]
        } else if x < crate::FINISH_SIDE / 2 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        };
        pixel.copy_from_slice(&color);
    }
    still.textures(vec![-1., 1.25, -0.3, 1.25, -0.3, 1.25, -0.3, 2., 1., 0., 0., 0., 0.], atlas, 1);
    let hit = still.scene.cast(Vec3::ZERO, Vec3::Z).unwrap();
    assert_eq!(still.albedo(&hit), Vec3::Z);
    for u in [1, 3, 5] {
        still.tiles[u] = -0.25;
    }
    assert_eq!(still.albedo(&hit), Vec3::X);
    still.tiles[0] = 1.;
    assert_eq!(still.albedo(&hit), Vec3::Y);
}

#[test]
fn triple_glazing_guides_reconstruction_by_the_room_and_keeps_front_depth() {
    let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
    params.extend([0., 0., 1., 1., 1., 1., 1., 0., 10., 0., 0., 1.]);
    let mut vertices = vec![];
    for i in 0..7 {
        let normal = if i % 2 == 0 { -1. } else { 1. };
        let (base, opacity) = if i < 6 {
            ([0.4, 0.7, 1.], 0.3)
        } else {
            ([1., 0., 0.], 1.)
        };
        for (x, y) in [(-2., -2.), (2., -2.), (0., 2.)] {
            vertices.extend([x, y, 1. + i as f32, 0., 0., normal]);
            vertices.extend(base);
            vertices.extend([opacity, 0., 0.05]);
        }
    }
    let still = Still::new(&vertices, vec![32, 80, 64, 255], 1, &params);
    let first = still.cast(Vec3::ZERO, Vec3::Z).unwrap();
    assert_eq!(first.distance, 1.);
    assert_eq!(still.pane_guide(Vec3::ZERO, Vec3::Z, &first), Vec3::X);
    let through = still.visibility(Vec3::ZERO, Vec3::Z, 6.5);
    assert!(through.x > 0.5 && through.x < through.z && through.z < 1.);
    assert_eq!(still.sun_visibility(Vec3::ZERO, Vec3::Z), Vec3::ZERO);
}

#[cfg(test)]
mod closed_glass {
    use super::*;

    fn pane(depth: f32, metres: f32) -> (Still, Vec<f32>) {
        let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
        params.extend([0., 0., 1., 1., 1., 8., 8., 0., 10., 0., 0., 1., 0., metres]);
        let mut v = vec![];
        for (z, normal) in [(1., -1.), (1. + depth, 1.)] {
            for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
                v.extend([x, y, z, 0., 0., normal, 0.4, 0.7, 1., 0.3, 0., 0.4]);
            }
        }
        (Still::new(&v, vec![80, 80, 80, 255], 1, &params), params)
    }

    #[test]
    fn last_glass_interface_still_sees_sky_and_finite_lights() {
        let (_, params) = pane(1., 1.);
        let mut v = vec![];
        for i in 0..=12 {
            let normal = if i % 2 == 0 { -1. } else { 1. };
            for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
                v.extend([x, y, (i + 1) as f32, 0., 0., normal,
                          1., if i == 12 { 0. } else { 1. }, 0.,
                          if i == 12 { 1. } else { 0.3 }, 0., 0.4]);
            }
        }
        let mut image = Still::new(&v, vec![80, 80, 80, 255], 1, &params);
        assert!(image.set_glass_absorption(&[0., 0.1, 0.]));
        let t = image.visibility(Vec3::ZERO, Vec3::Z, 12.5);
        assert!((t.x - 0.96f32.powi(12)).abs() < 1e-5, "{t:?}");
        assert!((t.y / t.x - (-0.6f32).exp()).abs() < 1e-5);
        assert_eq!(image.sun_visibility(Vec3::ZERO, Vec3::Z), Vec3::ZERO);
        let mut clear = Still::new(&v[..12 * 36], vec![80, 80, 80, 255], 1, &params);
        assert!(clear.set_glass_absorption(&[0., 0.1, 0.]));
        assert_eq!(clear.sun_visibility(Vec3::ZERO, Vec3::Z), t);
        let first = image.cast(Vec3::ZERO, Vec3::Z).unwrap();
        assert_eq!(image.pane_guide(Vec3::ZERO, Vec3::Z, &first), Vec3::X);
        for vertex in v[12 * 36..].chunks_exact_mut(12) {
            vertex[9] = 0.3;
        }
        let mut beyond = Still::new(&v, vec![80, 80, 80, 255], 1, &params);
        assert!(beyond.set_glass_absorption(&[0., 0.1, 0.]));
        assert_eq!(beyond.sun_visibility(Vec3::ZERO, Vec3::Z), Vec3::ZERO);
        assert_eq!(beyond.trace(Vec3::ZERO, Vec3::Z, &mut Sampler(6)), Vec3::ZERO);
        let mut check = Sampler(6);
        assert!((0..12).all(|_| check.next() >= 0.04));
        let c = clear.trace(Vec3::ZERO, Vec3::Z, &mut Sampler(6));
        assert!(c.x > 0. && (c.y / c.x - (-0.6f32).exp()).abs() < 1e-5);
    }

    #[test]
    fn thin_glass_survives_distant_geometry() {
        for units in [1., 0.001] {
            let (_, params) = pane(1., units);
            let mut v = vec![];
            for (z, normal, offset) in [(1., -1., 0.), (1.006, 1., 0.), (1., -1., 32000.)] {
                for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
                    v.extend([(x + offset) / units, y / units, z / units,
                              0., 0., normal, 0.4, 0.7, 1., 0.3, 0., 0.4]);
                }
            }
            let mut image = Still::new(&v, vec![80, 80, 80, 255], 1, &params);
            let legacy = image.sun_visibility(Vec3::ZERO, Vec3::Z);
            assert!(image.set_glass_absorption(&[0., 100., 200.]));
            let t = image.sun_visibility(Vec3::ZERO, Vec3::Z);
            assert!((t.x - 0.96f32.powi(2)).abs() < 1e-5, "{t:?}");
            assert!((t.y / t.x - (-0.6f32).exp()).abs() < 2e-5);
            let color = image.trace(Vec3::ZERO, Vec3::Z, &mut Sampler(3));
            assert!((color.z / color.x - (-1.2f32).exp()).abs() < 2e-5);
            assert!(image.set_glass_absorption(&[]));
            assert_eq!(image.sun_visibility(Vec3::ZERO, Vec3::Z), legacy);
        }
    }

    fn paired_panes(gap: f32, units: f32, distant: bool, shifted: bool, guide: bool) -> (Still, Vec<f32>) {
        let (_, mut params) = pane(1., units);
        // 8x8 orthographic rays span the same physical area in both unit systems.
        params[0] = 0.25 / units;
        params[5] = 0.25 / units;
        if shifted {
            params[12] = 0.01 / units;
            params[8] = 0.75_f32.sqrt();
            params[10] = 0.5;
        }
        let mut vertices = vec![];
        let mut face = |z: f32, normal: f32, offset: f32| {
            for (x, y) in [(-8., -8.), (8., -8.), (0., 8.)] {
                vertices.extend([(x + offset) / units, y / units, z / units, 0., 0., normal,
                                 0.4, 0.7, 1., 0.3, 0., 0.4]);
            }
        };
        for z in [0.1, 0.106 + gap] {
            face(z, -1., 0.);
            face(z + 0.006, 1., 0.);
        }
        if distant { face(1., -1., 32000.); }
        if guide {
            for (x, y) in [(0.33369, -0.1), (0.33369, 0.1), (0.5, 0.)] {
                vertices.extend([x / units, y / units, 0.2 / units, 0., 0., -1.,
                                 1., 0., 0., 1., 0., 0.]);
            }
        }
        let mut image = Still::new(&vertices, vec![80, 80, 80, 255], 1, &params);
        assert!(image.set_glass_transmittance(&[1., 0.81, 0.49], 0.006));
        (image, params)
    }

    #[test]
    fn double_glazing_excludes_air_and_origin_bias() {
        for units in [1., 0.001] {
            for gap in [0.012, 0.048] {
                for distant in [false, true] {
                    let (mut image, _) = paired_panes(gap, units, distant, false, false);
                    for (d, direct, green, blue) in [
                        (Vec3::Z, Vec3::new(0.84934656, 0.55725628, 0.20392811), 0.6561, 0.2401),
                        (Vec3::new(0.75_f32.sqrt(), 0., 0.5),
                         Vec3::new(0.68820438, 0.41072621, 0.11991014), 0.59680849, 0.17423623),
                    ] {
                        let visibility = image.sun_visibility(Vec3::ZERO, d);
                        assert!(visibility.abs_diff_eq(direct, 2e-5), "{visibility:?}");
                        // Seed 1 transmits at all four boundaries at both angles.
                        let rgb = image.trace(Vec3::ZERO, d, &mut Sampler(1));
                        let ratio = rgb / rgb.x;
                        eprintln!("double pane units={units} gap={gap} distant={distant} cos={} ratio={ratio:?}", d.z);
                        assert!(ratio.abs_diff_eq(Vec3::new(1., green, blue), 2e-5));
                    }
                    // Shift the camera, reuse the original sky and compare a fresh upload.
                    let (fresh, params) = paired_panes(gap, units, distant, true, false);
                    image.set_frame(&params, vec![], 1);
                    assert_eq!(image.strip(0, 8, 16, false), fresh.strip(0, 8, 16, false));
                }
            }
        }
    }

    #[test]
    fn oblique_guide_finds_the_backplate_after_four_interfaces() {
        // With the existing air-side bias the correct hit is x=0.333764 m;
        // normal offsets inside both panes used to miss at x=0.333623 m.
        let (image, _) = paired_panes(0.012, 1., true, false, true);
        let d = Vec3::new(0.75_f32.sqrt(), 0., 0.5);
        let first = image.cast(Vec3::ZERO, d).unwrap();
        assert_eq!(image.pane_guide(Vec3::ZERO, d, &first), Vec3::X);
    }

    #[test]
    fn oblique_origin_control_reproduces_shortened_glass_path() {
        let (image, _) = paired_panes(0.012, 1., true, false, false);
        let d = Vec3::new(0.75_f32.sqrt(), 0., 0.5);
        let first = image.cast(Vec3::ZERO, d).unwrap();
        let pos = first.distance * d;
        let inside = refract(d, first.normal, true).unwrap();
        let bias = image.interface_bias();
        let length = |offset: Vec3| {
            let start = pos + offset;
            let exit = image.cast_from(start, inside, bias).unwrap();
            assert!(!exit.entering);
            pos.distance(start + inside * exit.distance)
        };
        let old = length(-first.normal * bias);
        let actual = length(inside * bias);
        let expected = 0.006 / (2_f32 / 3.).sqrt();
        eprintln!("double pane segment old={old} corrected={actual} expected={expected}");
        assert!(old < expected - 3e-5);
        assert!((actual - expected).abs() < 1e-7);
    }

    #[test]
    fn glass_reference_transmission_tracks_path_length_and_reuse() {
        for (mm, units) in [(3., 0.001), (6., 0.001), (12., 0.001), (6., 1.)] {
            let (mut image, params) = pane(mm * 0.001 / units, units);
            let legacy = image.sun_visibility(Vec3::ZERO, Vec3::Z);
            assert!(image.set_glass_transmittance(&[1., 0.81, 0.49], 0.006));
            image.set_frame(&params, vec![], 1);
            let green = 0.81f32.powf(mm / 6.);
            let blue = 0.49f32.powf(mm / 6.);
            let t = image.sun_visibility(Vec3::ZERO, Vec3::Z);
            assert!(t.abs_diff_eq(Vec3::new(1., green, blue) * 0.9216, 1e-5));
            let c = image.trace(Vec3::ZERO, Vec3::Z, &mut Sampler(3));
            assert!((c.y / c.x - green).abs() < 1e-5);
            assert!((c.z / c.x - blue).abs() < 1e-5);
            for invalid in [0., -1., f32::NAN, f32::INFINITY] {
                assert!(!image.set_glass_transmittance(&[1., 1., 1.], invalid));
                assert!(!image.set_glass_transmittance(&[1., invalid, 1.], 0.006));
            }
            assert!(!image.set_glass_transmittance(&[1., 1.1, 1.], 0.006));
            assert!(!image.set_glass_transmittance(&[1., 1.], 0.006));
            assert!(!image.set_glass_transmittance(&[0.01; 3], f32::from_bits(1)));
            assert_eq!(image.sun_visibility(Vec3::ZERO, Vec3::Z), t);
            assert!(image.set_glass_absorption(&[]));
            assert_eq!(image.sun_visibility(Vec3::ZERO, Vec3::Z), legacy);
        }
    }

    #[test]
    fn oblique_clear_pane_matches_unpolarized_interface_power() {
        let (mut image, _) = pane(0.1, 1.);
        let d = Vec3::new(0.75f32.sqrt(), 0., 0.5);
        let legacy = image.sun_visibility(Vec3::ZERO, d);
        assert!(image.set_glass_absorption(&[0.; 3]));
        let t = image.sun_visibility(Vec3::ZERO, d);
        // 60 degrees, n=1 -> 1.5: Rs=0.17657149 and Rp=0.00180194.
        // Direct transmission across two interfaces, excluding internal bounces.
        assert!(t.abs_diff_eq(Vec3::splat(0.82958084), 1e-6), "{t:?}");
        image.set_transparent(true);
        // Seed 37 samples 0.083, between Schlick (0.07) and Fresnel (0.08919).
        assert_eq!(image.sample(Vec3::ZERO, d, &mut Sampler(37)).1, 1.);
        assert!(image.set_glass_absorption(&[]));
        assert!(image.sample(Vec3::ZERO, d, &mut Sampler(37)).1 < 1.);
        assert_eq!(image.sun_visibility(Vec3::ZERO, d), legacy);
    }

    #[test]
    fn optical_depth_tracks_scale_and_angle() {
        for (depth, units) in [(0.5, 1.), (1., 0.5), (1., 1.)] {
            let (mut image, _) = pane(depth, units);
            assert!(image.set_glass_absorption(&[0., 1., 2.]));
            for d in [Vec3::Z, Vec3::new(0.6, 0., 0.8)] {
                let t = image.sun_visibility(Vec3::ZERO, d);
                let length = depth * units / (1. - (1. - d.z * d.z) / 2.25).sqrt();
                // Independent two-interface reference at cos(theta)=1 and 0.8.
                let direct = if d.z == 1. { 0.9216 } else { 0.9141373 };
                assert!((t.x - direct).abs() < 1e-5);
                assert!((t.y / t.x - (-length).exp()).abs() < 1e-5);
                assert!((t.z / t.x - (-2. * length).exp()).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn camera_reuse_and_legacy_restore() {
        let (mut image, params) = pane(1., 1.);
        let legacy = image.sun_visibility(Vec3::ZERO, Vec3::Z);
        assert!(image.set_glass_absorption(&[0., 1., 2.]));
        assert!(!image.set_glass_absorption(&[1., -1., 1.]));
        assert!(!image.set_glass_absorption(&[f32::NAN, 1., 1.]));
        image.set_frame(&params, vec![], 1);
        let t = image.sun_visibility(Vec3::ZERO, Vec3::Z);
        assert!((t.y / t.x - (-1f32).exp()).abs() < 1e-5);
        let color = image.trace(Vec3::ZERO, Vec3::Z, &mut Sampler(3));
        assert!(color.x > 0. && (color.y / color.x - (-1f32).exp()).abs() < 1e-5);
        assert!(image.set_glass_absorption(&[]));
        assert_eq!(image.sun_visibility(Vec3::ZERO, Vec3::Z), legacy);
    }
}
