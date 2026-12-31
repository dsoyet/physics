use super::*;

fn meter(l: &Lab, name: &str) -> f64 {
    l.gallery
        .frame
        .readings
        .iter()
        .find(|r| r.0 == name)
        .unwrap_or_else(|| panic!("missing {name}"))
        .1
}

fn grip(l: &mut Lab, j: usize, n: i32, label: &str, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let target = PanelAction(P::Handle(j));
    let i = l.gallery.index;
    let first = l.gallery.runs[&i].params[j];
    let chosen = model::lab::lookup(i).unwrap().0.params[j].detent(first, n);
    let endpoint = view::center(&l.scene(), target) + Vec3::X * (n as f32 * 0.05);
    drag(l, target, endpoint, |l| {
        let (_, params, _) = l.gallery.preview.as_ref().unwrap();
        assert_eq!(params[j], chosen);
        snap(l, label, "held on physical detent, not yet committed");
    });
    assert_eq!(l.gallery.runs[&i].params[j], chosen);
}

fn scrub(l: &mut Lab, fraction: f32, label: &str, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let original = l.gallery.runs[&l.gallery.index].clone();
    let target = PanelAction(P::Probe(4000));
    let start = view::center(&l.scene(), target);
    let prior = l.gallery.cursor.unwrap_or(original.tick);
    let end = (original.tick as f32 * fraction).round() as u64;
    let dx = 1.1 * (end as f32 - prior as f32) / original.tick as f32;
    drag(l, target, start + Vec3::X * dx, |l| {
        assert_eq!(l.gallery.cursor, Some(end));
        snap(
            l,
            label,
            "drag the selected instrument through the saved record",
        );
    });
    assert_eq!(l.gallery.runs[&l.gallery.index], original);
    assert_eq!(l.gallery.frame, original.frame(end).unwrap());
}

pub(super) fn extra(l: &mut Lab, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let i = l.gallery.index;
    match i {
        64 => {
            // Same train, no change of inertial frame during the two picks.
            press(l, P::Probe(1));
            snap(
                l,
                "raised-rail",
                "raise the x-ct chart and compare the two simultaneous slices",
            );
            fit_mount(l, 0, "fold-clocks", snap);
            fit_mount(l, 0, "raise-clocks", snap);
            assert_eq!(l.gallery.runs[&i].params[2], 0.);
            for (tick, label, h) in [
                (0, "event-start", 0.),
                (300, "event-mirror", 2.),
                (600, "event-return", 0.),
            ] {
                press(l, P::Locate(tick));
                assert_eq!(l.gallery.cursor, Some(tick));
                assert!((meter(l, "光高度") - h).abs() < 1e-8);
                snap(
                    l,
                    label,
                    "select numbered mirror event and cross-check both clocks",
                );
                if tick < 600 {
                    let (t, stage, reading, k) = if tick == 0 {
                        (1., "station-one", "接收左", 4)
                    } else {
                        (3., "station-three", "接收右", 7)
                    };
                    assert_eq!(meter(l, reading), t);
                    scrub(l, t as f32 / 5., stage, snap);
                    let f = &l.gallery.frame;
                    let camera = f.handles[2].0;
                    let ray = f.balls[k].0;
                    let slice = f.handles[1].0;
                    assert!((ray[0] - camera[0]).abs() < 1e-8 && (ray[1] - slice[1]).abs() < 1e-8);
                }
            }
            let emission = [meter(l, "车厢左闪"), meter(l, "车厢右闪")];
            grip(l, 3, -1, "hide-receiver", snap);
            assert_eq!(l.gallery.runs[&i].params[3], 0.);
            press(l, P::Probe(2));
            assert_eq!(emission, [meter(l, "车厢左闪"), meter(l, "车厢右闪")]);
            snap(
                l,
                "emission-left",
                "measure emission with the reception overlay disabled",
            );
            press(l, P::Probe(3));
            snap(
                l,
                "emission-right",
                "read the other end without reception marks",
            );
            fit_mount(l, 1, "remove-pulse", snap);
            let current = l.gallery.runs[&i].clone();
            press(l, P::Run);
            assert!(!l.gallery.playing && l.gallery.runs[&i] == current);
            snap(
                l,
                "empty-emitter",
                "a missing light pulse blocks the launch",
            );
            fit_mount(l, 1, "insert-pulse", snap);
            // The first Run socket at rest is the emitter in the carriage.
            let pulse = aim(l, PanelAction(P::Run), 1);
            assert!(pulse.x < 0. && pulse.y < 0.);
            press(l, P::Run);
            assert!(l.gallery.advance(2_500_000_000));
            l.rebuild();
            assert!((meter(l, "车载钟") - 2.).abs() < 1e-8);
            snap(l, "fired", "release the pulse from the onboard emitter");
            scrub(l, 0.5, "pulse-grip", snap);
        }
        67 => {
            for (tick, label) in [(240, "receive-two"), (960, "receive-eight")] {
                press(l, P::Locate(tick));
                assert_eq!(l.gallery.cursor, Some(tick));
                let year = tick as f64 / 120.;
                assert!((meter(l, "地球钟") - year).abs() < 1e-9);
                let x = l.gallery.runs[&i].params[0] * year.min(10. - year);
                assert!((meter(l, "收到地球") - (year - x)).abs() < 1e-9);
                snap(
                    l,
                    label,
                    "select ground reception stamp and compare the two light signals",
                );
            }
            scrub(l, 0.49, "traveller-grip", snap);
        }
        68 => {
            assert_eq!(meter(l, "横向梯度"), 0.);
            grip(l, 1, 1, "field-switch", snap);
            grip(l, 0, -6, "smaller-radius", snap);
            press(l, P::Skip);
            press(l, P::Skip);
            assert!((l.gallery.runs[&i].params[0] - 0.025).abs() < 1e-8);
            let ratio = meter(l, "径向梯度") / meter(l, "横向梯度");
            assert!((ratio + 2.).abs() < 0.005);
            snap(
                l,
                "half-radius",
                "same elapsed time and field, half initial cloud radius",
            );
        }
        69 => {
            grip(l, 0, -11, "lower-platform", snap);
            let held = l.gallery.runs[&i].clone();
            assert_eq!(held.params[0], 1.25);
            adjust(l, 0, -1);
            assert_eq!(held, l.gallery.runs[&i]);
            assert!(l.scene().message.contains("限位"));
            snap(
                l,
                "horizon-limit",
                "one more detent toward the horizon is rejected",
            );
        }
        70 => {
            assert_eq!(meter(l, "环半径"), 1.);
            grip(l, 0, 5, "leave-axis", snap);
            press(l, P::Skip);
            let images = [meter(l, "正像"), meter(l, "负像")];
            assert!((images[0] * images[1] + 1.).abs() < 1e-10);
            snap(
                l,
                "two-images",
                "restore two signed images after leaving the Einstein ring",
            );
            grip(l, 1, 4, "turn-beams", snap);
            press(l, P::Skip);
            press(l, P::Probe(3));
            assert_eq!(images, [meter(l, "正像"), meter(l, "负像")]);
            snap(
                l,
                "lift-sky",
                "move the sky ruler forward after rotating the beam model",
            );
        }
        72 => {
            assert!(l.gallery.frame.readings.iter().all(|r| r.0 != "散射角"));
            adjust(l, 1, -15);
            adjust(l, 0, -1);
            grip(l, 2, -1, "before-bragg", snap);
            assert!(meter(l, "布拉格残差") > 0.);
            adjust(l, 2, 1);
            press(l, P::Probe(11));
            snap(l, "away-from-spot", "screen shutter at 45 degrees");
            press(l, P::Probe(12));
            assert!(meter(l, "布拉格残差").abs() < 1e-8 && (meter(l, "散射角") - 60.).abs() < 1e-8);
            snap(l, "at-bragg", "screen shutter registers the 60 degree peak");
            adjust(l, 2, 1);
            press(l, P::Probe(12));
            assert!(meter(l, "布拉格残差") < 0.);
            snap(
                l,
                "past-bragg",
                "past the Ewald sphere at the same shutter position",
            );
        }
        73 => {
            // 'basis' left the 100 channel selected with unequal factors.
            assert_eq!(l.gallery.runs[&i].params[0], 1.25);
            adjust(l, 0, -1);
            assert_eq!(meter(l, "100强度"), 0.);
            grip(l, 1, 1, "detector-to-even", snap);
            assert_eq!(meter(l, "110强度"), 4.);
            press(l, P::Skip);
            snap(
                l,
                "even-channel",
                "equal factors add in phase in the 110 channel",
            );
            grip(l, 1, -1, "detector-to-odd", snap);
            press(l, P::Skip);
            assert_eq!(meter(l, "100强度"), 0.);
            snap(
                l,
                "zero-vector",
                "matched factors cancel, zero resultant has no stem",
            );
        }
        74 => {
            assert!(meter(l, "群速").abs() < 1e-10);
            fit_mount(l, 0, "packet-selection", snap);
            let x = meter(l, "包络中心");
            assert!((x - 10.).abs() < 1e-9);
            let q = l.gallery.frame.balls[48].0;
            let left = l.gallery.frame.balls[4].0;
            let right = l.gallery.frame.balls[16].0;
            assert!((q[0] - left[0] - 0.24).abs() < 1e-9 && (right[0] - q[0] - 0.24).abs() < 1e-9);
            for (id, label) in [(2, "pin-envelope"), (3, "pin-phase")] {
                press(l, P::Probe(id));
                assert_eq!(l.gallery.probe, id);
                snap(
                    l,
                    label,
                    "select the envelope and phase markers independently at the zone edge",
                );
            }
        }
        75 => {
            grip(l, 1, -8, "acoustic-cursor", snap);
            adjust(l, 1, -8);
            assert!(
                meter(l, "声学支").abs() < 1e-8
                    && (meter(l, "轻位移") - meter(l, "重位移")).abs() < 1e-9
            );
            press(l, P::Probe(1));
            snap(
                l,
                "acoustic-origin",
                "equal displacement in the acoustic zero mode, enlarged first cell",
            );
            grip(l, 2, 1, "choose-optical", snap);
            grip(l, 1, 2, "optical-cursor", snap);
            press(l, P::Probe(1));
            press(l, P::Slow);
            press(l, P::Run);
            for stage in ["optical-a", "optical-b"] {
                assert!(l.gallery.advance(2_000_000_000));
                l.rebuild();
                snap(
                    l,
                    stage,
                    "enlarged first cell at quarter speed, white rings from A",
                );
            }
            assert_eq!(l.gallery.runs[&i].tick, 120);
            press(l, P::Run);
        }
        76 => {
            grip(l, 2, 3, "window-slide", snap);
            adjust(l, 0, -5);
            assert!(meter(l, "带宽").abs() < 1e-10);
            press(l, P::Probe(1));
            snap(l, "open-clasp", "zero hopping, disconnected orbitals");
            press(l, P::Probe(0));
            snap(
                l,
                "join-ring",
                "close the ring while levels are still degenerate",
            );
            grip(l, 0, 5, "split-levels", snap);
            grip(l, 4, 3, "select-state", snap);
            assert_eq!(meter(l, "态数"), 32.);
            assert!((meter(l, "带宽") - 2.).abs() < 1e-8);
            snap(
                l,
                "phase-step",
                "bind the selected level to phase increments on 32 sites",
            );
        }
        77 => {
            press(l, P::Probe(2));
            snap(l, "unclamp", "remove the voltage clips");
            press(l, P::Probe(1));
            snap(
                l,
                "hole-cut",
                "reattach both clips and inspect the hole voltage profile",
            );
            let holes = meter(l, "霍尔项");
            grip(l, 2, -1, "electron-switch", snap);
            assert!((meter(l, "霍尔项") + holes).abs() < 1e-12);
            snap(l, "electron-cut", "same field, opposite carrier sign");
            for (delta, label) in [(5, "zero-field"), (2, "weak-field"), (3, "opposite-field")] {
                adjust(l, 0, delta);
                assert_eq!(l.gallery.probe, 1);
                assert!((meter(l, "电压") - meter(l, "霍尔项") - 0.00003).abs() < 1e-12);
                snap(
                    l,
                    label,
                    "controlled steady field sweep with fixed wiring and bias",
                );
            }
            assert!((meter(l, "霍尔项") - holes).abs() < 1e-12);
        }
        78 => {
            let first = meter(l, "选态能量");
            grip(l, 2, -1, "select-edge", snap);
            assert!((meter(l, "选态能量") + first).abs() < 1e-9 && meter(l, "边界权重") > 0.6);
            for _ in 0..3 {
                press(l, P::Skip);
            }
            scrub(l, 0.66, "momentum-grip", snap);
            let run = &l.gallery.runs[&i];
            let ka = std::f64::consts::TAU * l.gallery.cursor.unwrap() as f64 / run.clock.1 as f64;
            let (_, tip, _) = l
                .gallery
                .frame
                .lines
                .iter()
                .find(|line| line.2 == model::lab::WHITE)
                .unwrap();
            assert!((tip[0] - 0.21 - 0.14 * run.params[0] * ka.cos()).abs() < 1e-9);
            assert!((tip[1] - 0.14 - 0.14 * run.params[0] * ka.sin()).abs() < 1e-9);
            assert!(
                l.board
                    .tiles
                    .iter()
                    .any(|t| t.text.contains(&format!("ka = {ka:.4} rad")))
            );
        }
        79 => {
            adjust(l, 0, -6);
            grip(l, 3, -2, "move-off-crossing", snap);
            // The earlier spectral-state step selected 8 before refinement.
            assert_eq!(l.gallery.runs[&i].params[4], 8.);
            press(l, P::Probe(101));
            assert_eq!(l.gallery.runs[&i].params[4], 7.);
            let energy = meter(l, "选态能量");
            let w = meter(l, "边界权重");
            let distribution = |l: &Lab| {
                l.gallery
                    .frame
                    .lines
                    .iter()
                    .filter(|v| v.0[1] == -0.57)
                    .map(|v| v.1[1])
                    .collect::<Vec<_>>()
            };
            let a = distribution(l);
            press(l, P::Probe(102));
            assert_eq!(l.gallery.runs[&i].params[4], 8.);
            assert!((meter(l, "选态能量") - energy).abs() > 1e-4);
            assert_ne!(distribution(l), a);
            snap(
                l,
                "pick-upper",
                "select upper strip branch away from the crossing",
            );
            press(l, P::Probe(101));
            assert_eq!(l.gallery.runs[&i].params[4], 7.);
            assert_eq!(distribution(l), a);
            assert_eq!(meter(l, "边界权重"), w);
            snap(
                l,
                "pick-lower",
                "reselect the lower branch and recover the same site weights",
            );
        }
        _ => (),
    }
}
