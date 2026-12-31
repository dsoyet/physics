//! Host hand samples and colour readback. No alternate geometry or labels.
use super::*;
use model::lab::CATALOG;
use protocol::{Hand, Panel as P, Target::*};
use serde_json::json;
use std::path::Path;
#[path = "quality_cosmos.rs"]
mod cosmos;
#[path = "quality_hom.rs"]
mod hom;
#[path = "quality_matter.rs"]
mod matter;
#[path = "quality_transport.rs"]
mod transport;
const W: u32 = 1680;
const H: u32 = 1760;
// FOV and target size from the 23ccf10 Quest catalog session. Simulated poses.
const FOV: [[f32; 4]; 2] = [
    [-0.94247776, 0.6981317, -0.9599311, 0.7679449],
    [-0.6981317, 0.94247776, -0.9599311, 0.7679449],
];
pub(crate) fn eyes(near: bool) -> [(Mat4, Vec3); 2] {
    std::array::from_fn(|i| {
        let p = Vec3::new(if i == 0 { -0.032 } else { 0.032 }, 0., 0.)
            + if near {
                Vec3::new(-0.41, -0.12, -0.43)
            } else {
                Vec3::ZERO
            };
        (platform::projection(Mat4::from_translation(p), FOV[i]), p)
    })
}
fn send(l: &mut Lab, h: Hand, side: usize) {
    let mut input = Input {
        focused: true,
        head: Mat4::IDENTITY,
        time_ns: l.now,
        ..Default::default()
    };
    input.hands[side] = h;
    l.frame(input);
}
fn aim(l: &mut Lab, t: Target, side: usize) -> Vec3 {
    let p = view::center(&l.scene(), t);
    send(l, script::aimed(l, p, side, false), side);
    assert_eq!(l.controls.hover, Some(t), "at {p:?} in {}", l.gallery.index);
    p
}
fn click(l: &mut Lab, t: Target, side: usize) {
    let p = aim(l, t, side);
    for down in [true, false] {
        send(l, script::aimed(l, p, side, down), side)
    }
}
fn press(l: &mut Lab, k: P) {
    click(l, PanelAction(k), 1)
}
fn start(dir: &Path) -> Lab {
    let mut l = Lab::new(dir.into(), false);
    l.views = Some(eyes(false));
    send(&mut l, Hand::default(), 0);
    assert!(l.gallery.menu && l.gallery.runs.is_empty() && l.exp.b.is_none());
    l
}

#[test]
fn scrub_cancellation_preserves_capture_and_clock() {
    let mut l = start(&std::env::temp_dir().join("physics-rewind"));
    press(&mut l, P::Domain(6));
    press(&mut l, P::Open(48));
    press(&mut l, P::Skip);
    press(&mut l, P::Sample);
    let original = l.gallery.runs[&48].clone();
    let t = PanelAction(P::Rewind);
    let p = aim(&mut l, t, 0);
    for pos in [p, p - Vec3::X * 0.55] {
        let h = script::aimed(&l, pos, 0, true);
        send(&mut l, h, 0)
    }
    assert_eq!(l.gallery.cursor, Some(original.tick / 2));
    assert_eq!(l.gallery.frame, original.frame(original.tick / 2).unwrap());
    send(&mut l, Hand::default(), 0);
    assert_eq!(l.gallery.cursor, None);
    assert_eq!(l.gallery.runs[&48], original);
    assert_eq!(l.gallery.frame, original.frame(original.tick).unwrap());
    let p = aim(&mut l, t, 1);
    drag(&mut l, t, p - Vec3::X * 0.825, |_| {});
    assert_eq!(l.gallery.cursor, Some(original.tick / 4));
    assert_eq!(l.gallery.runs[&48], original);
}

#[test]
fn let_go_outside_socket_and_lost_tracking_do_not_latch() {
    let mut l = start(&std::env::temp_dir().join("physics-fitting-cancel"));
    press(&mut l, P::Domain(1));
    press(&mut l, P::Open(14));
    let before = l.gallery.runs[&14].clone();
    let &(_, a, b) = l.board.mounts.iter().find(|r| r.0 == 0).unwrap();
    let grip = PanelAction(P::Mount(0));
    drag(&mut l, grip, a.lerp(b, 0.3), |_| {});
    assert_eq!(l.gallery.mounted, 0);
    aim(&mut l, grip, 0);
    for dest in [a, b] {
        let hand = script::aimed(&l, dest, 0, true);
        send(&mut l, hand, 0);
    }
    send(&mut l, Hand::default(), 0);
    assert_eq!(l.gallery.fitting, None);
    assert_eq!(l.gallery.mounted, 0);
    assert_eq!(l.gallery.runs[&14], before);
}

#[test]
fn routes_and_occlusion() {
    let mut l = start(&std::env::temp_dir().join("physics-navigation"));
    for i in 0..96 {
        let side = i % 2;
        click(&mut l, PanelAction(P::Domain(i / 8)), side);
        click(&mut l, PanelAction(P::Open(i)), side);
        assert!(!l.gallery.menu && l.gallery.index == i);
        click(&mut l, PanelAction(P::Menu), side);
        assert!(l.gallery.menu);
    }
    press(&mut l, P::Domain(0));
    press(&mut l, P::Open(0));
    for (k, delta) in [(P::Next, 1), (P::Previous, 95)] {
        for i in 1..=96 {
            click(&mut l, PanelAction(k), i % 2);
            assert_eq!(l.gallery.index, i * delta % 96)
        }
    }
    let menu = PanelAction(P::Menu);
    let old = Vec3::new(-1.45, -0.70, 0.09);
    l.board
        .tiles
        .iter_mut()
        .find(|t| t.action == Some(P::Menu))
        .unwrap()
        .at = old;
    assert_eq!(view::center(&l.scene(), menu), old);
    assert_eq!(view::hit(&l.scene(), old + Vec3::Z, Vec3::NEG_Z), None);
    let m = l.placement.matrix();
    let local = eyes(false).map(|(vp, e)| (vp * m, m.inverse().transform_point3(e)));
    assert!(!view::visible(&l.scene(), old, local));
    l.rebuild();
    let p = view::center(&l.scene(), menu);
    assert!(view::visible(&l.scene(), p, local));
    let mut clipped = local;
    clipped[0].0 = Mat4::from_translation(Vec3::X * 3.) * local[0].0;
    assert!(!view::visible(&l.scene(), p, clipped));
    let q = p.lerp(local[0].1, 0.5);
    l.board.solids.push((q, 0.008, 0xffffff));
    assert!(!view::visible(&l.scene(), p, local));
    l.rebuild();
    press(&mut l, P::Menu);
    for (term, i) in [("单摆", 0), ("QO-08", 63)] {
        press(&mut l, P::Search);
        for c in term.chars() {
            for _ in 0..32 {
                if l.board.tiles.iter().any(|t| t.action == Some(P::Key(c))) {
                    break;
                }
                press(&mut l, P::Page);
            }
            press(&mut l, P::Key(c));
        }
        press(&mut l, P::Open(i));
        assert_eq!(l.gallery.index, i);
        press(&mut l, P::Menu);
        assert!(l.board.tiles.iter().any(|t| t.text.contains(term)));
        press(&mut l, P::Search);
    }
}

fn drag(l: &mut Lab, t: Target, to: Vec3, mut preview: impl FnMut(&Lab)) {
    let from = aim(l, t, 1);
    for p in [from, to] {
        send(l, script::aimed(l, p, 1, true), 1)
    }
    preview(l);
    send(l, script::aimed(l, to, 1, false), 1);
}
fn fit_mount(l: &mut Lab, id: u8, stage: &str, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let before = l.gallery.runs[&l.gallery.index].clone();
    let &(_, a, b) = l.board.mounts.iter().find(|t| t.0 == id).unwrap();
    let target = PanelAction(P::Mount(id));
    let flag = 1u32 << id;
    let was = l.gallery.mounted;
    let (a, b) = if was & flag == 0 { (a, b) } else { (b, a) };
    aim(l, target, 1);
    for p in [a, a.lerp(b, 0.55), b] {
        send(l, script::aimed(l, p, 1, true), 1);
        if p != a && p != b {
            snap(
                l,
                &format!("{stage}-moving"),
                "move the fitting between its two stops",
            );
        }
    }
    send(l, script::aimed(l, b, 1, false), 1);
    assert_eq!(l.gallery.mounted, was ^ flag, "mount {id} not latched");
    assert_eq!(l.gallery.runs[&l.gallery.index], before);
    snap(l, stage, "latch the fitting without creating measurements");
}
fn pendulum(l: &mut Lab, snap: &mut impl FnMut(&Lab, &str, &str)) {
    click(l, Ball, 1);
    click(l, Gate, 1);
    l.exp.b.as_mut().unwrap().advance(5400);
    click(l, Keep, 1);
    click(l, Reset, 1);
    drag(
        l,
        Length,
        view::knob(Params {
            length_m: 1.,
            ..Default::default()
        }),
        |l| {
            snap(l, "action", "drag buckle to 1 m");
            snap(l, "near", "buckle from left");
        },
    );
    click(l, Ball, 1);
    click(l, Gate, 1);
    l.exp.b.as_mut().unwrap().advance(482);
    l.rebuild();
    snap(
        l,
        "synchronous",
        "5 degrees both arms, two short periods vs one long",
    );
    l.exp.b.as_mut().unwrap().advance(4918);
    click(l, Keep, 1);
    click(l, Reset, 1);
    drag(
        l,
        Ball,
        view::ball(Params {
            length_m: 1.,
            angle_rad: 60f64.to_radians(),
            ..Default::default()
        }),
        |l| snap(l, "arc", "hold ball at 60 degrees"),
    );
    assert_eq!(l.exp.track().params.angle_rad, 60f64.to_radians());
    click(l, Gate, 1);
    if !l.theory {
        click(l, Theory, 1);
    }
    press(l, P::Energy);
    snap(l, "before", "release from rest");
    l.exp.b.as_mut().unwrap().advance(129);
    l.rebuild();
    snap(l, "middle", "first crossing");
    l.exp.b.as_mut().unwrap().advance(129);
    l.rebuild();
    snap(l, "after", "nearest tick before turning point");
    l.exp.b.as_mut().unwrap().advance(1);
    l.rebuild();
    let (time, k) = model::turning_event(l.exp.track()).unwrap();
    assert!((time - 1.07643733345).abs() < 1e-6 && k < 1e-22);
    snap(l, "turn", "bracketed reversal");
    l.exp.b.as_mut().unwrap().advance(5141);
    click(l, Pause, 1);
    send(l, Hand::default(), 1);
    snap(l, "readout", "ten periods");
    click(l, Mark(0), 1);
    click(l, Mark(1), 1);
    assert!(l.message.contains("半周期"));
    snap(l, "counter", "opposite direction");
    click(l, Mark(4), 1);
    click(l, Mark(12), 1);
    send(l, Hand::default(), 1);
    snap(l, "replay", "same direction, reference A");
}

fn adjust(l: &mut Lab, j: usize, steps: i32) {
    let h = PanelAction(P::Handle(j));
    let p = view::center(&l.scene(), h);
    drag(l, h, p + Vec3::X * (steps as f32 * 0.05), |_| {});
}
// Additional discriminating comparisons. Each edit is a detent on a real
// controller, relative to the preceding shot. The last field counts quarter
// windows; when a control changes only the readout, keep its existing prefix.
type Shot = (&'static str, &'static [(usize, i32)], usize);
fn contrasts(i: usize) -> &'static [Shot] {
    match CATALOG[i].0 {
        "MEC-02" => &[("drag-air", &[(2, 3)], 4)],
        "MEC-05" => &[("half-inertia", &[(0, -1)], 2)],
        "MEC-06" => &[("coarse", &[(1, -2)], 4)],
        "MEC-07" => &[("fine", &[(0, 1), (2, 1)], 4), ("quiet", &[(1, -19)], 4)],
        "MEC-08" => &[("refined-wings", &[(0, 55), (1, 1)], 4)],
        "WAV-03" => &[("node-one", &[(2, -10)], 1), ("node-two", &[(2, 20)], 1)],
        "WAV-04" => &[("probe", &[(1, 30)], 1), ("extend", &[(2, 5)], 1)],
        "WAV-06" => &[("unison", &[(0, -2)], 1), ("cancel", &[(1, 12)], 1)],
        "WAV-07" => &[("linear", &[(2, 1)], 2)],
        "WAV-08" => &[
            ("mirror", &[(0, -12)], 2),
            ("disable", &[(2, 2)], 2),
            ("alias", &[(2, -2), (1, 10)], 2),
        ],
        "OPT-01" => &[("single", &[(5, 1)], 2), ("needle", &[(3, 10)], 2)],
        "OPT-02" => &[("virtual", &[(0, -4)], 2)],
        "OPT-03" => &[("evanescent", &[(0, 3)], 1), ("depth", &[(2, 4)], 1)],
        "OPT-04" => &[("orthogonal", &[(0, 18)], 1), ("removed", &[(1, -1)], 1)],
        "OPT-05" => &[("dark", &[(0, -6)], 2), ("tilted", &[(2, 2)], 2)],
        "OPT-06" => &[("bare", &[(0, -11)], 1), ("minimum", &[(0, 20)], 1)],
        "OPT-07" => &[("second", &[(2, -3)], 1), ("narrow", &[(0, 7)], 1)],
        "OPT-08" => &[("restore", &[(0, 1)], 1)],
        "EM-01" => &[
            ("reverse-meter", &[(2, -1)], 1),
            ("double-speed", &[(2, 1), (1, 1), (0, 2)], 1),
        ],
        "EM-02" => &[("outside", &[(0, 5)], 2)],
        "EM-03" => &[("equipotential", &[(0, 1)], 4)],
        "EM-04" => &[("opposite-charge", &[(1, -1)], 2)],
        "EM-05" => &[("capacitance", &[(1, 1)], 1)],
        "EM-06" => &[("damped", &[(0, -1), (1, 2)], 1)],
        "THM-01" => &[("heavy", &[(0, 3)], 4)],
        "THM-02" => &[("half-volume", &[(0, -1)], 4)],
        "THM-03" => &[("reservoir", &[(0, -1), (1, 1)], 4)],
        "THM-04" => &[("bins", &[(0, 4)], 4), ("particle-count", &[(1, 10)], 4)],
        "THM-05" => &[("projection", &[(1, 1)], 2)],
        "THM-06" => &[("needle", &[(2, 2)], 1)],
        "THM-07" => &[("equilibrium", &[(1, -2)], 4)],
        "THM-08" => &[("section", &[(2, 2)], 2)],
        "FLU-01" => &[("vessel", &[(0, -1), (2, 2)], 1), ("dense", &[(1, 2)], 1)],
        "FLU-02" => &[("immersed", &[(1, 6)], 2), ("deeper", &[(1, 2)], 2)],
        "FLU-03" => &[("loss", &[(0, -1), (2, 2)], 1)],
        "FLU-04" => &[("viscous", &[(1, 1)], 2)],
        "FLU-05" => &[("shear", &[(1, 1)], 2)],
        "FLU-06" => &[("clamps", &[(2, 1), (3, -1)], 4)],
        "FLU-07" => &[("corotating", &[(2, 1)], 2)],
        "FLU-08" => &[
            ("streamline", &[(2, 1)], 1),
            ("pathline", &[(2, 1)], 1),
            ("streakline", &[(2, 1)], 1),
        ],
        "QM-01" => &[("sixty", &[(0, -2)], 4), ("prefix", &[(3, 1)], 0)],
        "QM-02" => &[("momentum", &[(1, -5)], 2)],
        "QM-03" => &[("mixture", &[(3, 1)], 1), ("eigen", &[(3, -1), (1, 5)], 1)],
        "QM-04" => &[("low", &[(1, -3)], 4)],
        "QM-05" => &[("node", &[(2, 4)], 1)],
        "QM-06" => &[
            ("plane", &[(3, 1)], 1),
            ("shell", &[(0, -1), (3, -1), (2, 3)], 1),
            ("ground", &[(0, -1)], 1),
            ("nucleus", &[(1, -8)], 1),
            ("bohr", &[(1, 4)], 1),
        ],
        "QM-07" => &[("unfiltered", &[(1, -1)], 4)],
        "QM-08" => &[
            ("opposite", &[(0, -1), (1, 1)], 4),
            ("nonadiabatic", &[(2, 1)], 4),
        ],
        "QO-01" => &[
            ("threshold", &[(2, 1)], 0),
            ("orthogonal", &[(0, -10), (1, 6)], 4),
        ],
        "QO-02" => &[
            ("thermal", &[(0, 1)], 4),
            ("delay", &[(1, 1)], 0),
            ("noise", &[(1, -1), (2, 1)], 4),
        ],
        "QO-03" => &[("remove", &[(1, -1)], 4)],
        "QO-04" => &[("mixed", &[(0, -1), (4, 1)], 4)],
        "QO-05" => &[
            ("hold", &[(0, -1)], 4),
            ("correct", &[(1, 1)], 0),
            ("miswired", &[(2, 1)], 0),
        ],
        "QO-06" => &[("loss", &[(2, -5)], 4)],
        "QO-07" => &[("node", &[(0, 2), (1, -10)], 4)],
        "QO-08" => &[("circular", &[(1, 1)], 0), ("horizontal", &[(1, 1)], 0)],
        "REL-01" => &[("camera", &[(1, -4)], 2), ("slice", &[(2, -1)], 2)],
        "REL-02" => &[("exposure", &[(0, -1), (1, 5)], 2)],
        "REL-05" => &[("uniform", &[(1, -1)], 2)],
        "REL-06" => &[("inward", &[(0, 7), (1, -8)], 2)],
        "REL-07" => &[("aligned", &[(0, -6)], 2)],
        "REL-08" => &[("cross", &[(1, 1)], 1), ("zoom", &[(2, 5)], 1)],
        "MAT-01" => &[("extinct", &[(1, 15)], 1)],
        "MAT-02" => &[("cancel", &[(0, -1), (1, -1)], 2), ("basis", &[(0, 1)], 2)],
        "MAT-03" => &[("zone", &[(0, 7)], 1)],
        "MAT-04" => &[
            ("fold", &[(0, -5), (1, 16)], 1),
            ("acoustic", &[(2, -1)], 1),
        ],
        "MAT-05" => &[("double", &[(0, -1), (1, 8)], 1), ("window", &[(3, 3)], 1)],
        "MAT-06" => &[("flip", &[(0, -11)], 1), ("holes", &[(2, 1)], 1)],
        "MAT-07" => &[("ring", &[(0, 8), (1, -1)], 1), ("open", &[(1, 1)], 1)],
        "MAT-08" => &[("refine", &[(2, 2)], 1), ("gap", &[(0, 6)], 1)],
        "HEP-01" => &[("upper", &[(0, 4)], 4)],
        "HEP-02" => &[("along", &[(1, -6)], 2)],
        "HEP-05" => &[("rebin", &[(1, 2)], 4), ("event", &[(3, 8)], 4)],
        "HEP-06" => &[("zero", &[(1, -1)], 2), ("truncate", &[(2, -4)], 2)],
        "HEP-07" => &[("boundary", &[(1, 3)], 2)],
        "HEP-08" => &[("tangent", &[(0, 8), (2, -1)], 1)],
        "AST-01" => &[
            ("degenerate", &[(0, 4), (1, -10)], 4),
            ("swap", &[(3, 1)], 4),
        ],
        "AST-02" => &[("outside", &[(0, 1)], 2)],
        "AST-03" => &[("magnify", &[(0, -1), (1, 4)], 2)],
        "AST-04" => &[("overlay", &[(0, -1), (2, 1)], 2)],
        "AST-05" => &[
            ("radius", &[(0, -1), (1, 4)], 2),
            ("hot", &[(0, 12), (1, -7)], 2),
        ],
        "AST-06" => &[("inside", &[(1, -15)], 2)],
        "AST-07" => &[("freeze", &[(1, -1)], 2)],
        "AST-08" => &[("double", &[(0, -1)], 4)],
        _ => &[],
    }
}
fn experiment(l: &mut Lab, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let i = l.gallery.index;
    let end = l.gallery.runs[&i].clock.1;
    if i == 7 {
        press(l, P::Probe(1));
        snap(l, "nearby", "release neighboring initial states");
    }
    if i == 2 {
        let handle = PanelAction(P::Handle(0));
        let p = view::center(&l.scene(), handle);
        drag(l, handle, p + Vec3::X * 0.055, |l| {
            snap(l, "slope", "preview raised angle")
        });
        let q = view::center(&l.scene(), handle);
        snap(l, "raised", "commit new angle");
        drag(l, handle, q - Vec3::X * 0.055, |_| {});
        press(l, P::Compare);
    }
    match i {
        1 => {
            adjust(l, 3, 8);
            snap(l, "basket", "catch target set before release");
        }
        3 => {
            adjust(l, 2, 2);
            snap(l, "impact", "glancing contact setting");
            adjust(l, 2, -2);
            adjust(l, 3, 1);
            press(l, P::Run);
            l.gallery.advance(4_950_000_000);
            l.rebuild();
            snap(l, "approach", "opposed momenta before contact");
            l.gallery.advance(100_000_000);
            l.rebuild();
            snap(l, "depart", "opposed momenta after contact");
            press(l, P::Reset);
            adjust(l, 3, -1);
        }
        5 => {
            adjust(l, 2, 2);
            snap(l, "tilt", "tilt orbit");
            adjust(l, 1, 2);
            snap(l, "refine", "double integration density");
        }
        22 => {
            fit_mount(l, 0, "remove-source", snap);
            fit_mount(l, 0, "duo-source", snap);
            for (shift, stage) in [(-6, "red-order"), (-1, "blue-order")] {
                let h = PanelAction(P::Handle(2));
                drag(
                    l,
                    h,
                    view::center(&l.scene(), h) + Vec3::X * 0.05 * shift as f32,
                    |l| {
                        snap(
                            l,
                            stage,
                            "align observation arm at nearest five degree stop",
                        )
                    },
                );
                press(l, P::Probe(1));
                snap(
                    l,
                    &format!("{stage}-gauge"),
                    "read both exact first-order bearings",
                );
            }
            adjust(l, 2, 7);
        }
        23 => {
            for (id, stage) in [
                (0, "front-lens"),
                (1, "rear-lens"),
                (0, "mount-front"),
                (1, "mount-rear"),
            ] {
                fit_mount(l, id, stage, snap);
            }
            for (stage, expected) in [("pinhole-in", 0.), ("pinhole-out", 1.)] {
                let target = PanelAction(P::Mount(2));
                let (_, a, b) = *l.board.mounts.iter().find(|q| q.0 == 2).unwrap();
                drag(l, target, if expected == 0. { b } else { a }, |l| {
                    snap(
                        l,
                        &format!("{stage}-moving"),
                        "slide circular aperture in common focal plane",
                    )
                });
                assert_eq!(l.gallery.runs[&i].params[0], expected);
                snap(l, stage, "compare aperture and full bandwidth image");
            }
            press(l, P::Probe(1));
            press(l, P::Run);
            for j in 0..3 {
                l.gallery.advance(416_666_667);
                l.rebuild();
                snap(
                    l,
                    &format!("positive-sideband-{j}"),
                    "play positive frequency contribution at open aperture",
                );
            }
            press(l, P::Run);
            press(l, P::Probe(0));
            press(l, P::Reset);
        }
        29 => {
            fit_mount(l, 0, "storage", snap);
        }
        30 => {
            let t = PanelAction(P::Probe(4101));
            let x = aim(l, t, 1);
            let center = l.gallery.crank.unwrap();
            for j in 0..=8 {
                let angle = std::f32::consts::PI * j as f32 / 16.;
                let dest = center + glam::Quat::from_rotation_z(angle) * (x - center);
                send(l, script::aimed(l, dest, 1, true), 1);
                if j == 4 {
                    snap(
                        l,
                        "hand-turn",
                        "turn the wheel by hand under calibrated steady-rate model",
                    );
                }
                if j == 8 {
                    send(l, script::aimed(l, dest, 1, false), 1);
                }
            }
            assert_eq!(l.gallery.runs[&i].tick, 100);
            snap(
                l,
                "quarter-turn",
                "stop the hand wheel after a quarter turn",
            );
            press(l, P::Run);
            l.gallery.advance(416_666_667);
            l.rebuild();
            snap(
                l,
                "powered",
                "constant-speed drive takes over from the hand wheel",
            );
            press(l, P::Reset);
        }
        58 => {
            fit_mount(l, 0, "phasor-panel", snap);
            adjust(l, 0, 6);
            snap(
                l,
                "quadrature",
                "orthogonal amplitudes, equal output probabilities",
            );
            adjust(l, 0, -6);
        }
        50 => {
            for (j, delta, name) in [(1, 2, "weights"), (2, 6, "phase-wheel")] {
                let h = PanelAction(P::Handle(j));
                drag(
                    l,
                    h,
                    view::center(&l.scene(), h) + Vec3::X * 0.05 * delta as f32,
                    |l| snap(l, name, "prepare energy and phase with physical controls"),
                );
                press(l, P::Skip);
                snap(l, &format!("{name}-run"), "observe re-prepared well");
            }
            adjust(l, 1, -2);
            adjust(l, 2, -6);
        }
        7 => {
            adjust(l, 2, 1);
            snap(l, "normal", "turn oriented section");
            adjust(l, 2, -1);
            // Locate a negative-going passage from the actual default orbit.
            let run = &l.gallery.runs[&i];
            let after = (1..120)
                .find(|&n| run.frame(n).unwrap().balls[0].0[0] < 0.)
                .unwrap();
            press(l, P::Slow);
            press(l, P::Run);
            let ns = |tick: u64| (tick * 40_000_000_000u64).div_ceil(end);
            assert!(l.gallery.advance(ns(after - 1)));
            l.rebuild();
            snap(l, "reverse-in", "quarter speed before negative crossing");
            let previous = l.gallery.frame.balls.len();
            assert!(l.gallery.frame.balls[0].0[0] > 0.);
            assert!(l.gallery.advance(ns(after) - ns(after - 1)));
            l.rebuild();
            assert!(l.gallery.frame.balls[0].0[0] < 0.);
            assert_eq!(l.gallery.frame.balls.len(), previous);
            snap(l, "reverse-out", "quarter speed after negative crossing");
            press(l, P::Reset);
            press(l, P::Slow);
        }
        14 => {
            fit_mount(l, 0, "envelope-tag", snap);
            fit_mount(l, 1, "crest-tag", snap);
        }
        15 => {
            fit_mount(l, 0, "undock", snap);
            fit_mount(l, 0, "rack-locked", snap);
        }
        8 => {
            adjust(l, 1, -1);
            snap(l, "shift", "move emitter along rail");
            adjust(l, 1, 1);
            adjust(l, 5, 1);
            snap(l, "separate", "separate two source layers");
            adjust(l, 5, 1);
            snap(l, "envelope", "amplitude model");
            adjust(l, 5, -2);
            press(l, P::Probe(1));
            snap(l, "measured-map", "two measured periods, in phase");
            press(l, P::Probe(0));
        }
        80 => {
            adjust(l, 1, -1);
            snap(l, "ultraviolet", "choose n=1");
            adjust(l, 1, 1);
        }
        81 => {
            adjust(l, 1, -6);
            snap(l, "axial", "observe along field");
            adjust(l, 1, 6);
        }
        83 => {
            adjust(l, 0, -6);
            snap(l, "threshold", "mass below daughters");
            adjust(l, 0, 6);
            adjust(l, 2, 1);
            snap(l, "direction", "rotate daughters");
            adjust(l, 2, -1);
        }
        24 => {
            adjust(l, 3, 4);
            snap(l, "axis", "translate magnet");
            adjust(l, 3, -4);
            adjust(l, 4, 1);
            snap(l, "patch", "move probe strip");
            adjust(l, 4, -1);
        }
        26 => {
            for (mode, stage) in [(1., "draw-arc"), (0., "draw-straight")] {
                let start = aim(l, PanelAction(P::Probe(4100)), 1);
                for k in 0..=16 {
                    let u = k as f32 / 16.;
                    let pt = start
                        + 0.88
                            * 0.79
                            * Vec3::new(
                                1.4 * u,
                                0.36 * mode * (std::f32::consts::PI * u).sin(),
                                0.,
                            );
                    send(l, script::aimed(l, pt, 1, true), 1);
                    if k == 15 {
                        snap(
                            l,
                            stage,
                            "trace a guide from the common start to the common end",
                        );
                    }
                    if k == 16 {
                        send(l, script::aimed(l, pt, 1, false), 1);
                    }
                }
                assert_eq!(l.gallery.runs[&i].params[0], mode as f64);
            }
        }
        25 => {
            let shape = view::center(&l.scene(), PanelAction(P::Handle(1)));
            let charge = view::center(&l.scene(), PanelAction(P::Handle(0)));
            for (n, hold) in [(0., false), (0., true), (1., true), (1., false)] {
                let hands = [
                    script::aimed(l, shape + Vec3::X * 0.055 * n, 0, hold),
                    script::aimed(l, charge - Vec3::X * 0.055 * n, 1, hold),
                ];
                l.frame(Input {
                    hands,
                    focused: true,
                    head: Mat4::IDENTITY,
                    time_ns: l.now,
                    ..Default::default()
                });
                if n > 0. && hold {
                    snap(
                        l,
                        "dual-gauss",
                        "pull the closed surface and move the charge with separate hands",
                    );
                }
            }
            assert_eq!(l.gallery.runs[&i].params[1], 1.);
            adjust(l, 1, -1);
            adjust(l, 0, 1);
            adjust(l, 0, -4);
            press(l, P::Compare);
            snap(l, "singular", "charge on surface without comparison");
            adjust(l, 0, 4);
        }
        _ => (),
    }
    if l.gallery.comparisons.contains_key(&i) {
        press(l, P::Compare);
    }
    // Record a full A before changing the preparation. Compare at the same tick.
    press(l, P::Run);
    let first = match i {
        1 | 4 => 2_500_000_000,
        2 => 2_000_000_000,
        _ => 5_000_000_000,
    };
    let mut elapsed = 0;
    for &(tick, label) in match i {
        6 => &[(393u64, "separation")] as &[(u64, &str)],
        7 => &[(24, "early"), (72, "wings")],
        8 => &[(18, "zero"), (28, "rebound")],
        13 => &[(60, "cancel-phase"), (120, "in-phase")],
        9 => &[(300, "outbound")],
        24 => &[(525, "approach")],
        29 => &[
            (120, "electric"),
            (240, "magnetic"),
            (360, "electric-repeat"),
        ],
        30 => &[(100, "loaded"), (400, "loaded-turn")],
        31 => &[(75, "crest-a"), (150, "crest-b")],
        _ => &[],
    } {
        let ns = (tick * 10_000_000_000u64).div_ceil(end);
        assert!(l.gallery.advance(ns - elapsed));
        elapsed = ns;
        l.rebuild();
        snap(l, label, "reference process");
        if matches!(i, 30 | 31) {
            press(l, P::Sample);
        }
    }
    assert!(l.gallery.advance(first - elapsed));
    l.rebuild();
    press(l, P::Sample);
    if matches!(i, 4 | 8 | 9 | 24) {
        snap(l, "reference-mid", "reference at matched time");
    }
    if i == 9 {
        assert!(l.gallery.advance(2_500_000_000));
        l.rebuild();
        snap(l, "fixed", "reflected peak at detector");
        press(l, P::Sample);
        assert!(l.gallery.advance(2_500_000_000));
    } else if i == 2 {
        let ns = (500u64 * 10_000_000_000u64).div_ceil(end);
        assert!(l.gallery.advance(ns - first));
        l.rebuild();
        press(l, P::Sample);
        assert!(l.gallery.advance(10_000_000_000 - ns));
    } else {
        assert!(l.gallery.advance(10_000_000_000 - first));
    }
    l.rebuild();
    press(l, P::Sample);
    press(l, P::Compare);
    snap(l, "reference", "A at end");
    if i == 6 {
        let tick = (l
            .gallery
            .frame
            .readings
            .iter()
            .find(|r| r.0 == "首次分离")
            .unwrap()
            .1
            * 60.
            - 1e-8)
            .ceil() as u64;
        press(l, P::Locate(tick));
        snap(l, "crossing", "select first separating event");
    }
    if i == 88 {
        press(l, P::Locate(300));
        snap(l, "blend-a", "first unresolved sample");
        press(l, P::Locate(600));
        snap(l, "peaks", "measure adjacent extremal spectra");
    }
    let (j, p) = l
        .board
        .tiles
        .iter()
        .find_map(|t| match t.action {
            Some(P::Handle(j)) if j == usize::from(i == 2) => Some((j, t.at)),
            _ => None,
        })
        .expect("missing device");
    let spec = model::lab::lookup(i).unwrap().0;
    let d = &spec.params[j];
    // Signed detents of each apparatus. A always uses the catalog defaults.
    let steps = match CATALOG[i].0 {
        "MEC-02" | "EM-04" | "OPT-01" | "THM-07" | "THM-08" | "HEP-02" => 2,
        "MEC-04" | "QO-08" => -10,
        "MEC-07" | "FLU-05" => -1,
        "MEC-08" => -55,
        "WAV-01" | "OPT-05" | "QO-03" | "QO-06" => 12,
        "WAV-03" | "QM-01" | "WAV-08" => 6,
        "WAV-05" | "MAT-07" | "OPT-02" | "HEP-08" => -8,
        "OPT-04" => -9,
        "WAV-06" | "QO-07" | "OPT-03" | "AST-01" => -2,
        "EM-02" => -4,
        "THM-01" => -3,
        "QM-02" => -5,
        "QM-03" | "QM-04" => 4,
        "QO-01" => 10,
        "REL-01" | "REL-03" | "MAT-08" => -12,
        "REL-08" => 3,
        "AST-02" => 10,
        _ if d.default >= d.max => -1,
        _ => 1,
    };
    let dx = 0.05 * steps.clamp(-12i32, 12) as f32;
    let t = PanelAction(P::Handle(j));
    let from = l.gallery.runs[&i].run_id;
    drag(l, t, p + Vec3::X * dx, |l| {
        snap(l, "action", "device held before release");
        snap(l, "near", "same instant from left");
    });
    assert_ne!(from, l.gallery.runs[&i].run_id, "device did not commit");
    for _ in 12..steps.abs() {
        press(l, P::Change(steps.signum()));
    }
    snap(l, "counter", "changed condition, compare to A");
    if i == 2 {
        press(l, P::Run);
        assert!(l.gallery.advance(10_000_000_000));
        l.rebuild();
        snap(l, "swapped", "exchanged finish order vs A");
    }
    if matches!(i, 2 | 25 | 88) {
        let point = view::center(&l.scene(), t);
        drag(l, t, point - Vec3::X * dx, |_| {});
    }
    if i == 8 {
        press(l, P::Probe(1));
        snap(l, "bisector", "probe median");
    }
    if i == 28 {
        fit_mount(l, 0, "plate-surface", snap);
    } else if (25..=29).contains(&i) {
        press(l, P::Probe(1));
        snap(l, "instrument-open", "inspect active instrument section");
        if i == 29 {
            for (n, label) in [(2, "resistor"), (3, "inductor"), (4, "capacitor")] {
                press(l, P::Probe(n));
                snap(l, label, "seat component into the series circuit");
            }
        } else {
            press(l, P::Probe(0));
        }
    }
    if i == 25 {
        adjust(l, 0, -5);
        snap(l, "enclosed", "zero net charge");
        let probe = PanelAction(P::Handle(0));
        let p = aim(l, probe, 1);
        for (u, label) in [
            (0., "lift"),
            (0.05, "at-boundary"),
            (0.10, "outside-shell"),
            (0.25, "lifted-clear"),
        ] {
            send(l, script::aimed(l, p + Vec3::X * u, 1, true), 1);
            snap(l, label, "move charge through the same closed surface");
        }
        send(l, script::aimed(l, p + Vec3::X * 0.25, 1, false), 1);
        assert!((l.gallery.runs[&i].params[0] - 0.6).abs() < 1e-10);
        adjust(l, 1, 1);
    }
    if i == 24 {
        adjust(l, 0, -1);
        adjust(l, 1, -1);
    }
    if i == 1 {
        press(l, P::Run);
        l.gallery.advance(10_000_000_000);
        l.rebuild();
        snap(l, "normal-speed", "second launch at standard playback");
        press(l, P::Reset);
        press(l, P::Slow);
    }
    if i == 63 {
        let axis = l
            .board
            .tiles
            .iter()
            .rev()
            .find(|t| t.action == Some(P::Handle(1)))
            .unwrap()
            .at;
        for (x, down) in [(0., false), (0., true), (0.055, true), (0.055, false)] {
            send(l, script::aimed(l, axis + Vec3::X * x, 1, down), 1);
            if down && x == 0. {
                snap(l, "axis-hit", "basis axis grabbed separately from dial")
            }
        }
        assert_eq!(l.gallery.runs[&i].params[1], 1.);
        adjust(l, 1, -1);
        adjust(l, 1, 1);
        snap(l, "circular-zero", "select circular basis");
        adjust(l, 1, 1);
        snap(l, "horizontal-zero", "select horizontal basis");
        adjust(l, 1, -2);
    }
    if i == 30 {
        adjust(l, 0, -1);
        let h = PanelAction(P::Handle(2));
        drag(l, h, view::center(&l.scene(), h) + Vec3::X * 0.055, |l| {
            snap(l, "switch", "disconnect the load at the lever")
        });
    }
    if i == 31 {
        adjust(l, 1, -1);
        snap(l, "separation", "shorter probe baseline");
        adjust(l, 1, 1);
        adjust(l, 2, 2);
        snap(l, "polar", "polarization 45 degrees");
        adjust(l, 2, -2);
    }
    if i == 82 || i == 83 {
        adjust(l, 0, -1);
        adjust(l, 1, if i == 82 { 1 } else { 6 });
        snap(l, "boost", "same event, laboratory frame");
    }
    if i == 92 {
        let grip = PanelAction(P::Handle(1));
        let p = view::center(&l.scene(), grip);
        drag(l, grip, p + Vec3::X * 0.20, |l| {
            snap(l, "radius-drag", "manual radius preview")
        });
        snap(l, "radius-fixed", "double radius");
        adjust(l, 1, -4);
        press(l, P::Parameter(2));
        press(l, P::Change(-1));
        snap(l, "exposure", "relative exposure");
        press(l, P::Change(1));
        snap(l, "lock", "fixed exposure");
    }
    if i == 9 {
        adjust(l, 1, 2);
        snap(l, "pulse-probe", "move the pulse detector");
        adjust(l, 1, -2);
    }
    if i == 72 {
        adjust(l, 2, 1);
        snap(l, "rock", "move crystal through Bragg condition");
        adjust(l, 2, -1);
    }
    if i == 78 {
        adjust(l, 1, -1);
        snap(l, "joined", "close the bond");
        adjust(l, 1, 1);
        adjust(l, 2, 1);
        snap(l, "adjacent", "neighbor eigenstate");
    }
    if i == 51 {
        press(l, P::Probe(2));
        press(l, P::Probe(6));
        snap(l, "meters-out", "detach both flux sensors");
        press(l, P::Probe(4));
        snap(l, "left-meter", "insert left flux sensor");
        press(l, P::Probe(0));
        press(l, P::Slow);
    }
    if i == 17 {
        adjust(l, 2, -4);
        snap(l, "screen", "move frosted screen");
        adjust(l, 2, 4);
    }
    if i == 88 {
        press(l, P::Guess(0));
        press(l, P::Parameter(2));
        press(l, P::Change(1));
    }
    // A rebin changes the readout of the old trace. Start B explicitly.
    if i == 35 {
        press(l, P::Reset);
    }
    press(l, P::Run);
    let mut prev = 0;
    let schedule = if i == 2 {
        vec![
            ("before", 0),
            ("middle", 240),
            ("rim", 242),
            ("first", 310),
            ("second", 330),
            ("third", 350),
            ("end", 390),
            ("after", 500),
        ]
    } else if i == 51 {
        vec![
            ("before", 0),
            ("incident", 300),
            ("middle", 600),
            ("separate", 900),
            ("after", end),
        ]
    } else if i == 1 || i == 4 {
        vec![("before", 0), ("middle", end / 4), ("after", end)]
    } else if i == 9 {
        vec![
            ("before", 0),
            ("incident", end / 4),
            ("middle", end / 2),
            ("after", end * 3 / 4),
        ]
    } else if i == 24 {
        vec![
            ("before", 0),
            ("enter", 525),
            ("middle", 600),
            ("leave", 675),
            ("after", end),
        ]
    } else if i == 28 {
        vec![("before", 0), ("middle", 300), ("after", end)]
    } else if i == 18 || i == 16 {
        vec![
            ("before", 0),
            ("phase-a", 50),
            ("phase-b", 100),
            ("middle", 351),
            ("after", end),
        ]
    } else if i == 66 {
        vec![
            ("before", 0),
            ("middle", 180),
            ("second", 255),
            ("after", 300),
        ]
    } else if i == 71 {
        vec![
            ("before", 0),
            ("quarter", 150),
            ("middle", 300),
            ("after", 600),
        ]
    } else if i == 64 {
        vec![("before", 0), ("middle", 300), ("after", 600)]
    } else if i == 67 {
        vec![
            ("before", 0),
            ("turn-in", 595),
            ("middle", 600),
            ("turn-out", 605),
            ("after", end),
        ]
    } else if i == 89 {
        vec![
            ("before", 0),
            ("ingress", 440),
            ("middle", 600),
            ("egress", 760),
            ("after", end),
        ]
    } else if i == 88 {
        vec![
            ("before", 0),
            ("middle", 411),
            ("blend", 750),
            ("after", end),
        ]
    } else if i == 34 {
        vec![
            ("before", 0),
            ("hot", 150),
            ("adiabatic", 450),
            ("middle", 600),
            ("cold", 750),
            ("returning", 1050),
            ("after", end),
        ]
    } else if i == 63 {
        vec![
            ("before", 0),
            ("one", 1),
            ("small", 3),
            ("middle", end / 2),
            ("after", end),
        ]
    } else if i == 30 {
        vec![("before", 0), ("middle", 100), ("after", 400)]
    } else if i == 31 {
        vec![("before", 0), ("sweep", 38), ("middle", 75), ("after", 150)]
    } else if i == 12 {
        vec![("before", 0), ("one", 600), ("middle", 900), ("after", end)]
    } else if i == 48 {
        vec![
            ("before", 0),
            ("one", 1),
            ("first-batch", 64),
            ("second-batch", 1024),
            ("middle", end / 2),
            ("after", end),
        ]
    } else if i == 50 {
        vec![
            ("before", 0),
            ("coherent", 125),
            ("middle", 255),
            ("beat", 509),
            ("after", end),
        ]
    } else if i == 52 {
        vec![
            ("before", 0),
            ("center", 300),
            ("middle", 600),
            ("second-crossing", 900),
            ("after", end),
        ]
    } else if i == 84 || spec.trials {
        vec![
            ("before", 0),
            ("first", 1),
            ("middle", end / 2),
            ("after", end),
        ]
    } else if i == 45 {
        vec![
            ("before", 0),
            ("acceleration", 4),
            ("early", 12),
            ("approach", 36),
            ("middle", end / 2),
            ("after", end),
        ]
    } else if i == 47 {
        vec![("before", 0), ("middle", 90), ("after", 132)]
    } else {
        vec![("before", 0), ("middle", end / 2), ("after", end)]
    };
    for (stage, tick) in schedule {
        let ns = (tick * 10_000_000_000u64).div_ceil(end);
        assert!(
            l.gallery
                .advance((ns - prev) * if matches!(i, 1 | 51) { 4 } else { 1 })
        );
        prev = ns;
        l.rebuild();
        assert_eq!(l.gallery.runs[&i].tick, tick);
        snap(l, stage, "fixed clock");
        if stage == "middle" {
            press(l, P::Sample)
        }
    }
    if l.gallery.playing {
        press(l, P::Run)
    }
    press(l, P::Sample);
    snap(l, "readout", "paused sample");
    if i == 2 {
        press(l, P::Mentor(0));
        press(l, P::Mentor(3));
        snap(
            l,
            "inertia",
            "offline tutor identifies terminal speed and inertia ratio from gate sample",
        );
        press(l, P::Mentor(13));
    }
    press(l, P::Chart(0));
    snap(l, "chart", "instrument history");
    press(l, P::Chart(2));
    snap(l, "selection", "highlight earlier sample on chart");
    if matches!(i, 2 | 8 | 24) {
        press(l, P::Chart(6));
        let sample = l.gallery.runs[&i].samples[0].clone();
        press(l, P::Chart(8));
        assert_eq!(l.gallery.cursor, Some(sample.tick));
    } else {
        press(l, P::Chart(5));
    }
    snap(l, "replay", "locate measured event");
    // All gallery tools share the same hold-and-scrub control.
    let target = PanelAction(P::Rewind);
    let at = view::center(&l.scene(), target);
    let frozen = l.gallery.runs[&i].clone();
    drag(l, target, at + Vec3::X * 0.13, |l| {
        snap(l, "scrub", "scrub an existing prefix")
    });
    if matches!(i, 1..=15) {
        drag(l, target, at + Vec3::X * 1.15, |l| {
            assert_eq!(l.gallery.cursor, Some(frozen.tick));
            snap(l, "last-sample", "drag against last recorded sample");
        });
    }
    if matches!(i, 2 | 8 | 24) {
        press(l, P::Chart(7));
        assert_eq!(l.gallery.cursor, Some(frozen.samples[0].tick));
        snap(
            l,
            "pinned-return",
            "seek the exact instrument sample from its pinned reading",
        );
    }
    assert_eq!(l.gallery.runs[&i], frozen);
    press(l, P::Chart(0));
    press(l, P::Chart(2));
    press(l, P::Chart(5));
    if matches!(i, 12 | 14 | 15 | 16 | 18..=23 | 32 | 35..=38 | 42 | 43 | 51 | 56 | 58 | 59 | 65 | 71 | 74 | 75 | 77 | 79)
    {
        press(l, P::Probe(1));
        assert_eq!(l.gallery.probe, 1);
        if i == 59 {
            for tile in &l.board.tiles {
                assert!(!matches!(
                    tile.action,
                    Some(P::Parameter(2 | 3) | P::Handle(2 | 3) | P::Chart(_))
                ));
                for text in ["第4组", "乙一", "乙二", "联合量", "0.392699"] {
                    assert!(
                        !tile.text.contains(text),
                        "leaked remote context: {}",
                        tile.text
                    );
                }
            }
        }
        snap(
            l,
            "instrument-view",
            "activate on-apparatus instrument at recorded tick",
        );
        press(l, P::Probe(0));
    }
    if matches!(i, 26 | 27) {
        let t = PanelAction(P::Probe(4000));
        drag(l, t, view::center(&l.scene(), t) + Vec3::X * 0.25, |l| {
            snap(
                l,
                "trace-grip",
                "drag the apparatus over its recorded trajectory",
            )
        });
    }
    if i == 73 {
        adjust(l, 0, -5);
        snap(l, "corner-only", "remove central scatterer");
        adjust(l, 0, 5);
    }
    if i == 79 {
        adjust(l, 4, 1);
        snap(l, "spectral-state", "move to a neighboring strip state");
    }
    match i {
        8 => {
            adjust(l, 4, 2);
            snap(l, "probe-move", "move along perpendicular bisector");
            adjust(l, 2, 1);
            snap(l, "off-axis", "move right source");
        }
        12 => {
            for (j, stage) in [(3, "left-receiver"), (4, "right-receiver")] {
                let h = PanelAction(P::Handle(j));
                drag(l, h, view::center(&l.scene(), h) - Vec3::X * 0.1, |l| {
                    snap(l, stage, "place stationary receiver at 26 m")
                });
            }
            press(l, P::Parameter(2));
            press(l, P::Change(1));
            press(l, P::Run);
            let mut last = 0;
            for (n, stage) in [
                (240u64, "outbound-leg"),
                (360, "return-leg"),
                (840, "old-crests"),
                (910, "new-left"),
                (1040, "new-both"),
            ] {
                let ns = (n * 10_000_000_000u64).div_ceil(end);
                assert!(l.gallery.advance(ns - last));
                last = ns;
                l.rebuild();
                snap(
                    l,
                    stage,
                    "distinguish emission reversal from reception of new crests",
                );
            }
            press(l, P::Run);
        }
        14 => {
            adjust(l, 1, -5);
            snap(
                l,
                "narrow-band",
                "reduce spectral width without changing wavelength",
            );
            press(l, P::Probe(1));
            for _ in 0..4 {
                press(l, P::Skip)
            }
            snap(l, "arrivals", "both markers past the three metre gate");
            for (j, label) in [(0, "envelope-gate"), (1, "crest-gate")] {
                let speed = l.gallery.frame.readings[j + 2].1 as f32;
                press(l, P::Locate((3. / speed * 200.).ceil() as u64));
                snap(l, label, "seek first recorded tick at or beyond gate");
            }
        }
        9 => {
            adjust(l, 1, -4);
            snap(l, "sensor", "probe offset");
        }
        10 => {
            adjust(l, 1, 1);
            snap(l, "mode", "fourth mode");
            adjust(l, 1, -1);
            adjust(l, 3, 2);
            snap(l, "stretch", "extend active string");
            adjust(l, 3, -2);
        }
        16 => {
            let h = PanelAction(P::Handle(3));
            let x = view::center(&l.scene(), h);
            // At 50 µm the third order is suppressed. Aim nearer the central maximum.
            drag(l, h, x - Vec3::X * (24. * 0.88 * 0.021), |l| {
                snap(l, "slide", "drag probe off missing order")
            });
            assert_eq!(l.gallery.runs[&i].params[3], 0.);
            press(l, P::Probe(1));
            press(l, P::Slow);
            press(l, P::Run);
            for name in ["light-a", "light-b", "light-c"] {
                l.gallery.advance(1_666_666_667);
                l.rebuild();
                snap(l, name, "quarter-speed fields, stationary mean intensity");
            }
            press(l, P::Run);
            adjust(l, 1, 2);
            snap(l, "spacing", "change spacing only");
            adjust(l, 1, -2);
            press(l, P::Parameter(2));
            press(l, P::Change(1));
            snap(
                l,
                "wavelength",
                "raise wavelength with the same slit spacing",
            );
            press(l, P::Change(-1));
            fit_mount(l, 0, "close-screen", snap);
            fit_mount(l, 0, "far-screen", snap);
            let h = PanelAction(P::Handle(3));
            drag(
                l,
                h,
                view::center(&l.scene(), h) + Vec3::X * (24. * 0.88 * 0.021),
                |l| snap(l, "missing-third", "move probe back to the missing order"),
            );
        }
        24 => {
            adjust(l, 0, 2);
            snap(l, "velocity", "twice the rail speed");
            adjust(l, 0, -2);
        }
        59 | 60 | 82 | 84 => {
            let event = l
                .board
                .tiles
                .iter()
                .find_map(|t| match t.action {
                    Some(k @ P::Locate(_)) if i != 84 => Some(k),
                    Some(k @ P::Probe(_)) if i == 84 => Some(k),
                    _ => None,
                })
                .expect("no recorded event marker");
            press(l, event);
            snap(l, "event-selection", "point to the recorded event");
            if i == 59 {
                for j in 1..4 {
                    let marker = l
                        .board
                        .tiles
                        .iter()
                        .filter_map(|t| match t.action {
                            Some(k @ P::Locate(tick)) if (tick - 1) % 4 == j => Some(k),
                            _ => None,
                        })
                        .next()
                        .unwrap();
                    press(l, marker);
                    snap(
                        l,
                        &format!("joint-{}", j + 1),
                        "click a second pair at one of the other analyzer settings",
                    );
                }
            }
        }
        39 => {
            press(l, P::Chart(0));
            press(l, P::Chart(5));
            let t = l
                .board
                .tiles
                .iter()
                .find_map(|t| {
                    if let Some(P::Locate(n)) = t.action {
                        Some(n)
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_eq!(t, 1000);
            press(l, P::Locate(t));
            snap(l, "melted", "end of 600 s latent heat interval");
        }
        40 => {
            adjust(l, 2, 1);
            snap(l, "central-vessel", "move to central vessel");
            adjust(l, 2, -1);
        }
        41 => {
            adjust(l, 1, 6);
            snap(l, "submerge", "press plunger to full immersion");
            adjust(l, 1, -6);
        }
        42 => {
            adjust(l, 3, 7);
            snap(l, "ring", "move flow ring");
        }
        44 => {
            adjust(l, 1, 1);
            snap(l, "upper", "set upper plate speed");
            adjust(l, 1, -1);
            adjust(l, 3, 2);
            snap(l, "slice", "slide measurement plane");
        }
        45 => {
            adjust(l, 2, 1);
            snap(l, "upper-gate", "move upper gate");
            adjust(l, 3, -1);
            snap(l, "lower-gate", "move lower gate");
            adjust(l, 2, -1);
            adjust(l, 3, 1);
        }
        47 => {
            press(l, P::Probe(1));
            for (t, name) in [(50, "valley"), (90, "opposite-sign"), (130, "next-valley")] {
                press(l, P::Locate(t));
                snap(l, name, "choose the paired lift minima");
            }
        }
        46 => {
            adjust(l, 1, -3);
            snap(l, "section", "move height probe");
        }
        70 => {
            press(l, P::Probe(1));
            snap(l, "positive", "select positive image");
            press(l, P::Probe(2));
            snap(l, "negative", "select negative image");
        }
        52 => {
            press(l, P::Locate(300));
            snap(l, "leftward", "first zero crossing");
            press(l, P::Locate(900));
            snap(l, "rightward", "opposite crossing");
        }
        66 => {
            press(l, P::Locate(180));
            snap(l, "pulse-one", "first reception");
            press(l, P::Locate(255));
            snap(l, "pulse-two", "second reception");
        }
        91 => {
            press(l, P::Locate(50));
            snap(l, "first-stamp", "select sector one");
            press(l, P::Locate(600));
            snap(l, "last-stamp", "select sector twelve");
            adjust(l, 2, 1);
            snap(l, "stamp", "align sector edges");
            adjust(l, 2, -1);
        }
        89 => {
            press(l, P::Locate(600));
            snap(l, "minimum", "return to transit centre");
        }
        90 => {
            for (k, label) in [(0, "month-zero"), (600, "month-six")] {
                press(l, P::Locate(k));
                snap(l, label, "select Earth on orbit");
            }
        }

        92 => {
            adjust(l, 1, 1);
            snap(l, "stellar-radius", "move radius ring");
            adjust(l, 1, -1);
        }
        95 => {
            press(l, P::Locate(300));
            snap(l, "receive", "pin earlier reception epoch");
        }
        _ => (),
    }
    for &(name, edits, quarters) in contrasts(i) {
        for &(j, steps) in edits {
            press(l, P::Parameter(j));
            for _ in 0..steps.abs() {
                press(l, P::Change(steps.signum()));
            }
        }
        for _ in 0..quarters {
            press(l, P::Skip);
        }
        snap(l, name, "contrast via parameter and time controls");
        if name == "prefix" {
            let h = PanelAction(P::Handle(1));
            let x = view::center(&l.scene(), h);
            drag(l, h, x + Vec3::X * 0.30, |l| {
                snap(
                    l,
                    "quarter-phase",
                    "phase wheel on pixel 200 at three path angles",
                )
            });
            adjust(l, 1, 6);
            snap(l, "half-phase", "three fixed pixel predictions at pi");
            adjust(l, 1, 12);
            snap(
                l,
                "full-phase",
                "one complete phase turn without new particles",
            );
        }
        if name == "plane" {
            let h = PanelAction(P::Handle(3));
            drag(l, h, view::center(&l.scene(), h) - Vec3::X * 0.05, |l| {
                snap(l, "nuclear-plane", "pull slice through the center")
            });
            adjust(l, 2, 3);
            snap(
                l,
                "higher-threshold",
                "adjust display threshold with the same 2p node",
            );
            press(l, P::Probe(1));
            snap(l, "density", "square the amplitude on that plane");
            let h = PanelAction(P::Handle(1));
            drag(l, h, view::center(&l.scene(), h) + Vec3::X * 0.15, |l| {
                snap(l, "shell-grip", "change shell radius")
            });
            adjust(l, 1, -3);
            adjust(l, 2, -3);
            adjust(l, 3, 1);
        }
        if name == "unfiltered" {
            let run = l.gallery.runs[&i].clone();
            press(l, P::Rotate);
            snap(l, "turn", "new view of the same spin trials");
            assert_eq!(l.gallery.runs[&i], run);
        }
        if name == "thermal" {
            let h = PanelAction(P::Handle(1));
            drag(l, h, view::center(&l.scene(), h) + Vec3::X * 0.055, |l| {
                snap(l, "lag-preview", "offset D by one pulse")
            });
            adjust(l, 1, -1);
        }
        if name == "noise" {
            press(l, P::Parameter(3));
            press(l, P::Change(1));
            for _ in 0..4 {
                press(l, P::Skip);
            }
            snap(l, "saturation", "same thermal source with binary counters");
        }
        if name == "remove" && i == 58 {
            let h = PanelAction(P::Handle(1));
            drag(l, h, view::center(&l.scene(), h) + Vec3::X * 0.055, |l| {
                snap(l, "insert-splitter", "replace the combining splitter")
            });
            press(l, P::Skip);
            snap(l, "recombined", "output detection after replacing splitter");
        }
        if name == "hold" {
            let h = PanelAction(P::Handle(1));
            drag(l, h, view::center(&l.scene(), h) + Vec3::X * 0.055, |l| {
                snap(l, "send-bits", "deliver two classical bits")
            });
            adjust(l, 1, -1);
        }
        if name == "miswired" {
            for j in 1..=5 {
                adjust(l, 0, 1);
                for _ in 0..4 {
                    press(l, P::Skip);
                }
                snap(
                    l,
                    &format!("miswire-axis-{j}"),
                    "miswired table with independent input states",
                );
            }
        }
        if name == "node" && i == 62 {
            adjust(l, 1, 10);
            let h = PanelAction(P::Handle(1));
            drag(l, h, view::center(&l.scene(), h) - Vec3::X * 0.50, |l| {
                snap(l, "atom-to-node", "slide the atom from antinode to node")
            });
        }
        if name == "alias" {
            // Fixed spacing d = λ and gradient -π/2. Maxima at sin θ =
            // -1/4 and +3/4; measure at the nearest 5° detents.
            for (step, stage) in [(-3, "negative-lobe"), (13, "positive-lobe")] {
                adjust(l, 3, step);
                snap(l, stage, "sample the grating lobe on the bearing arm");
            }
        }
        if name == "evanescent" {
            fit_mount(l, 0, "normal-section", snap);
            press(l, P::Probe(1));
            press(l, P::Run);
            for stage in ["surface-a", "surface-b", "surface-c"] {
                l.gallery.advance(416_666_667);
                l.rebuild();
                snap(l, stage, "supercritical phase advance at 50 degrees");
            }
            press(l, P::Run);
            let h = PanelAction(P::Handle(2));
            drag(l, h, view::center(&l.scene(), h) + Vec3::X * 0.25, |l| {
                snap(l, "section", "raise the air-side depth gauge")
            });
            adjust(l, 2, -5);
        }
        if name == "removed" {
            let h = PanelAction(P::Handle(1));
            drag(l, h, view::center(&l.scene(), h) + Vec3::X * 0.055, |l| {
                snap(l, "insert", "insert the middle filter")
            });
            for (shift, stage) in [(-18, "aligned"), (9, "bisect"), (9, "cross")] {
                adjust(l, 0, shift);
                press(l, P::Probe(1));
                press(l, P::Sample);
                snap(
                    l,
                    stage,
                    "sample all three channels on the same angle scale",
                );
            }
        }
        if name == "minimum" {
            press(l, P::Probe(1));
            for (n, label) in [(-10, "white-peak"), (10, "white-dip")] {
                let h = PanelAction(P::Handle(0));
                drag(
                    l,
                    h,
                    view::center(&l.scene(), h) + Vec3::X * 0.05 * n as f32,
                    |l| snap(l, label, "white-light wedge analyzer at thickness marker"),
                );
            }
        }
        if name == "tilted" {
            adjust(l, 2, -2);
            adjust(l, 0, -6);
            press(l, P::Sample);
            for mode in [0, 1] {
                if l.gallery.probe != mode {
                    press(l, P::Probe(mode));
                }
                for j in 1..=4 {
                    let h = PanelAction(P::Handle(0));
                    let pitch = if mode == 0 { 0.05 } else { 0.10 };
                    drag(
                        l,
                        h,
                        view::center(&l.scene(), h) + Vec3::X * 3. * pitch,
                        |l| {
                            snap(
                                l,
                                &format!("mirror-{mode}-{j}"),
                                "mirror travel in 75 nm increments",
                            )
                        },
                    );
                    assert_eq!(l.gallery.runs[&i].params[0], 75. * j as f64);
                    let input = Input {
                        focused: true,
                        head: Mat4::IDENTITY,
                        time_ns: l.now + 250_000_000,
                        ..Default::default()
                    };
                    l.frame(input);
                    press(l, P::Sample);
                    snap(
                        l,
                        &format!("scan-{mode}-{j}"),
                        "read displacement, period count and fixed detector on the same input clock",
                    );
                }
                press(l, P::Probe(2000));
                snap(
                    l,
                    &format!("meter-traces-{mode}"),
                    "open the three measured tracks",
                );
                let n = l.gallery.sweep[&20].len();
                press(l, P::Probe(2001 + (n - 3) as u16));
                snap(
                    l,
                    &format!("dark-point-{mode}"),
                    "recall the measured half-cycle minimum",
                );
                assert_eq!(l.gallery.runs[&i].params[0], 150.);
                assert!(l.gallery.frame.readings[0].1.abs() < 1e-10);
                press(l, P::Probe(2001 + (n - 1) as u16));
                assert_eq!(l.gallery.runs[&i].params[0], 300.);
                press(l, P::Probe(1));
                if mode == 0 {
                    press(l, P::Probe(0));
                    adjust(l, 0, -12);
                }
            }
        }
        if name == "double-speed" {
            press(l, P::Probe(1));
            snap(
                l,
                "entry-area",
                "entering voltage integral against the same pole A",
            );
            press(l, P::Skip);
            press(l, P::Probe(2));
            snap(l, "exit-area", "leaving half at the end stop");
            press(l, P::Advance);
            snap(l, "stopped", "end stop after contact, zero velocity");
        }
        if i == 10 {
            press(l, P::Reset);
            snap(l, &format!("{name}-start"), "start node exposure");
            press(l, P::Run);
            l.gallery.advance(1_666_666_667);
            l.rebuild();
            assert_eq!(l.gallery.runs[&i].tick, 200);
            press(l, P::Run);
            snap(l, &format!("{name}-periods"), "compare standing envelope");
        }
    }
    if i == 56 {
        hom::extra(l, snap);
    }
    if i == 61 {
        press(l, P::Parameter(0));
        for _ in 0..12 {
            press(l, P::Change(-1))
        }
        for _ in 0..4 {
            press(l, P::Skip)
        }
        snap(l, "attenuated", "loss on squeezed axis");
    }
    if matches!(i, 80..=95) {
        cosmos::extra(l, snap);
    }
    if matches!(i, 64..=79) {
        matter::extra(l, snap);
    }
    if matches!(i, 32..=47) {
        transport::extra(l, snap);
    }
    if i == 31 {
        press(l, P::Parameter(3));
        press(l, P::Change(1));
        snap(l, "standing", "zero mean flux in standing wave");
    }
    if i == 8 {
        press(l, P::Parameter(3));
        press(l, P::Change(1));
        snap(l, "branch", "branch at recorded time");
    }
}
#[test]
#[ignore = "Run before exporting to catch unsupported states and buffer overflows"]
fn evidence_rehearsal() {
    let mut fail = vec![];
    let filter = std::env::var("PHYSICS_IDS").ok();
    let dir = std::env::temp_dir().join(format!(
        "physics-rehearsal-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut checked = 0;
    for (i, (id, _)) in CATALOG.iter().enumerate().skip(1) {
        if filter
            .as_ref()
            .is_some_and(|ids| !ids.is_empty() && !ids.split(',').any(|s| s == *id))
        {
            continue;
        }
        checked += 1;
        let res = std::panic::catch_unwind(|| {
            let mut l = start(&dir.join(id));
            press(&mut l, P::Domain(i / 8));
            press(&mut l, P::Open(i));
            experiment(&mut l, &mut |l, stage, _| {
                let (size, limit) = view::upload_budget(&l.scene());
                if size > limit {
                    panic!("{id} {stage} upload {size} exceeds {limit}")
                }
                assert!(
                    l.board.tiles.iter().all(|t| view::displayable(&t.text)),
                    "{id} {stage} glyph"
                );
            });
        });
        if res.is_err() {
            eprintln!("Failed {id}");
            fail.push(id)
        }
    }
    assert!(checked > 0);
    assert!(fail.is_empty(), "{fail:?}");
}

#[test]
#[ignore = "task quality-frames"]
fn quality_frames() {
    let rev = std::env::var("PHYSICS_REVISION").unwrap();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../dist/quality/q04")
        .join(&rev);
    let mut render = camera::<W, H>();
    let mut failed = vec![];
    let ids = std::env::var("PHYSICS_IDS")
        .unwrap_or_else(|_| CATALOG.iter().map(|t| t.0).collect::<Vec<_>>().join(","));
    for id in ids.split(',') {
        let i = CATALOG.iter().position(|v| v.0 == id).unwrap();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let folder = dir.join(id);
            assert!(!folder.exists(), "do not overwrite evidence");
            fs::create_dir_all(&folder).unwrap();
            let mut l = start(&folder);
            let mut frames = vec![];
            let mut snap = |l: &Lab, stage: &str, action: &str| {
                let g = &l.gallery;
                let (run, tick, values, params) = if g.menu {
                    (0, 0, json!([]), json!(null))
                } else if g.index == 0 {
                    let b = l.exp.track();
                    let n = b.now;
                    let mut v = vec![("摆角", n.theta, "rad"), ("角速度", n.omega, "rad/s")];
                    if let Some(period) = b.period {
                        v.push(("周期", period, "s"))
                    }
                    (
                        n.run_id,
                        n.tick,
                        json!(v),
                        json!([b.params.length_m, b.params.angle_rad, b.params.gravity_m_s2]),
                    )
                } else {
                    let r = &g.runs[&g.index];
                    if let Some((time, params, frame)) = &g.preview {
                        (r.run_id, *time, json!(frame.readings), json!(params))
                    } else {
                        (
                            r.run_id,
                            g.cursor.unwrap_or(r.tick),
                            json!(g.frame.readings),
                            json!(r.params),
                        )
                    }
                };
                let shift = if stage == "near" && i == 2 {
                    Mat4::from_translation(Vec3::new(-0.88, 0., 0.))
                } else {
                    Mat4::IDENTITY
                };
                let matrices =
                    eyes(stage == "near").map(|(vp, _)| vp * shift * l.placement.matrix());
                for eye in 0..if matches!(
                    stage,
                    "default"
                        | "middle"
                        | "replay"
                        | "last-sample"
                        | "return"
                        | "card"
                        | "home"
                        | "controller"
                        | "shell"
                        | "hand-turn"
                        | "enclosed"
                        | "outside-shell"
                        | "draw-arc"
                        | "same-bin"
                        | "coincidence-bin"
                        | "last-bin"
                        | "previous-peak"
                        | "dark-point-0"
                        | "normal-section"
                        | "pinhole-in"
                        | "insert-pulse"
                        | "meter-traces-1"
                ) || (i == 43 && matches!(stage, "before" | "after" | "near"))
                {
                    2
                } else {
                    1
                } {
                    let side = ["L", "R"][eye];
                    let name = format!("{stage}-{side}.png");
                    render(l, matrices, eye, &folder.join(&name));
                    let measured = if !g.menu && i > 0 && g.preview.is_none() {
                        g.runs[&i].samples.iter().find(|c| c.tick == tick)
                    } else {
                        None
                    };
                    frames.push(json!({"measurement":measured,"preview":g.preview.is_some(),"probe":g.probe,"cursor":g.cursor,"stage":stage,"eye":side,"file":name,"id":(!g.menu).then_some(CATALOG[g.index].0),"run":run,"tick":tick,"action":action,"readings":values,"params":params,"matrix":matrices[eye].to_cols_array()}));
                }
            };
            if i == 0 {
                snap(&l, "home", "cold start before input")
            }
            if i / 8 != 0 {
                press(&mut l, P::Domain(i / 8))
            }
            aim(&mut l, PanelAction(P::Open(i)), 1);
            snap(&l, "card", "hover");
            press(&mut l, P::Open(i));
            assert_eq!(l.gallery.index, i);
            snap(&l, "default", "arrival");
            if i == 0 {
                pendulum(&mut l, &mut snap)
            } else {
                experiment(&mut l, &mut snap)
            }
            aim(&mut l, PanelAction(P::Menu), 0);
            snap(&l, "back", "hover return");
            click(&mut l, PanelAction(P::Menu), 0);
            assert!(l.gallery.menu);
            snap(&l, "return", "return to catalog");
            fs::write(folder.join("manifest.json"),serde_json::to_vec_pretty(&json!({"id":id,"revision":rev,"source":"host","input":"host controller samples and solver clock","camera":{"size":[W,H],"source":"Quest 3 23ccf10 DEV01 FOV and size, simulated eye poses","fov":FOV,"ipd_m":0.064},"frames":frames})).unwrap()).unwrap();
        }));
        if result.is_err() {
            failed.push(id)
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
