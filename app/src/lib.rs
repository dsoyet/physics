//! A single input/clock update produces both eyes' immutable view.
mod archive;
mod controls;
mod course;
#[cfg(not(target_os = "android"))]
pub mod desktop;
#[cfg(any(test, target_os = "android"))]
mod foveation;
mod gallery;
mod mentor;
#[cfg(all(test, not(feature = "scripted")))]
mod observations;
#[cfg(any(target_os = "android", test))]
mod platform;
#[cfg(any(test, feature = "scripted"))]
mod script;
#[cfg(feature = "enhanced")]
mod speech;
mod theme;

use archive::{Archive, Reply, Work};
use glam::{Mat4, Vec3};
use model::Run;
use protocol::{Action, HZ, Input, Params, Scene, Snapshot, Source, Target, Track};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Output<'a> {
    pub scene: Scene<'a>,
    pub bench: Mat4,
    pub exit: bool,
    pub stereo: bool,
    pub focus: u8,
    pub pulse: Option<usize>,
    pub background: bool,
}

#[derive(Default)]
struct Experiment {
    a: Option<Run>,
    b: Option<Run>,
    params: Params,
    cursor: Option<u64>,
    selected: [Option<usize>; 2],
    guess: Option<u8>,
    slow: bool,
}
impl Experiment {
    fn track(&self) -> Track<'_> {
        self.b
            .as_ref()
            .map(|r| r.track(self.cursor))
            .unwrap_or_else(|| Track {
                params: self.params,
                now: Snapshot {
                    theta: self.params.angle_rad,
                    ..Default::default()
                },
                events: &[],
                history: &[],
                period: None,
                prediction: model::prediction(self.params).unwrap_or(f64::INFINITY),
                gate: false,
            })
    }
    fn pause(&mut self) {
        if let Some(r) = &mut self.b
            && !r.paused()
        {
            let _ = r.apply(Action::Pause);
        }
    }
    fn reset_cursor(&mut self) {
        self.cursor = None;
        self.selected = [None, None];
    }
}

struct Placement {
    head: Option<Mat4>,
    origin_revision: u64,
    scale: f32,
    height: f32,
    distance: f32,
}
impl Default for Placement {
    fn default() -> Self {
        Self {
            head: None,
            origin_revision: 0,
            scale: 0.62,
            height: -0.10,
            distance: 1.25,
        }
    }
}
impl Placement {
    fn matrix(&self) -> Mat4 {
        self.head.unwrap_or(Mat4::IDENTITY)
            * Mat4::from_translation(Vec3::new(0., self.height, -self.distance))
            * Mat4::from_scale(Vec3::splat(self.scale))
    }
    /// Fit once while placing the bench. Subsequent head motion only changes
    /// the view, never the physical or virtual apparatus.
    fn fit(&mut self, views: [(Mat4, Vec3); 2]) {
        for n in 0..=30 {
            self.distance = 1.25 + n as f32 * 0.025;
            let bench = self.matrix();
            if views.iter().all(|(vp, _)| {
                [-1.68, 1.68].into_iter().all(|x| {
                    [-1.23, 1.33].into_iter().all(|y| {
                        let p = *vp * bench * Vec3::new(x, y, 0.24).extend(1.);
                        p.w > 0. && p.x.abs() < 0.94 * p.w && p.y.abs() < 0.94 * p.w
                    })
                })
            }) {
                break;
            }
        }
    }
    fn anchor(&mut self, head: Mat4) {
        *self = Self {
            head: Some(head),
            origin_revision: self.origin_revision + 1,
            ..Default::default()
        };
    }
}

pub struct Lab {
    stereo: bool,
    focus: u8,
    quality: theme::Quality,
    pub hands_enabled: bool,
    haptics: bool,
    background: bool,
    pulse: Option<usize>,
    views: Option<[(Mat4, Vec3); 2]>,
    gallery: gallery::Gallery,
    mentor: mentor::Tutor,
    course: course::Studio,
    board: protocol::Board,
    archive: Archive,
    exp: Experiment,
    manual: Option<Experiment>,
    start_example: bool,
    restoring: bool,
    placement: Placement,
    controls: controls::Controls,
    last_ns: Option<i64>,
    fraction: u64,
    now: i64,
    deadline: i64,
    message: String,
    next_id: u64,
    trail: bool,
    theory: bool,
    exit: bool,
    delete_until: i64,
    #[cfg(feature = "scripted")]
    script: script::Script,
}

impl Lab {
    pub fn new(dir: PathBuf, demo: bool) -> Self {
        Self {
            stereo: false,
            focus: 0,
            quality: Default::default(),
            hands_enabled: false,
            haptics: false,
            background: false,
            pulse: None,
            views: None,
            gallery: gallery::Gallery::start(&dir, demo),
            mentor: Default::default(),
            course: course::Studio::new(dir.join("courses")),
            board: Default::default(),
            archive: Archive::new(dir.join("runs")),
            exp: Experiment::default(),
            manual: None,
            start_example: demo,
            restoring: false,
            placement: Placement::default(),
            controls: Default::default(),
            last_ns: None,
            fraction: 0,
            now: 0,
            deadline: 0,
            message: String::new(),
            next_id: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_micros() as u64,
            trail: true,
            theory: false,
            exit: false,
            delete_until: 0,
            #[cfg(feature = "scripted")]
            script: Default::default(),
        }
    }

    fn scene(&self) -> Scene<'_> {
        let e = &self.exp;
        let b = e.track();
        Scene {
            board: Some(&self.board),
            b,
            a: e.a.as_ref().map(|a| a.track(Some(b.now.tick))),
            ready: e.b.is_none(),
            paused: e.b.as_ref().is_some_and(Run::paused),
            reviewing: e.cursor.is_some(),
            slow: e.slow,
            example: self.manual.is_some(),
            trail: self.trail,
            theory: self.theory,
            guess: e.guess,
            selected: e.selected,
            message: if self.now < self.deadline {
                &self.message
            } else {
                ""
            },
            hover: self.controls.hover,
            held: self.controls.held(),
            ray: self.controls.ray,
            scale: self.placement.scale,
            left: self.controls.side == 0,
        }
    }

    fn say(&mut self, s: impl Into<String>) {
        self.message = s.into();
        self.deadline = self.now + 2_300_000_000;
    }

    fn save(&mut self) {
        if self.manual.is_some() {
            return;
        }
        if let Some(b) = self.exp.b.as_ref().or(self.exp.a.as_ref()) {
            let a = self
                .exp
                .a
                .clone()
                .filter(|a| a.track(None).now.run_id != b.track(None).now.run_id);
            if !self.archive.submit(Work::Save(a, Box::new(b.clone()))) {
                self.say("写入繁忙，尚未保存");
            }
        } else {
            self.say("请先释放摆球");
        }
    }

    fn replies(&mut self) {
        while let Ok(reply) = self.archive.rx.try_recv() {
            match reply {
                Ok(Reply::Saved) => {
                    if self.delete_until == 0 && self.manual.is_none() {
                        self.say("已保存配方和过门表")
                    }
                }
                Ok(Reply::Recipe(r, a)) => {
                    self.restoring = false;
                    self.gallery.restore_pair(*r, a);
                    self.say("配方与样本核对完成")
                }
                Ok(Reply::Captured) => self.say("已保存配方与模拟读数"),
                Ok(Reply::Deleted) => self.say("已删除本次记录"),
                Ok(Reply::Loaded(a, b)) => {
                    self.restoring = false;
                    self.controls = Default::default();
                    self.gallery.reset_watch();
                    self.exp = Experiment {
                        params: b.track(None).params,
                        a,
                        b: Some(*b),
                        ..Default::default()
                    };
                    self.exp.pause();
                    self.say("已恢复，点击继续或回看");
                }
                Err(err) => {
                    log::warn!("archive: {err}");
                    self.restoring = false;
                    self.say("无法读写，请检查本地记录");
                }
            }
        }
    }

    fn example(&mut self) {
        self.gallery.reset_watch();
        self.fraction = 0;
        if let Some(manual) = self.manual.take() {
            self.exp = manual;
            self.say("已返回手动实验");
            return;
        }
        self.exp.pause();
        let p = Params {
            length_m: 1.,
            ..Params::default()
        };
        let mut a = Run::new(1, Params::default(), Source::Example).unwrap();
        a.apply(Action::Gate).unwrap();
        a.advance(model::MAX_TICKS);
        let mut b = Run::new(2, p, Source::Example).unwrap();
        b.apply(Action::Gate).unwrap();
        self.manual = Some(std::mem::replace(
            &mut self.exp,
            Experiment {
                params: p,
                a: Some(a),
                b: Some(b),
                ..Default::default()
            },
        ));
        self.trail = true;
        self.say("示例回放，再点示例返回");
    }

    fn release(&mut self) {
        if self.exp.b.is_some() || self.manual.is_some() {
            return;
        }
        self.next_id += 1;
        let source = if cfg!(feature = "scripted") {
            Source::Script
        } else {
            Source::Manual
        };
        let p = self.exp.params;
        let run = match &self.exp.a {
            Some(a) => a.branch(self.next_id, p, source),
            None => Run::new(self.next_id, p, source),
        };
        if let Ok(run) = run {
            self.fraction = 0;
            self.gallery.reset_watch();
            self.exp.b = Some(run);
            self.say(if p.angle_rad == 0. {
                "振幅为零，无法测周期"
            } else {
                "静止释放，点计时门开始"
            });
        } else {
            self.say("参数越界，未释放");
        }
    }

    fn operate(&mut self, t: Target) {
        if self.haptics && self.controls.hover == Some(t) {
            self.pulse = Some(self.controls.side);
        }
        use Target::*;
        if t != Delete {
            self.delete_until = 0;
        }
        if self.restoring && t != Exit {
            return;
        }
        if self.manual.is_some()
            && matches!(
                t,
                Keep | Export | Restore | Delete | Reset | Gravity | Gate | Ball | Length
            )
        {
            self.say("只读示例，点示例返回");
            return;
        }
        match t {
            PanelAction(k) => self.panel(k),
            Exit => {
                if self.exp.b.is_some() {
                    self.save();
                }
                self.exit = true;
            }
            Example => self.example(),
            Export => self.save(),
            Restore => {
                self.exp.pause();
                self.restoring = self.archive.submit(Work::Restore);
                if !self.restoring {
                    self.say("读写繁忙");
                }
            }
            Delete => {
                let Some(r) = self.exp.b.as_ref().or(self.exp.a.as_ref()) else {
                    return;
                };
                let id = r.track(None).now.run_id;
                if self.delete_until == 0 || self.now >= self.delete_until {
                    self.delete_until = self.now + 2_300_000_000;
                    self.say("再点一次删除当前记录");
                } else if self.archive.submit(Work::Delete(id)) {
                    self.delete_until = 0;
                    self.gallery.reset_watch();
                    self.exp.b = None;
                    if self
                        .exp
                        .a
                        .as_ref()
                        .is_some_and(|a| a.track(None).now.run_id == id)
                    {
                        self.exp.a = None;
                    }
                    self.exp.reset_cursor();
                } else {
                    self.say("删除失败");
                }
            }
            Keep => {
                if let Some(b) = &self.exp.b {
                    self.exp.a = Some(b.clone());
                    self.save();
                    self.say("已保留 A，复位后做 B");
                } else {
                    self.say("请先释放摆球");
                }
            }
            Reset => {
                self.gallery.reset_watch();
                if self.exp.b.is_some() {
                    self.save();
                }
                self.exp.b = None;
                self.exp.slow = false;
                self.exp.reset_cursor();
                self.say("待发，可调整摆长与重力");
            }
            Guess(g) => self.exp.guess = Some(g),
            Gravity if self.exp.b.is_none() => {
                let g = &mut self.exp.params.gravity_m_s2;
                *g = if *g == 9.81 { 2.4525 } else { 9.81 };
            }
            Gravity | Length | Ball => self.say("运行中已锁定，请先复位"),
            Trail => self.trail = !self.trail,
            Theory => self.theory = !self.theory,
            Slow => self.exp.slow = !self.exp.slow,
            Recenter => self.placement.head = None,
            Seek(s) => {
                if let Some(r) = &self.exp.b {
                    let tick = ((s * HZ as f64).round() as u64).min(r.track(None).now.tick);
                    self.exp.pause();
                    self.exp.cursor = Some(tick);
                    self.exp.selected = [None, None];
                }
            }
            Mark(i) => {
                self.exp.pause();
                let Some(r) = &self.exp.b else { return };
                let Some(e) = r.track(None).events.get(i) else {
                    return;
                };
                self.exp.cursor = Some(e.tick);
                let pair = match self.exp.selected {
                    [Some(j), None] if j != i => Some(j),
                    _ => None,
                };
                if let Some(j) = pair {
                    self.exp.selected = [Some(j), Some(i)];
                    match r.pair(i, j) {
                        Ok(dt) => self.say(format!("同向间隔 {dt:.4} s")),
                        Err(_) => self.say("方向相反，含半周期，请重选"),
                    }
                } else {
                    self.exp.selected = [Some(i), None];
                    self.say(format!("#{}  {:.4} s  再选一点", e.sample_id, e.time_s));
                }
            }
            Step if self.exp.cursor.is_some() => {
                let tick = self.exp.cursor.unwrap() + 1;
                self.exp.cursor = Some(tick.min(self.exp.b.as_ref().unwrap().track(None).now.tick));
                self.exp.selected = [None, None];
            }
            Pause | Gate | Step => {
                let Some(r) = &mut self.exp.b else {
                    self.say("请先释放摆球");
                    return;
                };
                let action = match t {
                    Gate => {
                        if r.track(None).params.angle_rad == 0. {
                            self.say("振幅为零，无法测周期");
                            return;
                        }
                        if r.track(None).gate {
                            self.say("已开门，按同向过门计时");
                            return;
                        }
                        Action::Gate
                    }
                    Pause if r.paused() => Action::Resume,
                    Pause => Action::Pause,
                    _ => Action::Step,
                };
                if r.apply(action).is_err() {
                    self.say("请暂停后单步或复位");
                } else {
                    self.exp.reset_cursor();
                    self.say(match action {
                        Action::Gate => "计时门已开启",
                        Action::Resume => "已回到最新时刻",
                        Action::Step => "单步 1/240 s",
                        _ => "已暂停，可点曲线回看",
                    });
                }
            }
        }
    }

    fn advance(&mut self, ns: u64) {
        if let Some(b) = &mut self.exp.b
            && !b.paused()
        {
            let before = b.track(None);
            let had_period = before.period.is_some();
            self.fraction += ns * HZ * if self.exp.slow { 1 } else { 4 };
            b.advance(self.fraction / 4_000_000_000);
            self.fraction %= 4_000_000_000;
            let t = b.track(None);
            if !had_period && let Some(period) = t.period {
                log::info!(
                    "period id={} tick={} events={} T={:.8}",
                    t.now.run_id,
                    t.now.tick,
                    t.now.count,
                    period
                );
                if self.manual.is_none() {
                    self.save();
                }
            } else if t.now.tick == model::MAX_TICKS {
                self.say("已达 180 s，请复位或回看");
            }
        }
    }

    pub fn frame(&mut self, input: Input) -> Output<'_> {
        self.pulse = None;
        self.now = input.time_ns;
        self.replies();
        if input.focused && !input.interrupted && !input.recenter {
            self.mentor_poll();
        } else {
            self.mentor = Default::default();
        }
        #[cfg(feature = "enhanced")]
        self.speech_input(&input);
        if self.placement.head.is_none() || input.recenter {
            self.placement.anchor(input.head);
            if let Some(views) = self.views {
                self.placement.fit(views)
            }
        }
        if !input.focused || input.interrupted || input.recenter {
            self.gallery.playing = false;
            self.cancel();
            self.controls = Default::default();
            self.last_ns = None;
            self.fraction = 0;
            self.exp.pause();
            if self.exp.b.is_some() {
                self.say("实验已暂停，请主动继续");
            }
        } else {
            if self.start_example {
                self.start_example = false;
                self.example();
            }
            let elapsed = self
                .last_ns
                .replace(self.now)
                .map_or(0, |t| self.now.saturating_sub(t).max(0) as u64);
            if elapsed > 100_000_000 {
                self.say("显示延迟，模拟已减速");
            }
            let ns = elapsed.min(100_000_000);
            if !self.gallery.menu && self.gallery.index == 0 {
                self.advance(ns);
            }
            if !self.gallery.advance(ns) {
                self.say("求解异常，已暂停")
            }
            if self.board.tiles.is_empty() {
                self.rebuild();
            }
            #[cfg(feature = "scripted")]
            let input = {
                let mut script = std::mem::take(&mut self.script);
                let i = script.input(self, input);
                self.script = script;
                i
            };
            self.handle(input, ns as f32 * 1e-9);
        }
        self.rebuild();
        Output {
            scene: self.scene(),
            bench: self.placement.matrix(),
            exit: self.exit,
            stereo: self.stereo,
            focus: self.focus,
            pulse: self.pulse,
            background: self.background,
        }
    }
}

#[cfg(test)]
mod silent;
#[cfg(test)]
mod tests;
