use std::ops::{Add, Mul, Neg, Sub};

/// Local metres for positions, linear RGB for colours.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V(pub f64, pub f64, pub f64);
impl V {
    pub const ZERO: Self = V(0., 0., 0.);
    pub const ONE: Self = V(1., 1., 1.);
    pub fn dot(self, b: Self) -> f64 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    pub fn cross(self, b: Self) -> Self {
        V(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }
    pub(crate) fn at(self, i: usize) -> f64 {
        [self.0, self.1, self.2][i]
    }
    pub(crate) fn map(self, f: impl Fn(f64) -> f64) -> Self {
        V(f(self.0), f(self.1), f(self.2))
    }
    pub(crate) fn all(self, f: impl Fn(f64) -> bool) -> bool {
        f(self.0) && f(self.1) && f(self.2)
    }
    pub(crate) fn unit(self) -> Option<Self> {
        let l = self.dot(self).sqrt();
        (l > 0. && l.is_finite()).then(|| self * (1. / l))
    }
}
impl Add for V {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        V(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        self + (-b)
    }
}
impl Neg for V {
    type Output = Self;
    fn neg(self) -> Self {
        self * (-1.)
    }
}
impl Mul<f64> for V {
    type Output = Self;
    fn mul(self, b: f64) -> Self {
        self.map(|v| v * b)
    }
}
impl Mul for V {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        V(self.0 * b.0, self.1 * b.1, self.2 * b.2)
    }
}
