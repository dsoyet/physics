//! Host hand samples and colour readback. No alternate geometry or labels.
use super::*;
use model::lab::CATALOG;
use protocol::{Hand, Panel as P, Target::*};
use serde_json::json;
use std::path::Path;
const W: u32 = 1680;
const H: u32 = 1760;
// Resolution from DEV-01. Simulated asymmetric frusta, not device telemetry.
const FOV: [[f32; 4]; 2] = [[-0.91, 0.79, -0.86, 0.86], [-0.79, 0.91, -0.86, 0.86]];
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
    l.exp.b.as_mut().unwrap().advance(5142);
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

fn experiment(l: &mut Lab, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let i = l.gallery.index;
    let end = l.gallery.runs[&i].clock.1;
    // Record a full A before changing the preparation. Compare at the same tick.
    press(l, P::Run);
    assert!(l.gallery.advance(10_000_000_000));
    l.rebuild();
    press(l, P::Sample);
    press(l, P::Compare);
    snap(l, "reference", "A at end");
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
    let dx = if i == 25 {
        -0.20
    } else if d.default >= d.max {
        -0.055
    } else {
        0.055
    };
    let t = PanelAction(P::Handle(j));
    let from = l.gallery.runs[&i].run_id;
    drag(l, t, p + Vec3::X * dx, |l| {
        snap(l, "action", "device held before release");
        snap(l, "near", "same instant from left");
    });
    assert_ne!(from, l.gallery.runs[&i].run_id, "device did not commit");
    snap(l, "counter", "changed condition, compare to A");
    if i == 2 {
        press(l, P::Run);
        assert!(l.gallery.advance(10_000_000_000));
        l.rebuild();
        snap(l, "swapped", "exchanged finish order vs A");
    }
    if i == 2 || i == 25 {
        let point = view::center(&l.scene(), t);
        drag(l, t, point - Vec3::X * dx, |_| {});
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
    } else {
        vec![("before", 0), ("middle", end / 2), ("after", end)]
    };
    for (stage, tick) in schedule {
        let ns = (tick * 10_000_000_000u64).div_ceil(end);
        assert!(l.gallery.advance(ns - prev));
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
    press(l, P::Chart(0));
    snap(l, "chart", "instrument history");
    press(l, P::Chart(2));
    press(l, P::Chart(5));
    snap(l, "replay", "locate measured event");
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
    let ids = std::env::var("PHYSICS_IDS").unwrap();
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
                    (
                        r.run_id,
                        g.cursor.unwrap_or(r.tick),
                        json!(g.frame.readings),
                        json!(r.params),
                    )
                };
                let shift = if stage == "near" && i == 2 {
                    Mat4::from_translation(Vec3::new(-0.88, 0., 0.))
                } else {
                    Mat4::IDENTITY
                };
                let matrices =
                    eyes(stage == "near").map(|(vp, _)| vp * shift * l.placement.matrix());
                for eye in
                    0..if matches!(stage, "default" | "middle" | "replay" | "return" | "card") {
                        2
                    } else {
                        1
                    }
                {
                    let side = ["L", "R"][eye];
                    let name = format!("{stage}-{side}.png");
                    render(l, matrices, eye, &folder.join(&name));
                    frames.push(json!({"stage":stage,"eye":side,"file":name,"id":(!g.menu).then_some(CATALOG[g.index].0),"run":run,"tick":tick,"action":action,"readings":values,"params":params,"matrix":matrices[eye].to_cols_array()}));
                }
            };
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
            fs::write(folder.join("manifest.json"),serde_json::to_vec_pretty(&json!({"id":id,"revision":rev,"source":"host","input":"host controller samples and solver clock","camera":{"size":[W,H],"source":"M01 DEV01 size, simulated frusta","fov":FOV,"ipd_m":0.064},"frames":frames})).unwrap()).unwrap();
        }));
        if result.is_err() {
            failed.push(id)
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
