//! Test APK only. Feed ordinary controller samples from bench anchors.
//! No direct experiment or clock mutations.
use crate::*;
use protocol::{Hand, Target::*};

#[derive(Default)]
pub(super) struct Script {
    starting: bool,
    adjusted: bool,
    adjusting: bool,
    stage: usize,
    frames: u32,
    stopped: u64,
    id: u64,
    resume: u8,
    #[cfg(feature = "scripted")]
    tour: Tour,
}

fn pose(lab: &Lab, p: Vec3, side: usize, down: bool, height: f32) -> Hand {
    let m = lab.placement.matrix();
    let o = lab
        .placement
        .head
        .unwrap_or(Mat4::IDENTITY)
        .transform_point3(Vec3::new(
            if side == 0 { -0.24 } else { 0.24 },
            height,
            -0.36,
        ));
    Hand {
        aim: Some((o, (m.transform_point3(p) - o).normalize())),
        trigger: if down { 1. } else { 0. },
        ..Default::default()
    }
}
pub(super) fn aimed(lab: &Lab, p: Vec3, side: usize, down: bool) -> Hand {
    pose(lab, p, side, down, -0.27)
}
impl Script {
    pub fn input(&mut self, lab: &Lab, mut input: Input) -> Input {
        input.hands = Default::default();
        let s = lab.scene();
        // The seated headset can be tilted relative to the level bench. After
        // opening the catalog, use the same distance control as a single hand.
        // Never bypass clipping or teleport a ray to the other side of a plate.
        if self.stage == 0
            && lab.gallery.menu
            && !self.adjusted
            && let Some(views) = lab.views
        {
            let bench = lab.placement.matrix();
            let corners = [
                Vec3::new(-1.64, 1.3, 0.24),
                Vec3::new(1.64, 1.3, 0.24),
                Vec3::new(-1.64, -1.2, 0.24),
                Vec3::new(1.64, -1.2, 0.24),
            ];
            let extent = views
                .iter()
                .flat_map(|(vp, _)| {
                    corners.map(|p| {
                        (*vp * bench)
                            .project_point3(p)
                            .truncate()
                            .abs()
                            .max_element()
                    })
                })
                .fold(0f32, f32::max);
            if extent > 0.94 && lab.placement.distance < 1.98 {
                if !self.adjusting {
                    log::info!(
                        "DEV01_SCRIPT fitting visible controls extent={extent:.4} distance={:.3}",
                        lab.placement.distance
                    );
                }
                self.adjusting = true;
                input.hands[1] = aimed(lab, Vec3::ZERO, 1, false);
                input.hands[1].stick = [1., 0.];
                return input;
            }
            self.adjusted = true;
            log::info!(
                "DEV01_SCRIPT bench extent={extent:.4} distance={:.3}",
                lab.placement.distance
            );
        }
        if self.stage == 0 && lab.gallery.menu {
            let p = view::center(&s, PanelAction(protocol::Panel::Open(0)));
            input.hands[1] = aimed(lab, p, 1, self.frames > 0);
            self.frames += 1;
            self.starting = true;
            return input;
        }
        if self.starting {
            self.frames = 0;
            self.starting = false;
        }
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
            #[cfg(feature = "scripted")]
            10 => {
                if f >= 2 {
                    if f == 2 {
                        self.frames += 1;
                        self.tour.pressed = true
                    }
                    if self.tour.failed {
                        return input;
                    }
                    return self.tour.input(lab, input);
                }
                PanelAction(protocol::Panel::Menu)
            }
            #[cfg(not(feature = "scripted"))]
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
            #[cfg(feature = "scripted")]
            10 if !self.tour.include.is_empty() && !self.tour.include.contains(&0) => {
                s.ready && s.a.is_none()
            }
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
        if phase == 1
            && let Some(views) = lab.views
        {
            let uv = views.map(|(vp, _)| (vp * lab.placement.matrix()).project_point3(p));
            log::info!(
                "DEV01_SCRIPT aim target={target:?} projection={uv:?} hover={:?}",
                lab.controls.hover
            );
        }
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

        let down = if stage < 2 {
            (1..=3).contains(&phase)
        } else {
            phase == 1
        };
        input.hands[1] = aimed(lab, p, 1, down);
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
    lab.rebuild();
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

/// The APK uses this after the pendulum regression. Host rehearsals exercise
/// exactly the same rays, including the return trip through the browser.
#[derive(Default)]
pub(crate) struct Tour {
    pub index: usize,
    step: usize,
    pressed: bool,
    pub failed: bool,
    release_point: Vec3,
    before: Option<model::lab::Recipe>,
    include: Vec<usize>,
}
impl Tour {
    pub fn input(&mut self, lab: &Lab, mut input: Input) -> Input {
        use protocol::Panel as P;
        input.hands = [Hand {
            aim: Some((Vec3::ZERO, Vec3::NEG_Z)),
            ..Default::default()
        }; 2];
        // Lift the wrist for the drum speed dial above the raised reading
        // shelf. The ray, stereo visibility and nearest-hit tests stay active.
        let wrist = self.index;
        let stage = self.step;
        let reach = |p: Vec3, down| {
            pose(
                lab,
                p,
                wrist % 2,
                down,
                if wrist == 46 && matches!(stage, 2 | 3) {
                    -0.12
                } else {
                    -0.27
                },
            )
        };
        if self.pressed && self.step == 3 && self.index > 0 {
            self.pressed = false;
            let i = self.index;
            let def = &model::lab::lookup(i).unwrap().0.params[0];
            let delta = if def.default >= def.max {
                -0.055
            } else {
                0.055
            };
            let p = view::center(&lab.scene(), PanelAction(P::Handle(0))) + Vec3::X * delta;
            self.release_point = p;
            input.hands[i % 2] = reach(p, true);
            return input;
        }
        if self.pressed {
            self.pressed = false;
            return input;
        }
        while self.step == 0
            && self.index < 96
            && !self.include.is_empty()
            && !self.include.contains(&self.index)
        {
            self.index += 1;
        }
        let i = self.index;
        let g = &lab.gallery;
        let mut sequence = vec![P::Domain(i / 8), P::Open(i)];
        if i != 0 {
            sequence.extend([
                P::Handle(0),
                P::Handle(0),
                P::Skip,
                P::Sample,
                P::Chart(0),
                P::Chart(5),
                P::Mentor(0),
                P::Mentor(3),
                P::Mentor(17),
                P::Mentor(4),
            ]);
        }
        sequence.push(P::Menu);
        // The slow side must receive two crests before frequency becomes a sample.
        if matches!(i, 12 | 66) && self.step == 5 && matches!(g.runs[&i].tick, 300 | 600) {
            let t = PanelAction(P::Skip);
            input.hands[0] = aimed(lab, view::center(&lab.scene(), t), 0, true);
            self.pressed = true;
            return input;
        }
        let action = if i >= 96 {
            P::Exit
        } else {
            sequence[self.step]
        };
        let ok = match self.step {
            0 | 1 => g.menu,
            2 => !g.menu && g.index == i,
            3 => {
                self.before = g.runs.get(&i).cloned();
                self.before.is_some()
            }
            4 => self.before.as_ref().is_some_and(|old| {
                g.runs.get(&i).is_some_and(|r| {
                    r.params[0] != old.params[0]
                        && old.params[1..] == r.params[1..]
                        && r.parent == Some((old.run_id, 0))
                })
            }),
            5 => {
                g.runs[&i].tick
                    == (g.runs[&i].clock.1 / 4).max(1) * if matches!(i, 12 | 66) { 3 } else { 1 }
            }
            6 => g.runs[&i].samples.len() == 1,
            7 => {
                !lab.board.beads.is_empty()
                    && lab.board.tiles.iter().any(|t| t.text.contains("B #1"))
            }
            8 | 12 => g.cursor == Some(g.runs[&i].tick) && g.runs[&i].samples.len() == 1,
            9 | 10 => lab.board.tiles.iter().any(|t| t.text.starts_with("#s1.")),
            11 => lab
                .board
                .tiles
                .iter()
                .any(|t| t.text.contains(&format!("A 缺少第 {} 步", g.runs[&i].tick))),
            _ => false,
        };
        let point = lab
            .board
            .tiles
            .iter()
            .find(|t| t.action == Some(action))
            .map(|t| t.at);
        if !ok || point.is_none() {
            log::error!(
                "TOUR failure index={i} step={} action={action:?}",
                self.step
            );
            self.failed = true;
            return input;
        }
        input.hands[i % 2] = if self.step == 3 {
            reach(self.release_point, false)
        } else {
            if action == P::Handle(0) {
                reach(point.unwrap(), true)
            } else {
                aimed(lab, point.unwrap(), i % 2, true)
            }
        };
        self.pressed = true;
        self.step += 1;
        if self.step == sequence.len() {
            self.step = 0;
            self.index += 1
        }
        input
    }
}

#[cfg(all(test, not(feature = "scripted")))]
#[test]
#[ignore = "Use task tour for selected experiments"]
fn tour_evidence() {
    use model::lab::*;
    use serde_json::json;
    let dir = std::env::var_os("PHYSICS_TOUR_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/tour"));
    std::fs::create_dir_all(&dir).unwrap();
    let selection = std::env::var("PHYSICS_IDS").unwrap_or_default();
    let mut errors = vec![];
    assert!(
        selection.is_empty()
            || selection
                .split(',')
                .all(|x| CATALOG.iter().any(|p| p.0 == x))
    );
    let mut lab = Lab::new(dir.clone(), false);
    assert!(lab.gallery.menu);
    lab.views = Some(crate::silent::quality::eyes(false));
    let mut ns = 0;
    for (i, &(id, _)) in CATALOG.iter().enumerate() {
        if !selection.is_empty() && !selection.split(',').any(|x| x == id) {
            continue;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut tour = Tour {
                index: i,
                pressed: true,
                ..Default::default()
            };
            let mut states = vec![];
            let mut events = vec![];
            for _ in 0..32 {
                ns += 13_888_889;
                let mut input = Input {
                    focused: true,
                    time_ns: ns,
                    ..Default::default()
                };
                lab.rebuild();
                input = tour.input(&lab, input);
                lab.frame(input);
                events.push(format!("{:?}", lab.scene().hover));
                assert!(!tour.failed, "failed at step {}", tour.step);
                if tour.index > i {
                    break;
                }
                if i > 0 && tour.pressed && (tour.step == 3 || tour.step == 6) {
                    let g = &lab.gallery;
                    let r = &g.runs[&i];
                    let f = &g.frame;
                    assert_eq!(f, &r.frame(r.tick).unwrap());
                    let b = &lab.board;
                    assert!(
                        b.lines.len() > 9
                            || !b.beads.is_empty()
                            || !b.faces.is_empty()
                            || !b.solids.is_empty(),
                        "absent geometry"
                    );
                    states.push(json!({"params":r.params,"tick":r.tick,"readings":f.readings,"lines":b.lines.len(),"beads":b.beads.len(),"note":f.note}));
                }
            }
            assert!(tour.index > i && lab.gallery.menu);
            let mut data =
                json!({"id":id,"input":"host ray","events":events,"states":states,"returned":true});
            if i > 0 {
                let r = &lab.gallery.runs[&i];
                let raw = serde_json::to_string(r).unwrap();
                assert_eq!(Recipe::restore(&raw).unwrap(), *r);
                let mut broken = r.clone();
                let value = &mut broken.samples[0].readings[0].1;
                *value += 1. + value.abs();
                assert!(Recipe::restore(&serde_json::to_string(&broken).unwrap()).is_err());
                assert!(r.branch(1, 0, 0, f64::NAN).is_err());
                let (s, _) = lookup(i).unwrap();
                for tick in [s.ticks() / 2, s.ticks()] {
                    r.frame(tick).unwrap();
                }
                data["recipe"] = json!(r);
                std::fs::write(dir.join(format!("{id}.csv")), r.csv()).unwrap();
            }
            std::fs::write(
                dir.join(format!("{id}.json")),
                serde_json::to_vec(&data).unwrap(),
            )
            .unwrap();
        }));
        if result.is_err() {
            errors.push(id);
            lab = Lab::new(dir.clone(), false);
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
}
#[cfg(feature = "scripted")]
impl Lab {
    pub(crate) fn select_tests(&mut self, ids: Vec<usize>) {
        if !ids.is_empty() && !ids.contains(&0) {
            self.script.stage = 10;
            self.script.frames = 2;
        }
        self.script.tour.include = ids;
    }
    pub(crate) fn tour_submission(&self) {
        let tour = &self.script.tour;
        if self.script.stage != 10 || !tour.pressed {
            return;
        }
        let g = &self.gallery;
        if g.menu && tour.step == 0 && tour.index > 0 {
            log::info!("TOUR returned {}", model::lab::CATALOG[tour.index - 1].0);
        } else if !g.menu && tour.step == 11 && g.index > 0 {
            let r = &g.runs[&g.index];
            let gap = self
                .board
                .tiles
                .iter()
                .any(|t| t.text.contains(&format!("A 缺少第 {} 步", r.tick)));
            log::info!(
                "TOUR tutor id={} run={} tick={} gap={}",
                r.experiment,
                r.run_id,
                r.tick,
                gap
            );
        } else if !g.menu && tour.step == 7 && g.index > 0 {
            log::info!(
                "TOUR chart id={} run={} tick={} marks={}",
                g.runs[&g.index].experiment,
                g.runs[&g.index].run_id,
                g.runs[&g.index].tick,
                self.board.beads.len()
            );
        } else if !g.menu && (tour.step == 2 || tour.step == 6) && g.index > 0 {
            let r = &g.runs[&g.index];
            log::info!(
                "TOUR projection id={} run={} step={} tick={} value={} samples={} reading={:?} geometry={}",
                r.experiment,
                r.run_id,
                tour.step,
                r.tick,
                r.params[0],
                r.samples.len(),
                g.frame.readings.first(),
                g.frame.lines.len() + g.frame.balls.len()
            );
        }
    }
}
#[cfg(all(feature = "scripted", test))]
#[test]
fn whole_script() {
    let mut lab = Lab::new(PathBuf::from("../dist/script-rehearsal"), false);
    // FOV from the verified Quest session. Pitch is a simulated off-axis case.
    lab.views = Some(std::array::from_fn(|i| {
        let p = Vec3::X * if i == 0 { -0.032 } else { 0.032 };
        let m = Mat4::from_rotation_translation(glam::Quat::from_rotation_x(0.18), p);
        let fov = if i == 0 {
            [-0.94247776, 0.6981317, -0.9599311, 0.7679449]
        } else {
            [-0.6981317, 0.94247776, -0.9599311, 0.7679449]
        };
        (crate::platform::projection(m, fov), p)
    }));
    for n in 0..5300 {
        let exit = lab
            .frame(Input {
                time_ns: n * 1_000_000_000 / 72,
                focused: n != 220,
                ..Default::default()
            })
            .exit;
        lab.tour_submission();
        assert!(
            !lab.script.tour.failed,
            "index {} step {}",
            lab.script.tour.index, lab.script.tour.step
        );
        if exit {
            assert_eq!(lab.script.tour.index, 96);
            return;
        }
    }
    panic!(
        "script timed out: {} {}",
        lab.script.stage, lab.script.tour.index
    )
}

#[cfg(all(feature = "scripted", test))]
#[test]
fn targeted_retry() {
    let mut lab = Lab::new(PathBuf::from("../dist/retry"), false);
    lab.select_tests(vec![92, 95]);
    for i in 0..80 {
        let exit = lab
            .frame(Input {
                time_ns: i * 1_000_000_000 / 72,
                focused: i > 0,
                ..Default::default()
            })
            .exit;
        lab.tour_submission();
        assert_ne!(lab.script.stage, 11);
        assert!(!lab.script.tour.failed);
        if exit {
            assert_eq!(
                lab.gallery.runs.keys().copied().collect::<Vec<_>>(),
                vec![92, 95]
            );
            return;
        }
    }
    panic!("retry failed to exit")
}
