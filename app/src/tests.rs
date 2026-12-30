//! Host-side controller and storage tests. All hand samples are synthetic.
#![cfg(not(feature = "scripted"))]

#[path = "dual_tests.rs"]
mod dual_tests;

use super::*;
use protocol::{Hand, Target::*};
use std::{
    fs,
    time::{Duration, Instant},
};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("physics-{}-{nonce}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn open(&self) -> Lab {
        let mut lab = Lab::new(self.0.clone(), false);
        lab.panel(protocol::Panel::Open(0));
        lab.frame(Input {
            focused: true,
            head: Mat4::from_rotation_y(0.35),
            ..Default::default()
        });
        lab
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn at(lab: &Lab, target: Target, near: bool) -> Hand {
    let m = lab.placement.matrix();
    let p = m.transform_point3(view::center(&lab.scene(), target));
    if near {
        Hand {
            grip: Some(p),
            ..Default::default()
        }
    } else {
        let axis = m.transform_vector3(Vec3::Z).normalize();
        Hand {
            aim: Some((p + axis, -axis)),
            ..Default::default()
        }
    }
}

fn frame(lab: &mut Lab, side: usize, h: Hand) {
    let mut input = Input {
        focused: true,
        time_ns: lab.now + 10_000_000,
        ..Default::default()
    };
    input.hands[side] = h;
    lab.frame(input);
}

#[test]
fn each_hand_can_adjust_and_release_near_or_far() {
    let scratch = Scratch::new();
    for side in 0..2 {
        for near in [false, true] {
            let mut lab = scratch.open();
            let mut h = at(&lab, Length, near);
            frame(&mut lab, side, h);
            if near {
                h.squeeze = 1.;
            } else {
                h.trigger = 1.;
            }
            frame(&mut lab, side, h);
            assert_eq!(lab.scene().held, Some(Length));
            h.stick[0] = 1.;
            frame(&mut lab, side, h);
            frame(&mut lab, side, h); // holding the stick nudges only once
            frame(
                &mut lab,
                side,
                Hand {
                    trigger: 0.,
                    squeeze: 0.,
                    stick: [0.; 2],
                    ..h
                },
            );
            assert_eq!(lab.exp.params.length_m, 0.5);

            let mut h = at(&lab, Ball, near);
            frame(&mut lab, side, h);
            if near {
                h.squeeze = 1.;
            } else {
                h.trigger = 1.;
            }
            frame(&mut lab, side, h);
            assert_eq!(lab.scene().held, Some(Ball));
            assert_eq!(lab.scene().left, side == 0);
            frame(&mut lab, side, Hand::default());
            assert!(lab.scene().held.is_none());
            frame(&mut lab, side, h);
            assert!(lab.scene().held.is_none());
            let neutral = Hand {
                trigger: 0.,
                squeeze: 0.,
                ..h
            };
            frame(&mut lab, side, neutral);
            assert!(lab.scene().ready);
            frame(&mut lab, side, h);
            frame(&mut lab, side, neutral);
            assert!(!lab.scene().ready);
            assert_eq!(lab.scene().b.now.omega, 0.);
        }
    }
}

#[test]
fn switching_or_cancelling_does_not_commit_a_preview() {
    let scratch = Scratch::new();
    let mut lab = scratch.open();
    let idle = at(&lab, Ball, false);
    let pressed = Hand {
        trigger: 1.,
        ..idle
    };
    for cancel_button in [false, true] {
        let mut send = |hands| {
            lab.frame(Input {
                hands,
                focused: true,
                time_ns: lab.now + 10_000_000,
                ..Default::default()
            });
        };
        send([idle, idle]);
        send([pressed, idle]);
        send([
            Hand {
                stick: [1., 0.],
                ..pressed
            },
            idle,
        ]);
        assert_ne!(lab.exp.params.angle_rad, Params::default().angle_rad);
        let hands = if cancel_button {
            [
                Hand {
                    secondary: true,
                    ..pressed
                },
                idle,
            ]
        } else {
            [pressed, pressed]
        };
        lab.frame(Input {
            hands,
            focused: true,
            time_ns: lab.now + 10_000_000,
            ..Default::default()
        });
        frame(&mut lab, 1, idle);
        assert!(lab.scene().ready && lab.scene().held.is_none());
        assert_eq!(lab.exp.params, Params::default());
    }
    frame(&mut lab, 1, pressed);
    frame(&mut lab, 1, idle);
    assert!(!lab.scene().ready && !lab.scene().left);
}

#[test]
fn focus_gap_requires_resume_without_catch_up() {
    let scratch = Scratch::new();
    let mut lab = scratch.open();
    lab.release();
    lab.operate(Gate);
    lab.advance(500_000_000);
    let before = lab.scene().b.now;
    assert_eq!(before.count, 1);
    lab.frame(Input {
        time_ns: 600_000_000,
        interrupted: true,
        ..Default::default()
    });
    lab.frame(Input {
        time_ns: 30_000_000_000,
        focused: true,
        ..Default::default()
    });
    frame(&mut lab, 0, Hand::default());
    assert!(lab.scene().paused);
    assert_eq!(lab.scene().b.now.tick, before.tick);
    lab.operate(Step);
    lab.operate(Slow);
    lab.operate(Pause);
    lab.frame(Input {
        time_ns: lab.now + 100_000_000,
        focused: true,
        ..Default::default()
    });
    assert_eq!(lab.scene().b.now.tick, before.tick + 1 + HZ / 40);
    assert_eq!(lab.scene().b.now.count, before.count);
}

#[test]
fn compare_scrub_export_and_reopen_without_changing_measurements() {
    let scratch = Scratch::new();
    let mut lab = scratch.open();
    lab.release();
    lab.operate(Gate);
    lab.advance(6_000_000_000);
    let a = lab.scene().b.now.run_id;
    lab.operate(Keep);
    lab.operate(Reset);
    lab.exp.params.length_m = 1.;
    lab.exp.params.angle_rad = 60_f64.to_radians();
    lab.release();
    lab.operate(Gate);
    lab.advance(23_000_000_000);
    lab.operate(Pause);
    let b = lab.scene().b;
    let end = b.now;
    assert_ne!(a, end.run_id);
    assert!((b.period.unwrap() - b.prediction).abs() > 0.1);
    let original = lab.exp.b.as_ref().unwrap().csv();
    lab.operate(Mark(0));
    lab.operate(Mark(1));
    assert!(lab.scene().message.contains("半周期"));
    lab.operate(Mark(0));
    lab.operate(Mark(2));
    assert_eq!(lab.scene().selected, [Some(0), Some(2)]);
    assert_eq!(lab.scene().b.now.tick, lab.scene().b.events[2].tick);
    lab.operate(Seek(2.));
    let s = lab.scene();
    assert!(s.paused && s.reviewing);
    assert_eq!(s.b.now.tick, 2 * HZ);
    assert_eq!(s.a.unwrap().now.tick, s.b.now.tick);
    assert_eq!(s.a.unwrap().now.run_id, a);
    let scale = s.scale;
    let h = Hand {
        primary: true,
        stick: [0., 1.],
        ..at(&lab, Pause, false)
    };
    frame(&mut lab, 0, h);
    assert!(lab.scene().scale > scale);
    lab.operate(Trail);
    lab.operate(Theory);
    lab.operate(Recenter);
    lab.operate(Export);
    drop(lab); // join the writer before opening a fresh session

    let csv = scratch
        .0
        .join("runs")
        .join(format!("{}-{}-{}.csv", end.run_id, end.tick, end.revision));
    assert_eq!(fs::read_to_string(csv).unwrap(), original);
    let mut lab = scratch.open();
    lab.operate(Restore);
    let start = Instant::now();
    while lab.restoring && start.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(2));
        lab.replies();
    }
    assert!(lab.scene().paused);
    assert_eq!(lab.scene().a.unwrap().now.run_id, a);
    assert_eq!(lab.scene().b.now, end);
    assert_eq!(lab.exp.b.as_ref().unwrap().csv(), original);
}
