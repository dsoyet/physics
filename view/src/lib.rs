//! Bench space uses metres. Positive angle is toward +X.
//! Input and geometry share these locations for both eyes.
mod render;
mod scene;
use glam::{Vec3, vec3};
use protocol::{HZ, Params, Scene, Target, Target::*};
#[cfg(not(target_os = "android"))]
pub use render::upload_budget;
pub use render::{CLEAR, Renderer, displayable, stereo::Stereo};
use std::f32::consts::PI;

const PIVOT: Vec3 = vec3(-0.555, 0.55, 0.);
const RULER: f32 = -1.493;
const PANEL: f32 = 1.006;
const GRAPH: f32 = 0.27;
const WIDTH: f32 = 1.08;
const Z: f32 = 0.020;
const BUTTONS: [Target; 14] = [
    Gravity, Gate, Pause, Step, Slow, Keep, Reset, Recenter, Trail, Theory, Export, Restore,
    Example, Exit,
];
const COL: f32 = 0.414;

fn pendulum(length: f64, theta: f64) -> Vec3 {
    PIVOT + vec3(theta.sin() as f32, -theta.cos() as f32, 0.) * length as f32
}
pub fn ball(p: Params) -> Vec3 {
    pendulum(p.length_m, p.angle_rad)
}
pub fn knob(p: Params) -> Vec3 {
    vec3(RULER, PIVOT.y - p.length_m as f32, 0.)
}
pub fn angle(point: Vec3) -> f64 {
    let relative = point - PIVOT;
    let a = relative.x.atan2(-relative.y).to_degrees() as f64;
    match a.abs() {
        x if x >= 57. => 60.,
        x if (2.0..=8.0).contains(&x) => 5.,
        _ => a.abs(),
    }
    .to_radians()
        * a.signum()
}
pub fn length(point: Vec3) -> f64 {
    match PIVOT.y - point.y {
        y if y < 0.375 => 0.25,
        y if y < 0.75 => 0.5,
        _ => 1.,
    }
}

fn duration(scene: &Scene) -> f64 {
    scene.b.history.len().saturating_sub(1) as f64 / HZ as f64
}
// Keep individual cycles resolved on long runs. The thin rail below the
// plot always navigates the entire recording, including earlier windows.
fn window(s: &Scene) -> (f64, f64) {
    let end = duration(s).max(1.);
    let now = s.b.now.tick as f64 / HZ as f64;
    let start = ((now / 24.).floor() * 24.).min(end - 24.).max(0.);
    (start, (start + 24.).min(end))
}
fn graph_x(s: &Scene, t: f64) -> f32 {
    let (a, b) = window(s);
    PANEL + WIDTH * (((t - a) / (b - a)) as f32 - 0.5)
}
pub fn seek(s: &Scene, p: Vec3) -> f64 {
    let f = ((p.x - PANEL) / WIDTH + 0.5).clamp(0., 1.) as f64;
    let (a, b) = if p.y < GRAPH - 0.15 {
        (0., duration(s))
    } else {
        window(s)
    };
    (a + f * (b - a)).min(duration(s))
}

pub fn center(s: &Scene, t: Target) -> Vec3 {
    match t {
        PanelAction(k) => {
            s.board
                .unwrap()
                .tiles
                .iter()
                .find(|b| b.action == Some(k))
                .unwrap()
                .at
        }
        Ball => ball(s.b.params),
        Length => knob(s.b.params),
        Guess(n) => vec3(0.75 + 0.255 * (n as f32).log2(), -0.467, Z),
        Seek(t) => vec3(
            PANEL + WIDTH * ((t / duration(s).max(1. / HZ as f64)) as f32 - 0.5),
            GRAPH - 0.176,
            Z,
        ),
        Mark(i) => {
            let e = s.b.events[i];
            vec3(graph_x(s, e.time_s), GRAPH, Z + 0.012)
        }
        Delete => vec3(-1.449, -0.86, 0.162),
        _ => {
            let index = BUTTONS.iter().position(|x| *x == t).unwrap();
            let row = index / 7;
            let x = index % 7;
            vec3(
                (x as f32 - 3.) * COL + 0.207,
                -0.701 - row as f32 * 0.159,
                0.162,
            )
        }
    }
}

fn gate(s: &Scene) -> Vec3 {
    pendulum(s.b.params.length_m, 0.) - Vec3::Y * 0.118
}

// Front apron shared with the opaque render pass.
const APRON: Vec3 = vec3(0., -0.79, 0.15);
const APRON_SIZE: (f32, f32) = (3.44, 0.337);

fn inside(offset: Vec3, w: f32, h: f32, r: f32) -> bool {
    let q = offset.truncate().abs() - glam::vec2(w, h) * 0.5 + glam::Vec2::splat(r);
    q.max(glam::Vec2::ZERO).length_squared() <= r * r
}

fn blocked(s: &Scene, o: Vec3, p: Vec3) -> bool {
    let dir = p - o;
    let covers = |c: Vec3, w, h, r| {
        if c.z <= p.z + 0.0001 || c.z >= o.z {
            return false;
        }
        inside(o + dir * ((c.z - o.z) / dir.z) - c, w, h, r)
    };
    if !s.board.is_some_and(|b| b.replace) && covers(APRON, APRON_SIZE.0, APRON_SIZE.1, 0.) {
        return true;
    }
    let Some(board) = s.board else { return false };
    if board
        .tiles
        .iter()
        .any(|t| t.action.is_some() && !t.text.is_empty() && covers(t.at, t.width, t.height, 0.018))
    {
        return true;
    }
    for &([a, b, c], _) in &board.faces {
        if a.z.max(b.z).max(c.z) <= p.z {
            continue;
        }
        let e = b - a;
        let f = c - a;
        let h = dir.cross(f);
        let det = e.dot(h);
        if det.abs() < 1e-10 {
            continue;
        }
        let d = o - a;
        let u = d.dot(h) / det;
        let q = d.cross(e);
        let v = dir.dot(q) / det;
        if u >= 0. && v >= 0. && u + v <= 1. && (0.0..0.99999).contains(&(q.dot(f) / det)) {
            return true;
        }
    }
    board.solids.iter().any(|&(center, r, _)| {
        let t = ((center - o).dot(dir) / dir.length_squared()).clamp(0., 1.);
        (o + t * dir).distance_squared(center) < r * r
    })
}

/// World-space eye projections are supplied by OpenXR before handling input.
pub fn visible(s: &Scene, p: Vec3, views: [(glam::Mat4, Vec3); 2]) -> bool {
    views.into_iter().all(|(m, eye)| {
        let q = m * p.extend(1.);
        q.w > 0.
            && q.x.abs() < q.w
            && q.y.abs() < q.w
            && q.z > 0.
            && q.z < q.w
            && !blocked(s, eye, p)
    })
}

/// Hit the nearest visible handle, button or chart on its drag plane.
pub fn hit(s: &Scene, o: Vec3, d: Vec3) -> Option<(Target, Vec3)> {
    if d.z >= -1e-5 {
        return None;
    }
    let point = |z: f32| o + d * ((z - o.z) / d.z);
    let mut best = None;
    let mut nearest = f32::INFINITY;
    let mut check = |t, c: Vec3, w: f32, h: f32| {
        let p = point(c.z);
        let r = match t {
            PanelAction(_) => 0.018,
            Delete => 0.021,
            _ if BUTTONS.contains(&t) => 0.021,
            _ => 0.,
        };
        if o.z > c.z && o.z - c.z < nearest && inside(p - c, w, h, r) && !blocked(s, o, p) {
            best = Some((t, p));
            nearest = o.z - c.z;
        }
    };
    if let Some(board) = s.board {
        for tile in &board.tiles {
            if let Some(k) = tile.action {
                check(PanelAction(k), tile.at, tile.width, tile.height);
            }
        }
        if board.replace {
            return best;
        }
    }
    if s.ready {
        check(Ball, ball(s.b.params), 0.177, 0.162);
        check(Length, knob(s.b.params), 0.18, 0.136);
        for n in [1, 2, 4] {
            let t = Guess(n);
            check(t, center(s, t), 0.248, 0.113);
        }
    }
    check(Gate, gate(s), 0.23, 0.08);
    for t in BUTTONS {
        check(t, center(s, t), COL - 0.024, 0.122);
    }
    check(Delete, center(s, Delete), COL - 0.024, 0.122);
    if duration(s) > 0. {
        let (start, end) = window(s);
        let p = point(Z + 0.012);
        if (GRAPH - p.y).abs() < 0.060
            && let Some((i, _)) =
                s.b.events
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| (start..=end).contains(&e.time_s))
                    .map(|(i, e)| (i, (p.x - graph_x(s, e.time_s)).abs()))
                    .filter(|(_, dist)| *dist < 0.041)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
        {
            check(Mark(i), center(s, Mark(i)), 0.084, 0.122);
        }
        check(
            Seek(seek(s, point(Z))),
            vec3(PANEL, GRAPH - 0.02, Z),
            WIDTH + 0.065,
            0.40,
        );
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::{Event, Snapshot, Track};

    #[test]
    fn anchors_round_trip_and_markers_take_priority_over_curve() {
        // Synthetic P01 snapshots, not captured frames or measured times.
        let p = Params::default();
        let series = [Snapshot::default(); 241];
        let marks = [Event {
            run_id: 1,
            sample_id: 1,
            tick: 61,
            time_s: 0.2509,
            negative: true,
        }];
        let mut s = Scene {
            board: None,
            b: Track {
                params: p,
                now: series[0],
                history: &[],
                events: &[],
                gate: false,
                period: None,
                prediction: 1.,
            },
            a: None,
            ready: true,
            paused: false,
            reviewing: false,
            slow: false,
            example: false,
            trail: true,
            theory: false,
            guess: None,
            selected: [None, None],
            message: "",
            hover: None,
            held: None,
            ray: None,
            scale: 0.62,
            left: false,
        };
        let shot = |scene: &Scene, t| {
            let eye = vec3(0., 0.16, 2.0);
            hit(scene, eye, (center(scene, t) - eye).normalize())
                .unwrap()
                .0
        };
        for t in BUTTONS
            .into_iter()
            .chain([Delete, Guess(1), Guess(2), Guess(4)])
        {
            assert_eq!(shot(&s, t), t);
        }
        for length_m in [0.25, 0.5, 1.] {
            for deg in [-60f64, 5., 60.] {
                let p = Params {
                    length_m,
                    angle_rad: deg.to_radians(),
                    ..p
                };
                s.b.params = p;
                assert_eq!(shot(&s, Ball), Ball);
                assert_eq!(shot(&s, Length), Length);
                assert_eq!(length(knob(p)), length_m);
                assert_eq!(angle(ball(p)), p.angle_rad);
                assert!((ball(p).distance(PIVOT) - length_m as f32).abs() < 1e-6);
            }
        }
        s.ready = false;
        s.b.history = &series;
        s.b.events = &marks;
        assert_eq!(shot(&s, Mark(0)), Mark(0));
        assert!(matches!(shot(&s,Seek(0.51)),Seek(t) if (t-0.51).abs()<1e-5));
    }
}
