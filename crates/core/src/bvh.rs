use crate::{Triangle, V};
const EPS: f64 = 1e-7;
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub distance: f64,
    pub id: u64,
    pub normal: V,
    pub index: usize,
}
pub(crate) struct Node {
    lo: V,
    hi: V,
    kind: Kind,
}
enum Kind {
    Leaf(Vec<usize>),
    Split(usize, Box<Node>, Box<Node>),
}
impl Node {
    pub fn build(ts: &[Triangle], ids: &mut [usize]) -> Self {
        let mut lo = V::ONE * f64::INFINITY;
        let mut hi = -lo;
        for &i in ids.iter() {
            for p in ts[i].vertices {
                lo = V(lo.0.min(p.0), lo.1.min(p.1), lo.2.min(p.2));
                hi = V(hi.0.max(p.0), hi.1.max(p.1), hi.2.max(p.2));
            }
        }
        let kind = if ids.len() <= 4 {
            Kind::Leaf(ids.to_vec())
        } else {
            let span = hi - lo;
            let axis = (0..3)
                .max_by(|&a, &b| span.at(a).total_cmp(&span.at(b)))
                .unwrap();
            let centroid = |i: usize| ts[i].vertices.iter().map(|p| p.at(axis)).sum::<f64>();
            let mid = ids.len() / 2;
            ids.select_nth_unstable_by(mid, |&a, &b| {
                centroid(a).total_cmp(&centroid(b)).then(a.cmp(&b))
            });
            let (a, b) = ids.split_at_mut(mid);
            Kind::Split(
                axis,
                Box::new(Self::build(ts, a)),
                Box::new(Self::build(ts, b)),
            )
        };
        Self { lo, hi, kind }
    }
    pub fn trace(&self, ts: &[Triangle], o: V, d: V, best: &mut Option<Hit>) {
        let mut near = EPS;
        // Slab division and triangle intersection can round a shared plane
        // differently. Pad only the pruning bound, never the actual hit test.
        let mut far = best.map_or(f64::INFINITY, |h| h.distance * (1. + 8. * f64::EPSILON));
        for i in 0..3 {
            let a = self.lo.at(i) - o.at(i);
            let b = self.hi.at(i) - o.at(i);
            let v = d.at(i);
            if v == 0. {
                if a > 0. || b < 0. {
                    return;
                }
                continue;
            }
            near = near.max((a / v).min(b / v));
            far = far.min((a / v).max(b / v));
            if near > far {
                return;
            }
        }
        match &self.kind {
            Kind::Split(axis, a, b) => {
                // Visit the likely nearer centroid range first. Both children
                // still test their bounds, including overlapping/tied faces.
                let (first, second) = if d.at(*axis) < 0. { (b, a) } else { (a, b) };
                first.trace(ts, o, d, best);
                second.trace(ts, o, d, best)
            }
            Kind::Leaf(ids) => {
                for &index in ids {
                    let t = ts[index];
                    let [a, b, c] = t.vertices;
                    let e = b - a;
                    let f = c - a;
                    let p = d.cross(f);
                    let det = e.dot(p);
                    if det == 0. {
                        continue;
                    }
                    let s = o - a;
                    let u = s.dot(p) / det;
                    if !(0. ..=1.).contains(&u) {
                        continue;
                    }
                    let q = s.cross(e);
                    let v = d.dot(q) / det;
                    if v < 0. || u + v > 1. {
                        continue;
                    }
                    let distance = f.dot(q) / det;
                    if distance > EPS
                        && distance.is_finite()
                        && best.is_none_or(|h| {
                            distance < h.distance || (distance == h.distance && index < h.index)
                        })
                    {
                        *best = Some(Hit {
                            distance,
                            id: t.id,
                            normal: e.cross(f).unit().unwrap(),
                            index,
                        });
                    }
                }
            }
        }
    }
}
