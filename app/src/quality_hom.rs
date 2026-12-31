//! HOM operations through the same controller and history
//! used in the ordinary application. Never modify a source sweep point in place.
use super::*;

fn reading(l: &Lab, key: &str) -> f64 {
    l.gallery
        .frame
        .readings
        .iter()
        .find(|r| r.0 == key)
        .unwrap()
        .1
}

pub(super) fn extra(l: &mut Lab, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let index = 56;
    let settings = l.gallery.runs[&index].params.clone();
    assert_eq!(settings[0], 0.);
    assert!((settings[1] - std::f64::consts::FRAC_PI_2).abs() < 1e-10);
    // Compare orthogonal against the original parallel curve with the same
    // number-resolving readout. Changing detector readout preserves the prefix.
    if settings[2] > 0.5 {
        press(l, P::Parameter(2));
        press(l, P::Change(-1));
    }
    assert_eq!(l.gallery.runs[&index].params[2], 0.);
    assert!((reading(l, "符合率") - 0.5).abs() <= 0.05);
    snap(
        l,
        "orthogonal-counts",
        "zero delay at ninety degrees, photon-number mode unchanged from the A baseline",
    );

    adjust(l, 1, -6);
    press(l, P::Advance);
    let pair = [reading(l, "末次左光子"), reading(l, "末次右光子")];
    assert!(pair == [2., 0.] || pair == [0., 2.]);
    snap(
        l,
        "same-port",
        "one indistinguishable pair at zero delay, photon-number discrimination",
    );
    press(l, P::Parameter(2));
    press(l, P::Change(1));
    assert_eq!(l.gallery.runs[&index].tick, 1);
    let clicks = [reading(l, "末次左点击"), reading(l, "末次右点击")];
    assert_eq!(clicks, pair.map(|v| v.min(1.)));
    assert_eq!(reading(l, "符合数"), 0.);
    snap(
        l,
        "one-click",
        "same pair number and seed, one threshold click in the occupied output",
    );
    press(l, P::Parameter(2));
    press(l, P::Change(-1));

    let preserved = l.gallery.runs[&index].clone();
    press(l, P::Probe(5605));
    press(l, P::Probe(5603));
    fit_mount(l, 2, "wrong-bin", snap);
    assert!(l.board.tiles.iter().any(|t| t.text.contains("误选")));
    press(l, P::Probe(5602 + pair[1] as u16));
    fit_mount(l, 2, "same-bin", snap);
    assert_eq!(l.gallery.runs[&index], preserved);
    assert!(
        l.board
            .tiles
            .iter()
            .any(|t| t.text.contains("同端不算符合"))
    );

    adjust(l, 1, 6);
    for _ in 0..16 {
        press(l, P::Advance);
        if reading(l, "末次左光子") == 1. {
            break;
        }
    }
    assert_eq!(
        [reading(l, "末次左光子"), reading(l, "末次右光子")],
        [1., 1.]
    );
    press(l, P::Probe(5605));
    press(l, P::Probe(5603));
    fit_mount(l, 2, "coincidence-bin", snap);
    assert!(
        l.board
            .tiles
            .iter()
            .any(|t| t.text.contains("两端同时锁存"))
    );

    adjust(l, 1, -6);
    press(l, P::Probe(5640));
    fit_mount(l, 0, "scan-left", snap);
    fit_mount(l, 1, "scan-right", snap);
    let start = l.gallery.sweep.get(&index).map_or(0, Vec::len);
    // The chosen mechanical stops select [-100,+100] fs in steps of 10 fs.
    // These samples are displayed separately from the full SCI-04 scan.
    for j in 0..=20 {
        press(l, P::Probe(if j == 0 { 5600 } else { 5601 }));
        assert_eq!(l.gallery.runs[&index].params[0], -100. + 10. * j as f64);
        for _ in 0..4 {
            press(l, P::Skip);
        }
        assert_eq!(l.gallery.runs[&index].tick, 4096);
        press(l, P::Sample);
        if j == 10 {
            assert_eq!(reading(l, "符合数"), 0.);
        }
    }
    assert_eq!(l.gallery.sweep[&index].len(), start + 21);
    snap(
        l,
        "measured-sweep",
        "twenty-one independent 4096-trial points with fixed polarization and readout",
    );
    let last = l.gallery.runs[&index].run_id;
    press(l, P::Probe(5601));
    assert_eq!(l.gallery.runs[&index].run_id, last);
    snap(
        l,
        "scan-stop",
        "the upper stop refused an additional position",
    );
    press(l, P::Probe(5650));

    for (offset, stage) in [(16, "sixty-fs"), (10, "zero-fs")] {
        if offset == 10 {
            press(l, P::Probe(5651));
        }
        let row = start + offset;
        let old = l.gallery.sweep[&index][row].1.clone();
        press(l, P::Probe(5700 + row as u16));
        let &(_, _, to) = l.board.mounts.iter().find(|m| m.0 == 3).unwrap();
        drag(l, PanelAction(P::Mount(3)), to, |l| {
            snap(
                l,
                &format!("{stage}-moving"),
                "pull the selected measured bar into the recall stop",
            )
        });
        let restored = &l.gallery.runs[&index];
        assert_eq!(l.gallery.cursor, Some(old.tick));
        assert_eq!(restored.parent, Some((old.run_id, old.tick)));
        assert_eq!(restored.params, old.params);
        assert_eq!(restored.seed, old.seed);
        assert_eq!(restored.tick, old.tick);
        assert_eq!(l.gallery.sweep[&index][row].1, old);
        assert_eq!(l.gallery.frame, old.frame(old.tick).unwrap());
        assert_eq!(
            restored.samples.last().unwrap().readings,
            old.samples.last().unwrap().readings
        );
        snap(
            l,
            stage,
            "recall the original settings, detector latches and event prefix without replacing the source",
        );
    }
}
