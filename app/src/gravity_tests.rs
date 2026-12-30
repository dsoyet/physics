//! EXT-29. Host-side checks of the actual panel, instrument and cursor state.
//! Synthetic rays stop at local hit testing. No headset or human timings.
use crate::Lab;
use glam::Vec3;
use model::lab::{GOLD, MINT};
use protocol::{HZ, Panel, Panel::*, Target, Track};
use std::{f64::consts::TAU, fs, path::PathBuf, time::SystemTime};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let id = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("physics-gravity-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        // Lab drops first and joins its archive worker.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn press(lab: &mut Lab, action: Panel) {
    lab.rebuild();
    let target = Target::PanelAction(action);
    let scene = lab.scene();
    let point = view::center(&scene, target);
    let hit = view::hit(&scene, point + Vec3::Z, Vec3::NEG_Z).unwrap().0;
    assert_eq!(hit, target);
    lab.operate(hit);
    lab.rebuild();
}

fn label(lab: &Lab, action: Panel) -> &str {
    &lab.board
        .tiles
        .iter()
        .find(|t| t.action == Some(action))
        .unwrap()
        .text
}

// Independent check of ten complete periods from the raw first and eleventh
// negative crossings. AGM is the analytic reference in experiments/pendulum.md.
fn gate(t: Track<'_>) -> f64 {
    let events: Vec<_> = t.events.iter().filter(|e| e.negative).take(11).collect();
    assert_eq!(events.len(), 11);
    assert!(
        events
            .windows(2)
            .all(|p| p[0].sample_id + 2 == p[1].sample_id && p[0].time_s < p[1].time_s)
    );
    let measured = (events[10].time_s - events[0].time_s) / 10.;
    assert!((measured - t.period.unwrap()).abs() < 1e-12);
    let p = t.params;
    let (mut a, mut b) = (1., (p.angle_rad / 2.).cos());
    for _ in 0..6 {
        (a, b) = ((a + b) / 2., (a * b).sqrt());
    }
    let reference = TAU * (p.length_m / p.gravity_m_s2).sqrt() / a;
    assert!((measured / reference - 1.).abs() <= 0.005);
    println!(
        "MEC-01 L={} m angle={} deg g={} m/s² events={}..{} T={measured:.9} s AGM={reference:.9} s",
        p.length_m,
        p.angle_rad.to_degrees(),
        p.gravity_m_s2,
        events[0].sample_id,
        events[10].sample_id
    );
    measured
}

fn collect(lab: &mut Lab, length: f64, angle: f64) -> f64 {
    if !lab.scene().ready {
        lab.operate(Target::Reset);
    }
    lab.exp.params.length_m = length;
    lab.exp.params.angle_rad = angle.to_radians();
    lab.release();
    lab.operate(Target::Gate);
    lab.advance(32_000_000_000);
    let period = gate(lab.scene().b);
    press(lab, Fit);
    period
}

#[test]
fn three_lengths_fit_the_gate_times_without_large_angle_or_mixed_gravity() {
    let scratch = Scratch::new();
    let mut lab = Lab::new(scratch.0.clone(), false);
    lab.panel(protocol::Panel::Open(0));
    press(&mut lab, Fit);
    assert!(lab.gallery.fit.is_empty() && lab.scene().message.contains("同向标记"));
    lab.operate(Target::Theory);
    press(&mut lab, Hide);
    assert!(lab.scene().board.unwrap().hide_gravity);
    assert!(label(&lab, Hide).contains("揭示"));
    let mut points = vec![];
    for length in [0.25, 0.5, 1.] {
        let t = collect(&mut lab, length, 5.);
        points.push((length, t * t));
        assert_eq!(lab.gallery.fit.len(), points.len());
        assert_eq!(lab.board.beads.len(), points.len());
        let &(at, _, color) = lab.board.beads.last().unwrap();
        assert_eq!(color, MINT);
        assert!(((at.x as f64 + 1.3) / 0.32 - length).abs() < 1e-6);
        assert!(((at.y as f64 - 0.19) / 0.02 - t * t).abs() < 2e-6);
        assert!(lab.board.hide_gravity && lab.board.tiles.iter().all(|t| !t.text.contains("9.81")));
        if points.len() < 3 {
            press(&mut lab, Fit); // collecting the same length twice must not unlock the fit
            assert_eq!(lab.gallery.fit.len(), points.len());
            assert!(lab.scene().message.contains("补齐") && !lab.scene().message.contains("g≈"));
        }
    }
    let slope = points.iter().map(|(l, y)| l * y).sum::<f64>()
        / points.iter().map(|(l, _)| l * l).sum::<f64>();
    let g = TAU * TAU / slope;
    let residual = points
        .iter()
        .map(|(l, y)| (y - slope * l).abs())
        .fold(0., f64::max);
    assert!((g / 9.81 - 1.).abs() <= 0.005 && g < 9.81);
    let message = lab.scene().message;
    for token in [
        format!("{slope:.4} s²/m"),
        format!("{g:.4} m/s²"),
        format!("{residual:.5} s²"),
    ] {
        assert!(message.contains(&token), "{message}");
    }
    println!("MEC-01 {message}");
    let clean = lab.gallery.fit.clone();
    let plot = lab.board.beads.clone();
    let t = collect(&mut lab, 1., 60.);
    let bias = t - TAU * (1f64 / 9.81).sqrt();
    assert!(bias > 0.1 && lab.scene().message.contains(&format!("{bias:+.5} s")));
    assert_eq!(lab.gallery.fit, clean);
    assert_eq!(lab.board.beads, plot);
    press(&mut lab, Mentor(0));
    press(&mut lab, Mentor(1));
    press(&mut lab, Mentor(3));
    let text = lab
        .board
        .tiles
        .iter()
        .map(|t| t.text.as_str())
        .collect::<String>();
    assert!(text.contains("答案已隐藏") && !text.contains("9.81") && !text.contains("十周期均值"));
    press(&mut lab, Mentor(13));
    press(&mut lab, Hide);
    assert!(!lab.board.hide_gravity && label(&lab, Hide).contains("隐藏"));
    lab.operate(Target::Reset);
    lab.operate(Target::Gravity);
    let low = collect(&mut lab, 0.5, 5.);
    assert!((low / points[1].1.sqrt() / 2. - 1.).abs() <= 0.005);
    assert_eq!(lab.gallery.fit.len(), 1);
    assert_eq!(lab.gallery.fit[0].2, 2.4525);
    assert!(!lab.scene().message.contains("g≈"));
}

#[test]
fn manual_watch_pauses_and_resets_without_touching_gate_or_replay() {
    let scratch = Scratch::new();
    let mut lab = Lab::new(scratch.0.clone(), false);
    lab.panel(protocol::Panel::Open(0));
    press(&mut lab, Watch);
    assert!(lab.gallery.watch.is_none() && lab.scene().message.contains("释放"));
    lab.release();
    lab.operate(Target::Gate);
    lab.advance(11_000_000_000);
    let period = gate(lab.scene().b);
    let mut control = lab.exp.b.clone().unwrap();
    press(&mut lab, Watch);
    assert_eq!(lab.gallery.watch, Some(11 * HZ));
    lab.advance(750_000_000);
    lab.operate(Target::Pause);
    let paused = lab.scene().b.now;
    lab.advance(8_000_000_000);
    assert_eq!(lab.scene().b.now, paused);
    lab.rebuild();
    assert!(label(&lab, Watch).contains("0.75"));
    lab.operate(Target::Pause);
    lab.advance(500_000_000);
    control.advance(HZ * 5 / 4);
    lab.operate(Target::Seek(0.));
    lab.rebuild();
    assert!(lab.scene().reviewing && label(&lab, Watch).contains("1.25"));
    press(&mut lab, Watch);
    assert_eq!(lab.gallery.stopwatch, 1.25);
    assert!(label(&lab, Watch).contains("1.25"));
    assert_eq!(lab.scene().b.events, control.track(None).events);
    assert_eq!(lab.scene().b.period, Some(period));
    lab.operate(Target::Pause);
    press(&mut lab, Watch);
    lab.advance(250_000_000);
    lab.operate(Target::Reset);
    assert!(lab.gallery.watch.is_none() && lab.scene().ready);
    assert_eq!(lab.gallery.stopwatch, 0.);
    lab.release();
    press(&mut lab, Watch);
    assert_eq!(lab.gallery.watch, Some(0));
    lab.advance(500_000_000);
    press(&mut lab, Watch);
    assert_eq!(lab.gallery.stopwatch, 0.5);
    assert!(!lab.scene().b.gate && lab.scene().b.events.is_empty());
    println!("MEC-01 manual=1.25 s, gate={period:.9} s, after reset=0.5 s without gate");
}

#[test]
fn energy_labels_and_bars_follow_cursor_without_mutating_samples() {
    let scratch = Scratch::new();
    let mut lab = Lab::new(scratch.0.clone(), false);
    lab.panel(protocol::Panel::Open(0));
    lab.exp.params.length_m = 1.;
    lab.exp.params.angle_rad = 60f64.to_radians();
    lab.release();
    lab.operate(Target::Gate);
    lab.advance(3_000_000_000);
    let end = lab.scene().b.now;
    let samples = lab.scene().b.events.to_vec();
    press(&mut lab, Energy);
    let total = 4.905; // m g L (1 - cos 60°)
    for (action, at_bottom) in [(Target::Seek(0.), false), (Target::Mark(0), true)] {
        lab.operate(action);
        lab.rebuild();
        let scene = lab.scene();
        assert!(scene.reviewing && scene.paused);
        let now = scene.b.now;
        let ke = 0.5 * now.omega.powi(2);
        let pe = 2. * 9.81 * (now.theta / 2.).sin().powi(2);
        assert!((ke + pe - total).abs() < 1e-6);
        assert!(if at_bottom {
            ke / total > 0.999
        } else {
            ke == 0.
        });
        assert!(
            lab.board
                .tiles
                .iter()
                .any(|t| t.text == format!("左 动能 {ke:.5} J  /  右 势能 {pe:.5} J"))
        );
        for (value, color) in [(ke, MINT), (pe, GOLD)] {
            let &(a, b, _) = lab.board.lines.iter().find(|e| e.2 == color).unwrap();
            let fraction = 2. * (b.y - a.y) as f64;
            assert!((fraction - value / total).abs() < 1e-6);
        }
        println!("MEC-01 review tick={} K={ke:.6} J U={pe:.6} J", now.tick);
    }
    press(&mut lab, Energy);
    assert!(lab.board.lines.is_empty());
    lab.operate(Target::Pause);
    assert!(!lab.scene().reviewing && !lab.scene().paused);
    assert_eq!(lab.scene().b.now.tick, end.tick);
    assert_eq!(lab.scene().b.events, samples.as_slice());
}
