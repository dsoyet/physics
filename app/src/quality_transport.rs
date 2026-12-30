//! Recorded manipulations of thermodynamic and fluid instruments, through the
//! regular control surface. A film can only seek into an already solved prefix.
use super::*;

fn turn(l: &mut Lab, j: usize, steps: i32) {
    press(l, P::Parameter(j));
    for _ in 0..steps.unsigned_abs() {
        press(l, P::Change(steps.signum()));
    }
}

fn seek(l: &mut Lab, action: P, dest: u64, name: &str, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let run = &l.gallery.runs[&l.gallery.index];
    let end = run.tick;
    let pos = l.gallery.cursor.unwrap_or(end);
    assert!(end > 0 && dest <= end);
    let handle = PanelAction(action);
    let dx = 1.1 * (dest as f32 - pos as f32) / end as f32;
    let target = view::center(&l.scene(), handle) + Vec3::X * dx;
    drag(l, handle, target, |l| {
        assert_eq!(l.gallery.cursor, Some(dest));
        snap(
            l,
            name,
            "drag a physical time grip across a recorded prefix",
        );
    });
}

fn grip(
    l: &mut Lab,
    field: usize,
    steps: i32,
    name: &str,
    snap: &mut impl FnMut(&Lab, &str, &str),
) {
    let t = PanelAction(P::Handle(field));
    let target = view::center(&l.scene(), t) + Vec3::X * 0.05 * steps as f32;
    drag(l, t, target, |l| {
        snap(
            l,
            name,
            "hold the instrument while adjusting the configuration",
        )
    });
}

fn wait_archive(l: &mut Lab, msg: &str) {
    let start = std::time::Instant::now();
    while l.scene().message != msg {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "archive reply: {}",
            l.message
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
        send(l, Hand::default(), 0);
    }
}

fn clamp(l: &mut Lab, snap: &mut impl FnMut(&Lab, &str, &str)) {
    // Use independently tracked hands to narrow the jaws and move the
    // flowmeter to the inlet. Both changes are committed upon release.
    let handles = [0, 3].map(|j| view::center(&l.scene(), PanelAction(P::Handle(j))));
    for (delta, down) in [(0., false), (0., true), (1., true), (1., false)] {
        let hands = std::array::from_fn(|side| {
            let p = handles[side] + Vec3::X * [-0.05, -0.75][side] * delta;
            script::aimed(l, p, side, down)
        });
        l.frame(Input {
            focused: true,
            head: Mat4::IDENTITY,
            time_ns: l.now,
            hands,
            ..Default::default()
        });
        if down && delta > 0. {
            snap(
                l,
                "pinch",
                "left hand narrows throat, right moves station to inlet",
            );
        }
    }
    let params = &l.gallery.runs[&42].params;
    assert!((params[0] - 0.5).abs() < 1e-8 && (params[3] + 0.8).abs() < 1e-8);
}

pub(super) fn extra(l: &mut Lab, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let i = l.gallery.index;
    match i {
        32 => {
            press(l, P::Probe(2));
            let spot = view::center(&l.scene(), PanelAction(P::Handle(0)));
            send(l, script::aimed(l, spot, 0, false), 0);
            snap(
                l,
                "controller",
                "hold the two velocity origins on the controller rack",
            );
            seek(l, P::Probe(4000), 492, "shell", snap);
        }
        33 => {
            press(l, P::Reset);
            press(l, P::Probe(2));
            snap(
                l,
                "unmounted",
                "both thermal boundaries removed before the stroke",
            );
            press(l, P::Probe(3));
            snap(l, "reservoir-connected", "connect the left reservoir");
            press(l, P::Probe(0));
            snap(l, "sleeve", "fit the right insulating layer");
            adjust(l, 0, 1);
            grip(l, 0, -1, "half-target", snap);
            for _ in 0..4 {
                press(l, P::Skip);
            }
            seek(l, P::Probe(4000), 600, "push", snap);
            seek(l, P::Probe(4000), 1200, "end-stop", snap);
        }
        34 => {
            adjust(l, 1, -1);
            for _ in 0..4 {
                press(l, P::Skip);
            }
            for (j, name) in ["couple-hot", "insulate", "couple-cold", "insulate-return"]
                .into_iter()
                .enumerate()
            {
                let tick = j as u64 * 300;
                press(l, P::Locate(tick));
                snap(l, name, "select a recorded connection at a cycle junction");
                seek(
                    l,
                    P::Probe(4000),
                    tick + 150,
                    &format!("stroke-{}", j + 1),
                    snap,
                );
            }
            seek(l, P::Probe(4000), 1200, "closed", snap);
        }
        35 => {
            press(l, P::Reset);
            adjust(l, 1, -10);
            adjust(l, 0, -4);
            aim(l, PanelAction(P::Run), 1);
            snap(l, "partition", "aim at the physical partition latch");
            press(l, P::Run);
            l.gallery.advance(1_250_000_000);
            l.rebuild();
            snap(
                l,
                "opened",
                "remove partition and start the same seeded gas",
            );
            press(l, P::Probe(2));
            snap(
                l,
                "mid-slice",
                "count displayed tracers left of the moved plane",
            );
            press(l, P::Probe(3));
            snap(l, "right-slice", "shift plane right without resampling");
            for _ in 0..4 {
                press(l, P::Skip);
            }
            press(l, P::Probe(1));
            seek(l, P::Rewind, 600, "entropy-a", snap);
            seek(l, P::Rewind, 742, "entropy-b", snap);
            adjust(l, 0, 4);
            press(l, P::Probe(1));
            snap(l, "rebinned", "same particles and time, finer bins");
        }
        36 => {
            adjust(l, 1, -1);
            press(l, P::Probe(2));
            snap(
                l,
                "tracer",
                "select the first tracer from the preserved random history",
            );
            let end = l.gallery.runs[&i].tick;
            seek(l, P::Probe(4000), end / 2, "ellipsoid", snap);
        }
        37 => {
            press(l, P::Reset);
            grip(l, 2, 1, "peak", snap);
            press(l, P::Probe(1));
            snap(
                l,
                "unwrapped",
                "same two peaks with temperature sensor aligned",
            );
        }
        38 => {
            press(l, P::Reset);
            adjust(l, 1, 2);
            press(l, P::Probe(2));
            snap(l, "apart", "prepare the separated blocks before contact");
            press(l, P::Probe(0));
            snap(l, "touch", "join the cold face to the hot face");
            press(l, P::Advance);
            snap(l, "conduct", "first physical tick of conduction");
        }
        39 => {
            press(l, P::Reset);
            grip(l, 2, -2, "plane", snap);
            press(l, P::Skip);
            press(l, P::Skip);
            press(l, P::Sample);
            let captured = l.gallery.runs[&i].clone();
            assert_eq!(captured.tick, 600);
            press(l, P::Save);
            wait_archive(l, "已保存配方与模拟读数");
            snap(l, "saved", "save at physical time 360 s");
            press(l, P::Reset);
            press(l, P::Load);
            wait_archive(l, "配方与样本核对完成");
            assert_eq!(l.gallery.runs[&i], captured);
            snap(
                l,
                "loaded",
                "verify the same mid-plateau sample after reopening",
            );
            press(l, P::Advance);
            snap(
                l,
                "resumed",
                "advance one clock tick beyond the saved point",
            );
            press(l, P::Skip);
            press(l, P::Skip);
            seek(l, P::Probe(4000), 970, "before-break", snap);
            seek(l, P::Probe(4000), 1030, "past-break", snap);
        }
        40 => {
            turn(l, 1, -2);
            grip(l, 2, -1, "move-center", snap);
            press(l, P::Sample);
            snap(
                l,
                "center-half",
                "middle container at the same half metre depth",
            );
            assert!((l.gallery.frame.readings[0].1 - 4905.).abs() < 1e-6);
        }
        42 => {
            turn(l, 2, -2);
            adjust(l, 0, 1);
            clamp(l, snap);
            press(l, P::Run);
            l.gallery.advance(375_000_000);
            l.rebuild();
            press(l, P::Run);
            snap(l, "slug-inlet", "follow the first 50 ms dye slug at inlet");
            grip(l, 3, 8, "move-gauge", snap);
            press(l, P::Run);
            l.gallery.advance(1_650_000_000);
            l.rebuild();
            press(l, P::Run);
            assert_eq!(l.gallery.runs[&i].tick, 243);
            snap(
                l,
                "slug-throat",
                "same injection at half area after 0.81 seconds",
            );
        }
        45 => {
            let mut gates = l
                .board
                .tiles
                .iter()
                .filter_map(|t| {
                    if let Some(P::Locate(n)) = t.action {
                        Some(n)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            gates.sort_unstable();
            assert_eq!(gates.len(), 2);
            for j in [1, 0] {
                press(l, P::Locate(gates[j]));
                snap(
                    l,
                    ["first-gate", "last-gate"][j],
                    "pin the first recorded tick after gate crossing",
                );
            }
        }
        46 => {
            press(l, P::Probe(2));
            snap(l, "front-cut", "translate the section toward the viewer");
            press(l, P::Probe(1));
            snap(
                l,
                "rear-cut",
                "translate behind the rotation axis, same frozen view",
            );
            press(l, P::Probe(0));
            snap(l, "axial", "center the section on the rotation axis");
            grip(l, 1, 3, "gauge", snap);
        }
        47 => {
            press(l, P::Probe(4));
            snap(
                l,
                "needles-out",
                "remove the lower and upper streakline injectors",
            );
            press(l, P::Probe(2));
            snap(
                l,
                "lower-injection",
                "insert lower dye needle on the release grid",
            );
            press(l, P::Probe(3));
            snap(
                l,
                "upper-injection",
                "insert upper dye needle in the same capture",
            );
            adjust(l, 2, -3);
            press(l, P::Probe(1));
            seek(l, P::Probe(4000), 50, "drag-min", snap);
            seek(l, P::Probe(4000), 130, "drag-next", snap);
        }
        _ => (),
    }
}
