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
    let handles = [4310, 4311].map(|n| view::center(&l.scene(), PanelAction(P::Probe(n))));
    let before = l.gallery.runs[&42].clone();
    for (delta, down) in [(0., false), (0., true), (1., true), (1., false)] {
        let hands = std::array::from_fn(|side| {
            let p = handles[side] + Vec3::Y * [-0.05, 0.05][side] * delta;
            script::aimed(l, p, side, down)
        });
        l.frame(Input {
            focused: true,
            head: Mat4::IDENTITY,
            time_ns: l.now,
            hands,
            ..Default::default()
        });
        if down {
            assert_eq!(l.gallery.drawing.len(), 4);
            assert_eq!(l.gallery.runs[&42], before);
            if delta == 0. {
                snap(l, "jaws", "both clamps grasped with independent hand rays");
            } else {
                snap(
                    l,
                    "pinch",
                    "upper and lower jaws move toward each other, inlet fixed",
                );
            }
        }
    }
    let params = &l.gallery.runs[&42].params;
    assert!((params[0] - 0.5).abs() < 1e-8 && (params[3] + 0.8).abs() < 1e-8);
    assert_eq!(params[1..], before.params[1..]);
    snap(l, "latched", "jaws at half area after simultaneous release");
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
            let run = &l.gallery.runs[&34];
            assert_eq!(run.tick, 0);
            assert!(run.samples.is_empty());
            let id = run.run_id;
            snap(
                l,
                "empty",
                "new 600 K and 300 K manual cycle with no samples",
            );
            for (j, name) in ["couple-hot", "insulate", "couple-cold", "insulate-return"]
                .into_iter()
                .enumerate()
            {
                press(l, P::Probe(4300 + j as u16));
                snap(l, name, "join a reservoir or the insulating sleeve");
                let handle = 8 + j as u8;
                let &(_, a, b) = l.board.mounts.iter().find(|t| t.0 == handle).unwrap();
                aim(l, PanelAction(P::Mount(handle)), 1);
                for point in [a, a.lerp(b, 0.5), b] {
                    send(l, script::aimed(l, point, 1, true), 1);
                    if point != a && point != b {
                        assert_eq!(l.gallery.runs[&34].samples.len(), j);
                        let (tick, _, preview) = l.gallery.preview.as_ref().expect("stroke clock");
                        assert_eq!(*tick, 300 * j as u64 + 150);
                        assert_eq!(*preview, l.gallery.runs[&34].frame(*tick).unwrap());
                        snap(
                            l,
                            &format!("stroke-{}", j + 1),
                            "pull or push the hand lever without automatic playback",
                        );
                    }
                }
                send(l, script::aimed(l, b, 1, false), 1);
                let run = &l.gallery.runs[&34];
                assert_eq!(run.run_id, id);
                assert_eq!(run.tick, (j + 1) as u64 * 300);
                assert_eq!(run.samples.len(), j + 1);
                assert_eq!(run.samples[j].tick, run.tick);
                snap(
                    l,
                    &format!("end-{}", j + 1),
                    "capture the endpoint from the completed stroke",
                );
            }
            let cycle = l.gallery.runs[&34].clone();
            press(l, P::Chart(0));
            snap(
                l,
                "four-samples",
                "four independent junction readings on the new cycle",
            );
            press(l, P::Chart(5));
            snap(
                l,
                "closed",
                "replay the recorded closure with all four samples",
            );
            seek(l, P::Probe(4000), 750, "manual-replay", snap);
            assert_eq!(l.gallery.runs[&34], cycle);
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
            adjust(l, 3, -15);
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
            for (time, name) in [(50, "drag-min"), (90, "drag-half"), (130, "drag-next")] {
                seek(l, P::Probe(4000), time, name, snap);
                assert!(l.board.tiles.iter().any(|t| t.text == "相邻谷间隔 0.33 s"));
                for tick in [50, 90, 130] {
                    assert!(
                        l.board
                            .tiles
                            .iter()
                            .any(|t| t.action == Some(P::Locate(tick)))
                    );
                }
            }
        }
        _ => (),
    }
}
