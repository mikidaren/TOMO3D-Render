use crate::{Error, Material, Scene, V, dielectric};
use std::f64::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub eye: V,
    pub forward: V,
    pub up: V,
    pub vertical_fov_deg: f64,
}
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    pub max_bounces: u32,
    pub seed: u64,
}
#[derive(Debug, Clone, Copy)]
pub struct Light {
    /// Uniform radiance.
    pub sky: V,
    pub toward_sun: V,
    /// Irradiance on a plane normal to the sun.
    pub sun: V,
}
#[derive(Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub linear: Vec<V>,
}
impl Frame {
    /// Binary PPM for inspection. Linear frame stays unchanged.
    pub fn ppm(&self, ev: f64) -> Result<Vec<u8>, Error> {
        let gain = ev.exp2();
        if !gain.is_finite() || gain == 0. {
            return Err(Error::Settings);
        }
        let mut out = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        for &V(r, g, b) in &self.linear {
            for x in [r, g, b] {
                let y = (x * gain).clamp(0., 1.);
                let s = if y <= 0.0031308 {
                    12.92 * y
                } else {
                    1.055 * y.powf(1. / 2.4) - 0.055
                };
                out.push((s * 255.).round() as u8)
            }
        }
        Ok(out)
    }
}
struct Rng(u64);
impl Rng {
    fn sample(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 11) as f64 / 9007199254740992.
    }
    fn cosine(&mut self, n: V) -> V {
        let axis = if n.0.abs() < 0.9 {
            V(1., 0., 0.)
        } else {
            V(0., 1., 0.)
        };
        let u = n.cross(axis).unit().unwrap();
        let v = n.cross(u);
        let a = TAU * self.sample();
        let r2 = self.sample();
        (u * a.cos() + v * a.sin()) * r2.sqrt() + n * (1. - r2).sqrt()
    }
}
impl Scene {
    // Direct, unscattered beam only. Parallel interfaces restore the air
    // direction but shift the ray laterally. No caustics or reflected paths.
    fn sunlight(&self, mut origin: V, direction: V) -> Result<V, Error> {
        let mut transmission = V::ONE;
        // trace excludes self hits within EPS. Start at the actual interface
        // to keep the optical length independent of numerical bias.
        for _ in 0..=self.faces.len() / 2 {
            let Some(front) = self.trace(origin, direction) else {
                return Ok(transmission);
            };
            let Material::Glass { ior, absorption } = self.faces[front.index].material else {
                return Ok(V::ZERO);
            };
            let n = front.normal;
            let ci = -n.dot(direction);
            if ci <= 0. {
                return Err(Error::Medium);
            }
            let (reflect, ct) = dielectric(ci.min(1.), 1., ior)?;
            let Some(ct) = ct else { return Ok(V::ZERO) };
            let inside = (direction * (1. / ior) + n * (ci / ior - ct))
                .unit()
                .ok_or(Error::Ray)?;
            let entry = origin + direction * front.distance;
            let back = self.trace(entry, inside).ok_or(Error::Medium)?;
            let Material::Glass {
                ior: exit_ior,
                absorption: exit_absorption,
            } = self.faces[back.index].material
            else {
                return Ok(V::ZERO);
            };
            if back.id != front.id
                || ior != exit_ior
                || absorption != exit_absorption
                || back.normal.dot(inside) <= 0.
            {
                return Err(Error::Medium);
            }
            if n.dot(back.normal) > -1. + 1e-12 {
                return Ok(V::ZERO);
            }
            transmission = transmission
                * absorption.map(|x| (-x * back.distance).exp())
                * (1. - reflect).powi(2);
            origin = entry + inside * back.distance;
        }
        Err(Error::Medium)
    }
    fn radiance(
        &self,
        mut o: V,
        mut d: V,
        l: Light,
        depth: u32,
        rng: &mut Rng,
    ) -> Result<V, Error> {
        let mut result = V::ZERO;
        let mut weight = V::ONE;
        let mut inside: Option<(u64, V)> = None;
        for bounce in 0..=depth {
            let Some(hit) = self.trace(o, d) else {
                if inside.is_some() {
                    return Err(Error::Medium);
                }
                return Ok(result + weight * l.sky);
            };
            if let Some((_, sigma)) = inside {
                weight = weight * sigma.map(|s| (-s * hit.distance).exp());
            }
            let enter = d.dot(hit.normal) < 0.;
            let n = if enter { hit.normal } else { -hit.normal };
            let p = o + d * hit.distance;
            let cos = (-d.dot(n)).clamp(0., 1.);
            let reflected = d + n * (2. * cos);
            match self.faces[hit.index].material {
                Material::Diffuse(a) => {
                    let cosine = n.dot(l.toward_sun);
                    if cosine > 0. && l.sun != V::ZERO && inside.is_none() {
                        let beam = self.sunlight(p + n * 1e-6, l.toward_sun)?;
                        result = result + weight * a * l.sun * beam * (cosine / PI)
                    }
                    weight = weight * a;
                    d = rng.cosine(n);
                }
                Material::Mirror(a) => {
                    weight = weight * a;
                    d = reflected
                }
                Material::Glass { ior, absorption } => {
                    if (enter && inside.is_some())
                        || (!enter && inside.map(|m| m.0) != Some(hit.id))
                    {
                        return Err(Error::Medium);
                    }
                    let (from, to) = if enter { (1., ior) } else { (ior, 1.) };
                    let (f, ct) = dielectric(cos, from, to)?;
                    // Sample the two delta lobes using their energy fractions.
                    // Relative radiance factors cancel across a complete air/glass/air path.
                    if let Some(ct) = ct.filter(|_| rng.sample() >= f) {
                        let eta = from / to;
                        d = d * eta + n * (eta * cos - ct);
                        inside = enter.then_some((hit.id, absorption));
                    } else {
                        d = reflected
                    }
                }
            }
            if bounce == depth || weight == V::ZERO {
                break;
            }
            d = d.unit().ok_or(Error::Ray)?;
            o = p + n * if d.dot(n) > 0. { 1e-6 } else { -1e-6 };
        }
        Ok(result)
    }
    pub fn render(&self, c: Camera, l: Light, s: Settings) -> Result<Frame, Error> {
        self.render_with(c, l, s, 1, &AtomicBool::new(false))
    }
    /// Use at most workers CPU threads, limited by available parallelism.
    /// Supply a fresh cancellation flag per call. Set it to true to discard
    /// the frame. All workers finish before the call returns.
    pub fn render_with(
        &self,
        c: Camera,
        mut l: Light,
        s: Settings,
        workers: usize,
        cancel: &AtomicBool,
    ) -> Result<Frame, Error> {
        if workers == 0 {
            return Err(Error::Settings);
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }

        let Settings {
            width,
            height,
            samples,
            max_bounces,
            seed,
        } = s;
        let count = u64::from(width) * u64::from(height);
        if count == 0 || count > 16777216 || samples == 0 || max_bounces > 128 {
            return Err(Error::Settings);
        }
        if !c.eye.all(f64::is_finite) || !(0. < c.vertical_fov_deg && c.vertical_fov_deg < 180.) {
            return Err(Error::Camera);
        }
        let f = c.forward.unit().ok_or(Error::Camera)?;
        let right = f.cross(c.up).unit().ok_or(Error::Camera)?;
        let up = right.cross(f);
        if ![l.sky, l.sun]
            .iter()
            .all(|v| v.all(|x| x >= 0. && x.is_finite()))
        {
            return Err(Error::Light);
        }
        l.toward_sun = l.toward_sun.unit().ok_or(Error::Light)?;
        let scale = (0.5 * c.vertical_fov_deg.to_radians()).tan();
        let mut linear = Vec::new();
        linear
            .try_reserve_exact(count as usize)
            .map_err(|_| Error::Allocation)?;
        linear.resize(count as usize, V::ZERO);
        let stop = AtomicBool::new(false);
        let draw = |offset: usize, pixels: &mut [V]| -> Result<(), Error> {
            for (local, destination) in pixels.iter_mut().enumerate() {
                let i = (offset + local) as u64;
                let x = (i % u64::from(width)) as f64;
                let y = (i / u64::from(width)) as f64;
                let mut rng = Rng(seed ^ i.wrapping_mul(0xd1342543de82ef95));
                let mut pixel = V::ZERO;
                for sample in 0..samples {
                    if sample % 16 == 0 {
                        if stop.load(Ordering::Relaxed) {
                            return Ok(());
                        }
                        if cancel.load(Ordering::Relaxed) {
                            return Err(Error::Cancelled);
                        }
                    }
                    let u = (2. * (x + rng.sample()) - width as f64) * scale / height as f64;
                    let v = (height as f64 - 2. * (y + rng.sample())) * scale / height as f64;
                    let ray = (f + right * u + up * v).unit().ok_or(Error::Ray)?;
                    pixel = pixel
                        + self.radiance(c.eye, ray, l, max_bounces, &mut rng)?
                            * (1. / samples as f64);
                }
                if !pixel.all(f64::is_finite) {
                    return Err(Error::NonFinite);
                }
                *destination = pixel;
            }
            Ok(())
        };
        let threads = if workers == 1 {
            1
        } else {
            workers
                .min(thread::available_parallelism().map_or(1, usize::from))
                .min(linear.len())
        };
        if threads == 1 {
            draw(0, &mut linear)?
        } else {
            let stride = linear.len().div_ceil(threads);
            thread::scope(|scope| {
                let mut jobs = Vec::new();
                let mut result = Ok(());
                for (index, chunk) in linear.chunks_mut(stride).enumerate() {
                    let draw = &draw;
                    let stop = &stop;
                    let job = thread::Builder::new().spawn_scoped(scope, move || {
                        let outcome = draw(index * stride, chunk);
                        if outcome.is_err() {
                            stop.store(true, Ordering::Relaxed)
                        }
                        outcome
                    });
                    match job {
                        Ok(handle) => jobs.push(handle),
                        Err(_) => {
                            stop.store(true, Ordering::Relaxed);
                            result = Err(Error::Worker);
                            break;
                        }
                    }
                }
                for job in jobs {
                    result = result.and(job.join().unwrap_or(Err(Error::Worker)));
                }
                result
            })?;
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        Ok(Frame {
            width,
            height,
            linear,
        })
    }
}
