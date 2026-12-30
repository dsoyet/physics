//! Test APK only. Feed ordinary controller samples from bench anchors.
//! No direct experiment or clock mutations.
use crate::*;
use protocol::{Hand, Target::*};

#[derive(Default)]
pub(super) struct Script {
    stage: usize,
    frames: u32,
    stopped: u64,
    id: u64,
    resume: u8,
}

impl Script {
    pub fn input(&mut self, lab: &Lab, mut input: Input) -> Input {
        input.hands = Default::default();
        let s = lab.scene();
        let b = s.b;
        let n = b.now;
        let stage = self.stage;
        let f = self.frames;
        let mut phase = f;
        if stage == 4 && s.paused {
            if self.resume == 0 {
                log::info!(
                    "DEV01_SCRIPT focus-resume id={} tick={} events={}",
                    n.run_id,
                    n.tick,
                    n.count
                );
            }
            phase = self.resume as u32;
            self.resume = (self.resume + 1) % 4;
        }
        let target = match stage {
            0 => Length,
            1 => Ball,
            2 => Gate,
            3 => {
                self.id = n.run_id;
                self.stage += 1;
                self.frames = 0;
                return input;
            }
            4 if s.paused => Pause,
            4 if b.period.is_some() => Pause,
            4 => return input,
            5 if f < 30 => {
                self.frames += 1;
                return input;
            }
            5 => {
                phase -= 30;
                Step
            }
            6 => Mark(0),
            7 => Mark(1),
            8 => Keep,
            9 => Reset,
            10 => Exit,
            _ => return input,
        };
        if stage == 4 && !s.paused && f == 1 {
            self.stopped = n.tick;
        }
        if stage == 4 && s.paused && self.stopped != 0 {
            self.stopped = n.tick;
            self.stage = 5;
            self.frames = 0;
            log::info!("DEV01_SCRIPT paused tick={}", n.tick);
            return input;
        }
        let ok = match stage {
            1 if f == 0 => b.params.length_m == 1.,
            2 => !s.ready && b.params.length_m == 1. && b.params.angle_rad == 5f64.to_radians(),
            4 => n.run_id == self.id && b.gate,
            5 if phase == 0 => {
                s.paused
                    && n.tick == self.stopped
                    && b.period.is_some_and(|t| (t - 2.007022).abs() < 0.010)
                    && b.events
                        .iter()
                        .take(21)
                        .enumerate()
                        .all(|(i, e)| e.negative == (i % 2 == 0) && e.run_id == self.id)
            }
            6 if f == 0 => n.tick == self.stopped + 1,
            7 if f == 0 => s.reviewing && s.selected[0] == Some(0),
            8 if f == 0 => s.selected == [Some(0), Some(1)] && s.message.contains("半周期"),
            9 if f == 0 => s.a.is_some_and(|a| a.now.run_id == self.id),
            10 => s.ready && s.a.is_some(),
            _ => true,
        };
        if !ok {
            log::error!(
                "DEV01_SCRIPT failure stage={stage} tick={} events={}",
                n.tick,
                n.count
            );
            self.stage = 11;
            return input;
        }
        if phase == 0 {
            log::info!(
                "DEV01_SCRIPT stage={stage} target={target:?} id={} tick={} events={} period={:?}",
                n.run_id,
                n.tick,
                n.count,
                b.period
            );
        }
        let mut p = view::center(&s, target);
        if stage == 0 && phase >= 2 {
            p = view::knob(Params {
                length_m: 1.,
                ..b.params
            });
        }
        if stage == 1 && phase == 2 {
            p = view::ball(Params {
                angle_rad: 31f64.to_radians(),
                ..b.params
            });
        }
        if stage == 1 && phase >= 3 {
            p = view::ball(Params {
                length_m: 1.,
                ..Params::default()
            });
        }
        let transform = lab.placement.matrix();
        let origin = transform.transform_point3(p + Vec3::Z);
        let down = if stage < 2 {
            (1..=3).contains(&phase)
        } else {
            phase == 1
        };
        input.hands[1] = Hand {
            aim: Some((origin, transform.transform_vector3(Vec3::NEG_Z).normalize())),
            trigger: if down { 1. } else { 0. },
            ..Default::default()
        };
        if stage != 4 || (!s.paused && b.period.is_some()) {
            self.frames += 1;
            if phase == 4 {
                self.stage += 1;
                self.frames = 0;
            }
        }
        input
    }
}

#[cfg(all(test, not(feature = "scripted")))]
#[test]
fn input_rehearsal() {
    let mut lab = Lab::new(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/rehearsal"),
        false,
    );
    let mut script = Script::default();
    for frame in 0..2000 {
        let i = Input {
            time_ns: frame * 1_000_000_000 / 72,
            focused: frame != 220,
            ..Default::default()
        };
        let i = if i.focused { script.input(&lab, i) } else { i };
        let out = lab.frame(i);
        assert_ne!(
            script.stage, 11,
            "script failed at {frame} {:?} {}",
            out.scene.b.now, out.scene.message
        );
        if out.exit {
            assert_eq!(script.stage, 10);
            return;
        }
    }
    panic!("timeout at stage {}", script.stage);
}
