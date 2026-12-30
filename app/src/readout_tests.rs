//! EXT-30. Exercise the same panel actions as the headset, entirely on the host.
use crate::Lab;
use model::lab::{CATALOG, Frame, Recipe, qo::photon_pair};
use protocol::Panel::*;

fn read(frame: &Frame, name: &str) -> f64 {
    frame.readings.iter().find(|r| r.0 == name).unwrap().1
}

fn toggle(lab: &mut Lab, index: usize, a: &Recipe, threshold: bool, review: bool) {
    if review {
        lab.panel(Rewind);
    } else {
        lab.panel(Run);
    }
    let source = lab.gallery.runs[&index].clone();
    let tick = lab.gallery.cursor.unwrap_or(source.tick);
    assert!(tick > 0);
    assert_eq!(tick < source.tick, review);
    assert_eq!(lab.gallery.playing, !review);
    let before = source.frame(tick).unwrap();
    assert_eq!(before, lab.gallery.frame);

    lab.panel(Parameter(2));
    lab.panel(Change(if threshold { 1 } else { -1 }));
    let current = &lab.gallery.runs[&index];
    assert_ne!(source.run_id, current.run_id);
    assert_eq!(current.parent, Some((source.run_id, tick)));
    assert_eq!((current.seed, current.tick), (source.seed, tick));
    assert!(current.samples.is_empty() && current.predictions.is_empty());
    assert_eq!(lab.gallery.cursor, None);
    assert_eq!(lab.gallery.comparisons[&index], *a);
    let mut expected = source.params.clone();
    expected[2] = u8::from(threshold) as f64;
    assert_eq!(current.params, expected);
    let after = &lab.gallery.frame;
    assert_eq!(*after, current.frame(tick).unwrap());

    // Recount each joint event in the original prefix. Never derive clicks
    // from a mean photon count, which would erase the two-on-one-side case.
    let mut cells = [0; 3];
    let mut totals = [0; 2];
    let mut last = [0; 2];
    for j in 0..tick {
        let (c, d) = photon_pair(&source.params, source.seed, j);
        assert_eq!(c + d, 2);
        cells[d] += 1;
        last = [c, d].map(|n| if threshold { n.min(1) } else { n });
        for side in 0..2 {
            totals[side] += last[side];
        }
    }
    assert!(cells.iter().all(|&v| v > 0));
    for (label, count) in ["双光子左", "符合数", "双光子右"].into_iter().zip(cells) {
        assert_eq!(read(&before, label), count as f64);
        assert_eq!(read(after, label), count as f64);
    }
    for label in ["符合率", "区间下限", "区间上限", "制备"] {
        assert_eq!(read(&before, label), read(after, label));
    }
    let labels = if threshold {
        [("末次左点击", "左点击率"), ("末次右点击", "右点击率")]
    } else {
        [("末次左光子", "左均光子"), ("末次右光子", "右均光子")]
    };
    for (side, (event, mean)) in labels.into_iter().enumerate() {
        assert_eq!(read(after, event), last[side] as f64);
        assert_eq!(read(after, mean), totals[side] as f64 / tick as f64);
    }
    // Only an explicit measurement can populate the new run.
    let mut measured = current.clone();
    measured.measure().unwrap();
    lab.panel(Sample);
    assert_eq!(lab.gallery.runs[&index], measured);
    assert_eq!(lab.gallery.comparisons[&index], *a);
    println!(
        "QO-01 review={review} threshold={threshold} tick={tick} cells={cells:?} totals={totals:?}"
    );
}

fn round_trip(review: bool) {
    let mut lab = Lab::new(std::env::temp_dir().join("physics-readout"), false);
    let index = CATALOG.iter().position(|e| e.0 == "QO-01").unwrap();
    lab.panel(Open(index));
    // Prepare 50 fs so all three histogram cells occur in both prefixes.
    lab.panel(Parameter(0));
    for _ in 0..5 {
        lab.panel(Change(1));
    }
    lab.panel(Compare); // remove the previous zero-delay reference
    lab.panel(Guess(-1));
    for j in 1..=960 {
        lab.panel(Advance);
        if j == 64 || j == 960 {
            lab.panel(Sample);
        }
    }
    lab.panel(Guess(1));
    let a = lab.gallery.runs[&index].clone();
    assert_eq!(a.tick, 960);
    assert_eq!(a.samples.len(), 2);
    assert_eq!(a.predictions.len(), 2);
    if review {
        lab.panel(Compare); // also exercise an already pinned A
    }
    toggle(&mut lab, index, &a, true, review);
    toggle(&mut lab, index, &a, false, review);

    let pnr = lab.gallery.runs[&index].clone();
    lab.panel(Parameter(if review { 1 } else { 0 }));
    lab.panel(Change(1));
    let changed = &lab.gallery.runs[&index];
    assert_eq!(changed.parent, Some((pnr.run_id, pnr.tick)));
    assert_eq!(changed.tick, 0);
    assert!(changed.samples.is_empty());
    assert_eq!(lab.gallery.frame, changed.frame(0).unwrap());
    assert_eq!(lab.gallery.comparisons[&index], a);
}

#[test]
fn photon_count_and_threshold_during_playback() {
    round_trip(false);
}

#[test]
fn photon_count_and_threshold_from_review_cursor() {
    round_trip(true);
}
