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
    /// Draw a real two-stop fitting. Callers attach the component to the
    /// returned position. The grip face must be in front of that component.
    pub fn slide(&mut self, g: &super::Gallery, id: u8, a: Vec3, b: Vec3, color: u32) -> Vec3 {
        let at_b = g.mounted & (1u32 << id) != 0;
        let progress = if let Some((_, u)) = g.fitting.filter(|(k, _)| *k == id) {
            u
        } else if at_b {
            1.
        } else {
            0.
        };
        let grip = a.lerp(b, progress);
        self.b.mounts.push((id, self.map(a), self.map(b)));
        self.socket(grip, Panel::Mount(id), color);
        let dest = if at_b { a } else { b };
        if g.fitting.is_some_and(|(k, _)| k == id) {
            for j in 0..6 {
                self.line(
                    grip.lerp(dest, j as f32 / 6.),
                    grip.lerp(dest, (j as f32 + 0.4) / 6.),
                    color,
                );
            }
            self.tube(
                dest - Vec3::Z * 0.012,
                dest - Vec3::Z * 0.007,
                0.055,
                0.049,
                color,
            );
        }
        grip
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

/// Aiming diagnostics only. A successful ray test cannot approve a picture.
#[cfg(all(test, not(feature = "scripted")))]
#[test]
#[ignore = "Check reach and visibility of all apparatus handles before exporting"]
fn rig_handles() {
    use protocol::Target::PanelAction;
    let mut lab = crate::Lab::new(std::env::temp_dir().join("physics-rig-handles"), false);
    let matrix = lab.placement.matrix();
    let inv = matrix.inverse();
    let eyes =
        crate::silent::quality::eyes(false).map(|(vp, e)| (vp * matrix, inv.transform_point3(e)));
    let mut failures = Vec::new();
    let mut all = 0;
    for (i, (id, _)) in model::lab::CATALOG.iter().enumerate().skip(1) {
        lab.panel(Panel::Open(i));
        assert_eq!(lab.gallery.index, i);
        for stage in ["start", "end"] {
            if stage == "end" {
                lab.gallery.playing = true;
                assert!(lab.gallery.advance(10_000_000_000));
            }
            lab.rebuild();
            let scene = lab.scene();
            let mut found = false;
            for tile in &lab.board.tiles {
                let Some(action @ Panel::Handle(j)) = tile.action else {
                    continue;
                };
                let target = PanelAction(action);
                let is_export = stage == "end" && j == usize::from(i == 2) && !found;
                found |= is_export;
                let visible = view::visible(&scene, tile.at, eyes);
                let hits = [0, 1].map(|side| {
                    let (o, d) = crate::script::aimed(&lab, tile.at, side, false)
                        .aim
                        .unwrap();
                    view::hit(
                        &scene,
                        inv.transform_point3(o),
                        inv.transform_vector3(d).normalize(),
                    )
                    .map(|hit| hit.0)
                });
                all += 1;
                if !visible || hits != [Some(target); 2] {
                    let fail = is_export && (!visible || hits[1] != Some(target));
                    eprintln!(
                        "{} {id} {stage} h{j} visible={visible} hits={hits:?} {:?}",
                        if fail { "EXPORT" } else { "AIM" },
                        tile.at
                    );
                    failures.push((id, j, stage));
                }
            }
            if stage == "end" && !found {
                eprintln!("EXPORT {id} missing");
                failures.push((id, usize::MAX, stage));
            }
        }
        lab.panel(Panel::Menu);
    }
    eprintln!("{all} handles, {} diagnostic failures", failures.len());
    assert!(failures.is_empty());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gallery::Gallery;
    use model::lab::MINT;

    fn frame(i: usize, tick: u64) -> (Gallery, Board) {
        let mut g = Gallery::default();
        assert!(g.enter(i, i as u64));
        let run = g.runs.get_mut(&i).unwrap();
        run.tick = tick;
        run.measure().unwrap();
        let data = serde_json::to_string(run).unwrap();
        let saved = model::lab::Recipe::restore(&data).unwrap();
        assert_eq!(&saved, run);
        g.cursor = Some(tick);
        assert!(g.refresh());
        let mut b = Board::default();
        g.bench(&mut b, "");
        (g, b)
    }
    fn local(p: Vec3) -> Vec3 {
        (p - vec3(-0.46, 0.08, -0.08)) / SCALE
    }
    fn handle(b: &Board, k: usize) -> Vec3 {
        local(
            b.tiles
                .iter()
                .find(|t| t.action == Some(Panel::Handle(k)))
                .unwrap()
                .at,
        )
    }
    #[test]
    fn projectile_and_orbit_follow_the_same_clock_as_their_samples() {
        let (g, b) = frame(1, 300);
        let release = Quat::from_rotation_x(0.32) * Quat::from_rotation_y(-0.49);
        let position = release.inverse() * local(b.solids[b.solids.len() - 2].0);
        assert!(((position.x + 0.72) / 0.48 - 0.25).abs() < 1e-6);
        assert!(((position.y + 0.48) / 0.5 - (1. - 4.905 * 0.25_f32.powi(2))).abs() < 1e-6);
        assert_eq!(g.runs[&1].samples[0].readings[1].1, 0.25);
        let (g, b) = frame(5, 270);
        let orbit = &g.runs[&5];
        let at = |tick| point(orbit.frame(tick).unwrap().balls[1].0);
        let tangent = (at(271) - at(269)).normalize();
        let tip = handle(&b, 0) - Z * 0.065;
        let delta = tip - at(270);
        assert!(delta.normalize().dot(tangent) > 0.99999);
        assert!((delta.length() * 10. - orbit.samples[0].readings[0].1 as f32).abs() < 1e-5);
    }
    #[test]
    fn singular_flux_stops_samples_and_the_basis_selector_has_its_own_space() {
        let (mut g, _) = frame(25, 510);
        assert!(sample(&g.frame, "总通量").is_some());
        let old = g.runs[&25].clone();
        g.comparisons.insert(25, old.clone());
        g.runs.insert(25, old.branch(130, 510, 0, 0.4).unwrap());
        g.cursor = None;
        assert!(g.refresh());
        let mut b = Board::default();
        g.bench(&mut b, "");
        assert!(sample(&g.frame, "总通量").is_none());
        assert!(b.tiles.iter().any(|t| t.text.contains("奇点")));
        let (g, b) = frame(63, 3);
        assert!(handle(&b, 0).truncate().distance(handle(&b, 1).truncate()) > 0.5);
        assert!(sample(&g.frame, "原始长度").unwrap() > 1.);
        let fit = local(b.solids.iter().find(|s| s.2 == MINT).unwrap().0);
        assert!((fit.distance(X * 0.14) - 0.3).abs() < 1e-6);
    }
    #[test]
    fn induction_and_clock_event_anchors_match_the_selected_tick() {
        let (g, b) = frame(24, 600);
        // The probe is in front of the magnet. Undo the whole apparatus yaw
        // before comparing its coordinate with the coil centre in local space.
        let yaw = crate::gallery::electromagnetism::yaw(&g);
        let magnet = Quat::from_rotation_y(-yaw) * handle(&b, 3);
        assert!(magnet.x.abs() < 1e-6);
        assert!(sample(&g.frame, "开路电压").unwrap().abs() < 5e-5);
        assert!((sample(&g.frame, "单匝磁通").unwrap() - 0.0001).abs() < 1e-10);
        let (g, b) = frame(64, 300);
        let clock = sample(&g.frame, "车载钟").unwrap();
        assert!((clock - 2.).abs() < 1e-10);
        for expected in [0.47, -0.199] {
            assert!(
                b.solids
                    .iter()
                    .any(|&(p, _, c)| c == MINT && (local(p).y - expected).abs() < 1e-6)
            );
        }
    }
}
