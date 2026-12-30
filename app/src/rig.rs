//! Experiment-local geometry. Hand targets and both eyes share the same rigid transform.
use glam::{Quat, Vec3, vec3};
use protocol::{Board, Panel, Tile};
use std::f32::consts::TAU;

const SCALE: f32 = 0.88;

pub(super) struct Rig<'a> {
    pub b: &'a mut Board,
    turn: Quat,
}
impl<'a> Rig<'a> {
    pub fn new(b: &'a mut Board, spin: f32) -> Self {
        Self {
            b,
            turn: Quat::from_rotation_y(spin),
        }
    }
    pub fn map(&self, p: Vec3) -> Vec3 {
        vec3(-0.46, 0.08, -0.08) + self.turn * p * SCALE
    }
    pub fn ball(&mut self, p: Vec3, radius: f32, color: u32) {
        self.b.solids.push((self.map(p), radius * SCALE, color));
    }
    pub fn line(&mut self, a: Vec3, b: Vec3, color: u32) {
        if a != b {
            self.b.lines.push((self.map(a), self.map(b), color));
        }
    }
    pub fn face(&mut self, [a, b, c]: [Vec3; 3], color: u32) {
        let n = self.turn * (b - a).cross(c - a).normalize_or_zero();
        let k = 0.62 + 0.45 * n.dot(vec3(-0.48, 0.69, 0.54)).max(0.);
        let rgb = u32::from_be_bytes(color.to_be_bytes().map(|x| (x as f32 * k) as u8));
        self.b.faces.push(([a, b, c].map(|p| self.map(p)), rgb));
    }
    pub fn quad(&mut self, [a, b, c, d]: [Vec3; 4], color: u32) {
        self.face([a, b, c], color);
        self.face([a, c, d], color);
    }
    pub fn oriented(&mut self, p: Vec3, x: Vec3, y: Vec3, z: Vec3, color: u32) {
        let z = if x.cross(y).dot(z) < 0. { -z } else { z };
        for [u, v, w] in [[x, y, z], [y, z, x], [z, x, y]] {
            let corners = [-u - v, u - v, u + v, -u + v];
            self.quad(corners.map(|a| p + w + a), color);
            self.quad([-u - v, -u + v, u + v, u - v].map(|a| p - w + a), color);
        }
    }
    pub fn block(&mut self, p: Vec3, size: Vec3, color: u32) {
        self.oriented(
            p,
            Vec3::X * size.x * 0.5,
            Vec3::Y * size.y * 0.5,
            Vec3::Z * size.z * 0.5,
            color,
        );
    }
    pub fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, color: u32) {
        self.tube(a, b, radius, 0., color)
    }
    pub fn tube(&mut self, a: Vec3, b: Vec3, outer: f32, inner: f32, color: u32) {
        let axis = (b - a).normalize_or_zero();
        if axis == Vec3::ZERO || outer <= inner {
            return;
        }
        let x = axis.any_orthonormal_vector();
        let y = axis.cross(x);
        let sides = if outer >= 0.05 { 32 } else { 12 };
        let mut u = x;
        for i in 1..=sides {
            let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
            let v = c * x + s * y;
            let [p, q, r, t] = [a + outer * u, a + outer * v, b + outer * v, b + outer * u];
            self.quad([p, q, r, t], color);
            if inner > 0. {
                let [e, f, g, h] = [a + inner * u, a + inner * v, b + inner * v, b + inner * u];
                self.quad([e, h, g, f], color);
                self.quad([e, f, q, p], color);
                self.quad([h, t, r, g], color);
            } else {
                self.face([a, q, p], color);
                self.face([b, t, r], color);
            }
            u = v;
        }
    }
    pub fn arrow(&mut self, a: Vec3, b: Vec3, radius: f32, color: u32) {
        let n = (b - a).normalize_or_zero();
        if n == Vec3::ZERO {
            return;
        }
        let foot = b - n * (5. * radius).min(0.45 * a.distance(b));
        self.rod(a, foot, radius, color);
        let x = n.any_orthonormal_vector();
        let y = n.cross(x);
        let point = |j| {
            let (s, c) = (TAU * j as f32 / 10.).sin_cos();
            foot + (s * y + c * x) * (2.6 * radius)
        };
        for j in 0..10 {
            self.face([point(j), point(j + 1), b], color);
            self.face([point(j + 1), point(j), foot], color);
        }
    }
    pub fn label(&mut self, p: Vec3, width: f32, text: impl Into<String>, color: u32) {
        self.b.tiles.push(Tile {
            at: self.map(p),
            width: width * SCALE,
            height: 0.084,
            text: text.into(),
            action: None,
            color,
        });
    }
    pub fn handle(&mut self, p: Vec3, j: usize, color: u32) {
        self.b.tiles.push(Tile {
            at: self.map(p),
            width: 0.125,
            height: 0.125,
            text: String::new(),
            action: Some(Panel::Handle(j)),
            color,
        });
    }
}

// Common instrument vocabulary. Local front is +Z, all sizes in model-display units.
pub(super) fn point(p: [f64; 3]) -> Vec3 {
    Vec3::from_array(p.map(|u| u as f32))
}
pub(super) fn sample(f: &model::lab::Frame, name: &str) -> Option<f64> {
    f.readings.iter().find(|r| r.0 == name).map(|r| r.1)
}
pub(super) const STEEL: u32 = 0x63849f;
pub(super) const SLATE: u32 = 0x2d4d69;
pub(super) const INK: u32 = 0x10243b;
pub(super) const COPPER: u32 = 0xe99552;
pub(super) const X: Vec3 = Vec3::X;
pub(super) const Y: Vec3 = Vec3::Y;
pub(super) const Z: Vec3 = Vec3::Z;

impl Rig<'_> {
    pub fn dial(&mut self, p: Vec3, index: usize, angle: f32, color: u32) {
        self.rod(p - Z * 0.038, p, 0.091, STEEL);
        self.rod(p, p + Z * 0.009, 0.078, INK);
        for j in 0..12 {
            let v = Quat::from_rotation_z(j as f32 * TAU / 12.) * X;
            self.line(
                p + v * 0.064 + Z * 0.012,
                p + v * 0.078 + Z * 0.012,
                0xf6f7fa,
            );
        }
        let q = p + Z * 0.014;
        self.rod(
            q,
            q + Quat::from_rotation_z(angle) * X * 0.062,
            0.007,
            color,
        );
        self.handle(q + Z * 0.01, index, color);
    }
    pub fn rack(&mut self, y: f32, text: impl Into<String>, color: u32) {
        super::tile(self.b, 1.08, y, 1.08, text, None, color);
    }
}
