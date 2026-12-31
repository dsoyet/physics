//! Distinguishing instrument operations after the ordinary run, using the
//! production control anchors, hand samples and clocks. No direct state edits.
use super::*;

fn hold(
    l: &mut Lab,
    snap: &mut impl FnMut(&Lab, &str, &str),
    key: P,
    dx: f32,
    name: &str,
    action: &str,
) {
    let h = PanelAction(key);
    let at = view::center(&l.scene(), h);
    drag(l, h, at + Vec3::X * dx, |lab| snap(lab, name, action));
}
fn go(l: &mut Lab, ticks: u64) {
    let i = l.gallery.index;
    let run = &l.gallery.runs[&i];
    let prev = run.tick;
    let ns = (ticks * 10_000_000_000).div_ceil(run.clock.1);
    press(l, P::Run);
    assert!(l.gallery.advance(ns));
    l.rebuild();
    assert_eq!(l.gallery.runs[&i].tick, prev + ticks);
}

pub(super) fn extra(l: &mut Lab, snap: &mut impl FnMut(&Lab, &str, &str)) {
    let i = l.gallery.index;
    match i {
        80 => {
            hold(
                l,
                snap,
                P::Probe(4000),
                -0.55,
                "withdraw",
                "move the spectrometer back along its recorded rail",
            );
            assert_eq!(l.gallery.cursor, Some(600));
            hold(
                l,
                snap,
                P::Probe(4000),
                0.55,
                "dock",
                "align the moving entrance slit",
            );
            assert_eq!(l.gallery.cursor, Some(1200));
            press(l, P::Probe(3));
            snap(l, "line-three", "locate the third level reference");
            press(l, P::Probe(8));
            snap(
                l,
                "line-eight",
                "compare an upper-series line on the wavelength scale",
            );
        }
        81 => {
            let previous = l.gallery.runs[&i].params.clone();
            hold(
                l,
                snap,
                P::Handle(2),
                0.2,
                "broaden",
                "increase linewidth while holding field and viewing angle",
            );
            assert_eq!(&l.gallery.runs[&i].params[..2], &previous[..2]);
            press(l, P::Skip);
            snap(
                l,
                "wide-pair",
                "axial and side spectra with a common broader line shape",
            );
        }
        82 => {
            let end = l.gallery.runs[&i].tick;
            hold(
                l,
                snap,
                P::Rewind,
                1.14,
                "lifetimes",
                "final recorded survival count in the laboratory clock",
            );
            assert_eq!(l.gallery.cursor, Some(end));
        }
        83 => {
            hold(
                l,
                snap,
                P::Handle(2),
                -0.30,
                "transverse-grip",
                "rotate the exit axis perpendicular to the boost",
            );
            assert!(l.gallery.runs[&i].params[2].abs() < 1e-10);
            adjust(l, 1, -6);
            snap(
                l,
                "back-to-back",
                "two transverse daughter momenta, parent at rest",
            );
            adjust(l, 1, 6);
            press(l, P::Sample);
            snap(
                l,
                "transverse-boost",
                "same decay at beta 0.6 with non-collinear arrows",
            );
            let f = &l.gallery.frame;
            assert!(
                f.readings
                    .iter()
                    .any(|&(k, v, _)| k == "重建质量" && (v - 5.).abs() < 1e-9)
            );
        }
        84 => {
            let prior = l.gallery.runs[&i].clone();
            press(l, P::Probe(31));
            snap(
                l,
                "pair-out",
                "separate the selected opposite-sign records on the tray",
            );
            press(l, P::Probe(32));
            snap(
                l,
                "pair-origin",
                "translate the pair to the same four-vector origin",
            );
            assert_eq!(l.gallery.runs[&i], prior);
            let active: Vec<_> = l
                .board
                .tiles
                .iter()
                .filter_map(|t| match t.action {
                    Some(P::Probe(k @ 1..=30)) => Some(k),
                    _ => None,
                })
                .collect();
            assert!(active.len() >= 2);
            for (name, &bin) in ["last-bin", "previous-peak"]
                .into_iter()
                .zip(active.iter().rev())
            {
                press(l, P::Probe(bin));
                let run = &l.gallery.runs[&i];
                assert_eq!(run.tick, 100);
                assert_eq!(run.params[1], 20.);
                assert!(
                    model::lab::hep::members(&run.params, run.seed, run.tick, bin as usize - 1)
                        .contains(&(run.params[3] as u64))
                );
                snap(
                    l,
                    name,
                    "read a separate two-digit bin selector and verify membership",
                );
            }
        }
        85 => {
            hold(
                l,
                snap,
                P::Rewind,
                -0.55,
                "zero-phase",
                "compare zero-mode oscillation at fixed mass",
            );
            hold(
                l,
                snap,
                P::Handle(2),
                0.10,
                "packet",
                "prepare the local packet by enabling two more mode pairs",
            );
            hold(
                l,
                snap,
                P::Handle(1),
                0.1,
                "mode-pair",
                "select k plus and minus two",
            );
            assert_eq!(&l.gallery.runs[&i].params[1..], &[2., 6.]);
            press(l, P::Probe(1));
            press(l, P::Skip);
            snap(
                l,
                "slice",
                "cut the box and compare with the rotating phase-space pointer",
            );
        }
        86 => {
            hold(
                l,
                snap,
                P::Handle(1),
                -0.05,
                "translate",
                "translate the two current meters without changing their separation",
            );
            press(l, P::Skip);
            snap(
                l,
                "continuity",
                "compare net transported charge with the selected interval",
            );
        }
        87 => {
            adjust(l, 0, -8);
            hold(
                l,
                snap,
                P::Handle(0),
                0.40,
                "symmetry",
                "change the sign of the quadratic term to create the valley",
            );
            hold(
                l,
                snap,
                P::Handle(3),
                0.10,
                "azimuth",
                "place the probes together at thirty degrees",
            );
            let tangent = |l: &Lab| {
                l.gallery
                    .frame
                    .readings
                    .iter()
                    .find(|r| r.0 == "势能增量")
                    .unwrap()
                    .1
            };
            go(l, 150);
            press(l, P::Run);
            let d = tangent(l);
            snap(
                l,
                "tangent-peak",
                "tangential offset at the first positive extremum",
            );
            adjust(l, 2, 1);
            go(l, 150);
            press(l, P::Run);
            assert!(tangent(l) > d && d > 0.);
            snap(
                l,
                "radial-peak",
                "same azimuth and displacement, radial offset",
            );
        }
        88 => {
            press(l, P::Parameter(3));
            press(l, P::Change(-1));
            adjust(l, 2, -1);
            for _ in 0..4 {
                press(l, P::Skip);
            }
            assert_eq!(l.gallery.runs[&i].params[2], 0.);
            assert!(
                !l.board
                    .tiles
                    .iter()
                    .any(|t| t.text.contains("质量比 0.500") || t.text.contains("总质量 "))
            );
            fit_mount(l, 0, "wavelength-zero", snap);
            press(l, P::Probe(1));
            hold(
                l,
                snap,
                P::Probe(4000),
                -0.55,
                "line-one",
                "follow the first absorption line to day ten",
            );
            assert_eq!(l.gallery.cursor, Some(600));
            press(l, P::Probe(2));
            hold(
                l,
                snap,
                P::Probe(4000),
                -0.275,
                "line-two",
                "follow the second line back to day five",
            );
            assert_eq!(l.gallery.cursor, Some(300));
            for (time, name) in [(300, "second-high"), (600, "second-low")] {
                press(l, P::Locate(time));
                let v = l
                    .gallery
                    .frame
                    .readings
                    .iter()
                    .find(|r| r.0 == "视速二")
                    .unwrap()
                    .1;
                let expected = if time == 300 { 30000. } else { -30000. };
                assert!((v - expected).abs() < 0.01);
                snap(
                    l,
                    name,
                    "clip one extremum of the second stellar velocity trace",
                );
            }
            press(l, P::Probe(101));
            snap(
                l,
                "predict",
                "choose mass ratio 0.5 from the two line excursions before opening the orbit",
            );
            hold(
                l,
                snap,
                P::Handle(2),
                0.05,
                "open-orbits",
                "unfold two orbits at one physical scale",
            );
            for _ in 0..4 {
                press(l, P::Skip);
            }
            press(l, P::Locate(900));
            assert!(
                l.gallery
                    .frame
                    .readings
                    .iter()
                    .any(|&(k, v, _)| k == "质量比" && (v - 0.5).abs() < 0.001)
            );
            snap(
                l,
                "date-fifteen",
                "select the measured day fifteen peak to align both radial projections",
            );
        }
        89 => {
            adjust(l, 0, -1);
            for _ in 0..4 {
                press(l, P::Skip);
            }
            press(l, P::Locate(600));
            hold(
                l,
                snap,
                P::Rewind,
                0.55,
                "off-disc",
                "move the grazing planet past the stellar limb",
            );
            assert_eq!(l.gallery.cursor, Some(1200));
        }
        90 => {
            hold(
                l,
                snap,
                P::Probe(4000),
                -0.55,
                "earth-drag",
                "move Earth backwards from month six to month three",
            );
            assert_eq!(l.gallery.cursor, Some(300));
        }
        91 => {
            press(l, P::Reset);
            go(l, 50);
            press(l, P::Probe(101));
            snap(
                l,
                "perihelion",
                "stamp the first completed 1/24 year sector during playback",
            );
            go(l, 550);
            press(l, P::Probe(112));
            let area = |k: &str| {
                l.gallery
                    .frame
                    .readings
                    .iter()
                    .find(|r| r.0 == k)
                    .unwrap()
                    .1
            };
            assert!((area("最新扫面") / area("选中扫面") - 1.).abs() < 1e-9);
            snap(
                l,
                "aphelion",
                "collect the twelfth sector with the same duration and compare arcs",
            );
        }
        92 => (), // already recorded both physical handles and the exposure lock
        93 => {
            adjust(l, 1, 15);
            hold(
                l,
                snap,
                P::Handle(1),
                -0.50,
                "ring-grip",
                "move the speed detector inwards from the common outer orbit",
            );
            press(l, P::Skip);
            snap(
                l,
                "mid-radius",
                "probe both model curves at half the outer radius",
            );
        }
        94 => {
            adjust(l, 1, 1);
            press(l, P::Skip);
            press(l, P::Probe(2));
            snap(
                l,
                "ruler-left",
                "project the upper-left galaxy onto the expansion plot",
            );
            press(l, P::Probe(4));
            snap(
                l,
                "ruler-right",
                "measure another galaxy at the same epoch and origin",
            );
            let source = l.gallery.runs[&i].clone();
            for (id, name) in [(23, "ruler-interior"), (27, "ruler-origin")] {
                press(l, P::Probe(id));
                assert_eq!(l.gallery.probe, id);
                assert_eq!(l.gallery.runs[&i], source);
                snap(
                    l,
                    name,
                    "select an interior galaxy without changing the observation epoch",
                );
            }
        }
        95 => {
            press(l, P::Probe(1));
            snap(
                l,
                "crest-pin",
                "pin one co-moving crest to the synthetic celestial sphere",
            );
            press(l, P::Probe(2));
            hold(
                l,
                snap,
                P::Probe(4000),
                -0.55,
                "emission",
                "hold reception at the last epoch and select emission at the midpoint",
            );
            assert_eq!(l.gallery.cursor, Some(600));
            press(l, P::Probe(1));
            hold(
                l,
                snap,
                P::Probe(4000),
                0.275,
                "reception",
                "select a later receiving epoch against the initial spectrum",
            );
            assert_eq!(l.gallery.cursor, Some(900));
        }
        _ => unreachable!(),
    }
}
