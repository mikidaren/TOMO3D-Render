//! Standalone CPU light transport. Units are metres and linear RGB.
#![forbid(unsafe_code)]
mod bvh;
mod math;
mod render;
pub use bvh::Hit;
pub use math::V;
pub use render::{Camera, Frame, Light, Settings};

#[derive(Clone, Copy, Debug)]
pub enum Material {
    Diffuse(V),
    Mirror(V),
    /// Closed, outward wound, disjoint volumes. Absorption in inverse metres.
    Glass {
        ior: f64,
        absorption: V,
    },
}
#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub id: u64,
    pub vertices: [V; 3],
    pub material: Material,
}
#[derive(Debug, PartialEq)]
pub enum Error {
    Geometry,
    Material,
    Ray,
    Camera,
    Settings,
    Light,
    Medium,
    NonFinite,
    Allocation,
    Cancelled,
    Worker,
}
pub struct Scene {
    faces: Vec<Triangle>,
    root: Option<bvh::Node>,
}
impl Scene {
    pub fn new(faces: Vec<Triangle>) -> Result<Self, Error> {
        for t in &faces {
            let [a, b, c] = t.vertices;
            if !t.vertices.iter().all(|p| p.all(f64::is_finite))
                || (b - a).cross(c - a).unit().is_none()
            {
                return Err(Error::Geometry);
            }
            let valid = match t.material {
                Material::Diffuse(v) | Material::Mirror(v) => v.all(|x| (0. ..=1.).contains(&x)),
                Material::Glass { ior, absorption } => {
                    (1. ..=4.).contains(&ior) && absorption.all(|x| x.is_finite() && x >= 0.)
                }
            };
            if !valid {
                return Err(Error::Material);
            }
        }
        let root = (!faces.is_empty())
            .then(|| bvh::Node::build(&faces, &mut (0..faces.len()).collect::<Vec<_>>()));
        Ok(Self { faces, root })
    }
    fn trace(&self, o: V, d: V) -> Option<Hit> {
        let mut hit = None;
        self.root.as_ref()?.trace(&self.faces, o, d, &mut hit);
        hit
    }
    pub fn intersect(&self, o: V, d: V) -> Result<Option<Hit>, Error> {
        if !o.all(f64::is_finite) {
            return Err(Error::Ray);
        }
        Ok(self.trace(o, d.unit().ok_or(Error::Ray)?))
    }
}

/// Unpolarized Fresnel power and transmitted cosine. None means total internal reflection.
pub fn dielectric(cos_i: f64, from: f64, to: f64) -> Result<(f64, Option<f64>), Error> {
    if ![from, to].iter().all(|n| (1. ..=4.).contains(n)) || !(0. ..=1.).contains(&cos_i) {
        return Err(Error::Material);
    }
    if from == to {
        return Ok((0., Some(cos_i)));
    }
    let sin2 = (from / to).powi(2) * (1. - cos_i * cos_i);
    if sin2 >= 1. {
        return Ok((1., None));
    }
    let ct = (1. - sin2).sqrt();
    let rs = (from * cos_i - to * ct) / (from * cos_i + to * ct);
    let rp = (to * cos_i - from * ct) / (to * cos_i + from * ct);
    Ok(((rs * rs + rp * rp) * 0.5, Some(ct)))
}
