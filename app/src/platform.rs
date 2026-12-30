//! The fixed XR runtime owns the frame loop, Vulkan queue and both eye targets.
#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
mod metrics;

use glam::{Mat4, Quat};
use std::time::{Duration, Instant};

fn head(eyes: [Mat4; 2]) -> Mat4 {
    let center = (eyes[0].w_axis + eyes[1].w_axis).truncate() * 0.5;
    let back = eyes[0].z_axis + eyes[1].z_axis;
    let yaw = if back.x.hypot(back.z) > 0.001 {
        back.x.atan2(back.z)
    } else {
        // Looking straight down or up: use the baseline for the heading.
        let right = eyes[1].w_axis - eyes[0].w_axis;
        (-right.z).atan2(right.x)
    };
    Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), center)
}

pub(super) fn projection(eye: Mat4, [left, right, down, up]: [f32; 4]) -> Mat4 {
    let n = 0.03;
    Mat4::frustum_rh(
        n * left.tan(),
        n * right.tan(),
        n * down.tan(),
        n * up.tan(),
        n,
        60.,
    ) * eye.inverse()
}

#[derive(Default)]
struct Window {
    warm: Option<Instant>,
    start: Option<Instant>,
    refresh_revision: u64,
}

#[derive(Debug, PartialEq)]
enum Phase {
    Warmup,
    Record(Duration),
    Finished,
    Invalid,
}

impl Window {
    fn tick(&mut self, now: Instant, active: bool, revision: u64) -> Phase {
        if !active || self.refresh_revision != revision {
            if self.start.is_some() {
                return Phase::Invalid;
            }
            self.warm = None;
            self.refresh_revision = revision;
            if !active {
                return Phase::Warmup;
            }
        }
        if now.duration_since(*self.warm.get_or_insert(now)) < Duration::from_secs(10) {
            return Phase::Warmup;
        }
        let elapsed = now.duration_since(*self.start.get_or_insert(now));
        if elapsed < Duration::from_secs(60) {
            Phase::Record(elapsed)
        } else {
            Phase::Finished
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn stationary_bench_has_binocular_disparity_and_independent_frusta() {
        let eyes = [-0.032, 0.032].map(|x| Mat4::from_translation(Vec3::new(x, 1.2, 0.)));
        let anchor = head(eyes);
        let target = anchor.transform_point3(Vec3::NEG_Z);
        let [l, r] = eyes.map(|eye| projection(eye, [-0.8, 0.8, -0.8, 0.8]).project_point3(target));
        assert!(l.x > 0. && r.x < 0. && (l.x + r.x).abs() < 1e-6);
        assert!((0.0..1.).contains(&l.z) && l.y == r.y);
        let fov = [-0.7_f32, 0.9, -0.6, 0.8];
        let vp = projection(eyes[0], fov);
        for (angle, x) in [(fov[0], -1.), (fov[1], 1.)] {
            let edge = eyes[0].transform_point3(Vec3::new(angle.tan(), 0., -1.));
            assert!((vp.project_point3(edge).x - x).abs() < 1e-5);
        }
    }

    #[test]
    fn intervals_are_half_open_and_focus_or_refresh_changes_invalidate_the_window() {
        let mut w = Window::default();
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        assert_eq!(w.tick(t, true, 0), Phase::Warmup);
        assert_eq!(w.tick(at(9), false, 0), Phase::Warmup);
        assert_eq!(w.tick(at(11), true, 0), Phase::Warmup);
        assert_eq!(w.tick(at(21), true, 0), Phase::Record(Duration::ZERO));
        assert_eq!(
            w.tick(at(80), true, 0),
            Phase::Record(Duration::from_secs(59))
        );
        assert_eq!(w.tick(at(81), true, 0), Phase::Finished);
        assert_eq!(w.tick(at(81), false, 0), Phase::Invalid);
        assert_eq!(w.tick(at(81), true, 1), Phase::Invalid);
    }
}
