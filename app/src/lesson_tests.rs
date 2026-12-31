//! W04. Synthetic right Touch poses. Drive only frame input and inspect the
//! resulting board, recipe exports and trial prefixes. Never set a cursor.
#![cfg(not(feature = "scripted"))]
use super::*;
use glam::Mat4;
use protocol::{Hand, Input};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const WATER: usize = 8;
const LIGHT: usize = 16;
const PARTICLE: usize = 48;
const STATIONS: [usize; 3] = [WATER, LIGHT, PARTICLE];

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Visit(Lab);
impl Visit {
    fn start(dir: &Path) -> Self {
        let mut v = Self(Lab::new(dir.to_owned(), false));
        v.frame(Hand::default(), 0);
        assert!(v.0.gallery.menu);
        v.press(OpenLesson);
        assert_eq!(v.0.gallery.index, WATER);
        v
    }
    fn frame(&mut self, h: Hand, dt: i64) {
        self.0.frame(Input {
            hands: [Hand::default(), h],
            head: Mat4::from_rotation_y(0.31),
            time_ns: self.0.now + dt,
            focused: true,
            ..Default::default()
        });
    }
    fn button(&self, key: Panel) -> &Tile {
        self.0
            .board
            .tiles
            .iter()
            .find(|t| t.action == Some(key))
            .unwrap_or_else(|| panic!("{} missing {key:?}", self.0.gallery.index))
    }
    fn text(&self, needle: &str) {
        assert!(
            self.0.board.tiles.iter().any(|t| t.text.contains(needle)),
            "{} missing {needle}",
            self.0.gallery.index
        )
    }
    fn aim(&self, p: Vec3, down: bool) -> Hand {
        let m = self.0.placement.matrix();
        Hand {
            aim: Some((
                m.transform_point3(p + Vec3::Z),
                m.transform_vector3(Vec3::NEG_Z).normalize(),
            )),
            trigger: if down { 1. } else { 0. },
            ..Default::default()
        }
    }
    fn press(&mut self, key: Panel) {
        let p = self.button(key).at;
        for down in [false, true, false] {
            self.frame(self.aim(p, down), 0);
        }
    }
    fn run(&self) -> &Recipe {
        &self.0.gallery.runs[&self.0.gallery.index]
    }
    fn value(&self, name: &str) -> f64 {
        self.0
            .gallery
            .frame
            .readings
            .iter()
            .find(|r| r.0 == name)
            .unwrap()
            .1
    }
    fn next(&mut self, index: usize) {
        let placement = self.0.placement.matrix();
        let records = self.0.gallery.runs.clone();
        let comparisons = self.0.gallery.comparisons.clone();
        self.press(Next);
        let g = &self.0.gallery;
        assert_eq!(self.0.placement.matrix(), placement);
        assert_eq!(g.index, index);
        assert!(g.cursor.is_none() && !g.playing && !g.help && g.graph.is_none());
        assert_eq!(self.0.board.wave.is_some(), index == WATER);
        assert_eq!(self.run().experiment, CATALOG[index].0);
        self.text(lookup(index).unwrap().0.question);
        for (i, r) in records {
            assert_eq!(g.runs[&i], r)
        }
        assert_eq!(g.comparisons, comparisons);
        assert_eq!(g.frame, self.run().frame(self.run().tick).unwrap());
    }
    fn wait_io(&mut self, key: Panel) {
        self.press(key);
        let result = if key == Save {
            "已保存配方与模拟读数"
        } else {
            "配方与样本核对完成"
        };
        let start = Instant::now();
        while self.0.scene().message != result {
            assert!(
                start.elapsed() < Duration::from_secs(4),
                "{key:?} {}",
                self.0.message
            );
            std::thread::sleep(Duration::from_millis(1));
            self.frame(Hand::default(), 0);
        }
        assert!(!self.0.restoring);
    }
    fn drag(&mut self, steps: f32) {
        let original = self.run().clone();
        let p = self.button(Handle(0)).at;
        let q = p + Vec3::X * (0.05 * steps);
        for (x, down) in [(p, false), (p, true), (q, true), (q, false)] {
            self.frame(self.aim(x, down), 0);
            if down {
                assert_eq!(self.run(), &original)
            }
        }
        let after = self.run();
        assert_eq!(after.parent, Some((original.run_id, original.tick)));
        assert_ne!(after.run_id, original.run_id);
        assert_eq!(&after.params[1..], &original.params[1..]);
        assert_ne!(after.params[0], original.params[0]);
        assert!(after.samples.is_empty() && after.predictions.is_empty() && after.tick == 0);
        self.press(Help);
        self.text("证据不足");
        self.press(Help);
        self.press(Mentor(0));
        self.text("未选样本");
        self.press(Mentor(13));
    }
    fn play_to(&mut self, tick: u64, slow: bool) {
        // Inputs are on a fixed host display clock. Fast mode traverses a
        // station in 10 s, and slow mode in 40 s. No direct model stepping.
        let span = if slow {
            40_000_000_000u64
        } else {
            10_000_000_000
        };
        let mut ns = ((tick - self.run().tick) * span).div_ceil(self.run().clock.1);
        self.press(Run);
        assert!(self.0.gallery.playing);
        while ns > 0 {
            let dt = ns.min(100_000_000);
            self.frame(Hand::default(), dt as i64);
            ns -= dt;
        }
        if self.0.gallery.playing {
            self.press(Run)
        }
        assert_eq!(self.run().tick, tick);
        assert!(!self.0.gallery.playing);
    }
    fn sample(&mut self, tick: u64) {
        self.press(Sample);
        let r = self.run();
        let row = r.samples.last().unwrap();
        assert_eq!(
            (r.tick, row.tick, row.seq),
            (tick, tick, r.samples.len() as u64)
        );
        assert_eq!(row.readings.len(), self.0.gallery.frame.readings.len());
        for ((key, x, u), &(name, y, unit)) in
            row.readings.iter().zip(&self.0.gallery.frame.readings)
        {
            assert_eq!((key.as_str(), *x, u.as_str()), (name, y, unit));
        }
    }
    fn overlay(&mut self) {
        let before = self.run().clone();
        let f = self.0.gallery.frame.clone();
        let bars = |frame: &Frame| {
            frame
                .lines
                .iter()
                .filter(|l| l.2 == MINT)
                .copied()
                .collect::<Vec<_>>()
        };
        self.press(Parameter(3));
        self.press(Change(1));
        let visible = &self.0.gallery.frame;
        assert!(visible.lines.len() > f.lines.len());
        assert_eq!(visible.readings, f.readings);
        assert_eq!(visible.balls, f.balls);
        assert_eq!(bars(visible), bars(&f));
        assert_eq!(self.run().run_id, before.run_id);
        assert_eq!(self.run().tick, before.tick);
        assert_eq!(self.run().seed, before.seed);
        assert_eq!(self.run().samples, before.samples);
        assert_eq!(self.run().predictions, before.predictions);
        self.press(Change(-1));
        assert_eq!(self.run(), &before);
        assert_eq!(self.0.gallery.frame, f);
    }
    fn trials(&mut self, visibility: f64) {
        assert_eq!(self.run().seed, 4101);
        assert!((self.value("理论可见度") - visibility).abs() < 0.001);
        let mut counts = [0u64; 400];
        for tick in 1..=64 {
            self.press(Advance);
            assert_eq!(self.value("有效制备"), tick as f64);
            let pixel = self.value("末次像素");
            assert!(pixel.fract() == 0. && (0.0..400.0).contains(&pixel));
            counts[pixel as usize] += 1;
            assert_eq!(self.value("像素次数"), counts[200] as f64);
            assert_eq!(self.0.gallery.frame.balls.len(), 1);
            if tick == 1 || tick == 64 {
                self.sample(tick)
            }
        }
        let prefix = self.0.gallery.frame.clone();
        let peak = *counts.iter().max().unwrap() as f64;
        let mut recovered = [0u64; 400];
        for &(a, b, c) in &prefix.lines {
            if c == MINT {
                let j = (a[0] / 0.0045 + 199.5).round() as usize;
                assert_eq!(recovered[j], 0);
                recovered[j] = ((b[1] - a[1]) * peak / 0.75).round() as u64;
            }
        }
        assert_eq!(counts, recovered);
        self.overlay();
        for n in [1024, 16384] {
            self.play_to(n, false);
            self.sample(n);
            assert_eq!(self.value("有效制备"), n as f64);
        }
        let source = self.run().clone();
        assert_eq!(source.samples.len(), 4);
        self.press(Chart(0));
        for _ in 0..2 {
            self.press(Chart(2))
        }
        self.text("B #2");
        self.text("64 次");
        self.press(Chart(5));
        assert_eq!(self.0.gallery.cursor, Some(64));
        assert_eq!(self.0.gallery.frame, prefix);
        self.press(Sample);
        self.text("回看只读");
        assert_eq!(self.run(), &source);
        // Leave and return through the actual catalog to resume at source end.
        self.press(Menu);
        self.press(Open(PARTICLE));
        assert!(!self.0.gallery.lesson);
        self.press(Menu);
        self.press(OpenLesson);
        self.next(LIGHT);
        self.next(PARTICLE);
        assert_eq!(self.run(), &source);
        assert_eq!(self.0.gallery.frame, source.frame(16384).unwrap());
    }
    fn batch(&mut self, condition: usize) {
        self.press(Guess(-1));
        match self.0.gallery.index {
            WATER => {
                self.play_to(150, true);
                self.sample(150);
                let ratio = self.value("两周期振幅") / self.value("左振幅");
                if condition == 0 {
                    assert!((ratio - 2.).abs() < 0.01)
                } else {
                    assert!(ratio.abs() < 0.01)
                }
            }
            LIGHT => {
                self.play_to(300, false);
                self.sample(300);
                assert_eq!(
                    self.run().params[..4],
                    [40. + condition as f64 * 10., 150., 600., 24.]
                );
                // This is the user-selectable 24 mm pixel, not an exact
                // sin(theta)=0.012 analytic probe.
                let intensity = self.value("点强");
                if condition == 0 {
                    assert!(intensity > 0.01)
                } else {
                    assert!(intensity < 1e-8 && self.value("像素均强") > intensity)
                }
            }
            PARTICLE => self.trials([1., 0.5, 0.][condition]),
            _ => unreachable!(),
        }
        self.press(Guess(1));
        let r = self.run().clone();
        assert_eq!(r.predictions, [(0, -1), (r.tick, 1)]);
        self.press(Help);
        self.text("本地提示");
        self.press(Help);
        self.press(Mentor(0));
        self.text("本地引用");
        self.text(&format!("tick {}", r.tick));
        self.press(Mentor(13));
        assert_eq!(self.run(), &r);
    }
    fn station(&mut self, i: usize) {
        let (duration, end, mode, quantity, unit, steps) = match i {
            WATER => (8., 1200, "s", "两周期振幅", "mm", 12.),
            LIGHT => (6., 1200, "s", "点强", "1", 2.),
            PARTICLE => (16384., 16384, "trial", "有效制备", "1", 4.),
            _ => unreachable!(),
        };
        assert_eq!(self.0.gallery.index, i);
        assert_eq!(self.run().clock, (duration, end, mode.into()));
        assert_eq!(self.run().tick, 0);
        assert!(self.run().samples.is_empty() && self.run().predictions.is_empty());
        assert!(!self.0.gallery.comparisons.contains_key(&i));
        assert!(self.button(Slow).text.contains("常速"));
        if i == WATER {
            self.press(Slow)
        }
        self.press(Help);
        self.text("证据不足");
        self.press(Help);
        self.batch(0);
        self.press(Compare);
        let a = self.run().clone();
        self.drag(steps);
        self.batch(1);
        if i == PARTICLE {
            self.drag(2.);
            self.batch(2);
        }
        let b = self.run().clone();
        assert_eq!(self.0.gallery.comparisons[&i], a);
        assert_eq!(a.tick, b.tick);
        self.press(Chart(0));
        // The ordinate now omits the unit sentinel "1". Match the actual
        // physical unit and selected numeric value, including the sample id.
        let symbol = if unit == "1" { "" } else { unit };
        let last = b.samples.last().unwrap();
        let reading = &last.readings[0];
        assert_eq!((reading.0.as_str(), reading.2.as_str()), (quantity, unit));
        self.text(&format!(
            "{quantity}  {symbol}    0 – {} {}    仅显示采样点",
            fmt(lookup(i).unwrap().0.time(b.tick)),
            b.display_unit()
        ));
        self.text(&format!(
            "B #{}   {} {}   {} {symbol}    第 {} / {} 组",
            last.seq,
            fmt(lookup(i).unwrap().0.time(last.tick)),
            b.display_unit(),
            fmt(reading.1),
            b.samples.len(),
            b.samples.len()
        ));
        self.text("单量对照");
        self.text("首通道预测");
        self.press(Chart(1));
        let actual = self.0.gallery.frame.clone();
        for k in [Rotate, Palette, Slow, More, Slow] {
            self.press(k)
        }
        let mut h = self.aim(Vec3::ZERO, false);
        h.primary = true;
        h.stick = [0., 1.];
        let old_scale = self.0.scene().scale;
        self.frame(h, 50_000_000);
        assert!(self.0.scene().scale > old_scale);
        assert_eq!(self.0.gallery.frame, actual);
        assert_eq!(self.run(), &b);
        assert_eq!(self.0.gallery.comparisons[&i], a);
        self.wait_io(Save);
        println!(
            "W04 {} A={} B={} clock={:?} ticks={:?} {quantity} {unit}",
            b.experiment,
            a.run_id,
            b.run_id,
            b.clock,
            b.samples.iter().map(|s| s.tick).collect::<Vec<_>>()
        );
    }
}

#[test]
fn three_stations_preserve_clocks_prefixes_and_segmented_exports() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp = Scratch(std::env::temp_dir().join(format!("lesson-{}-{nonce}", std::process::id())));
    fs::create_dir(&tmp.0).unwrap();
    let mut v = Visit::start(&tmp.0);
    for (station, next) in [(WATER, LIGHT), (LIGHT, PARTICLE), (PARTICLE, WATER)] {
        v.station(station);
        v.next(next);
    }
    assert!(v.button(Slow).text.contains("慢放"));
    let runs = v.0.gallery.runs.clone();
    let refs = v.0.gallery.comparisons.clone();
    assert_eq!((runs.len(), refs.len()), (3, 3));
    drop(v);
    let mut ids = std::collections::BTreeSet::new();
    for r in runs.values().chain(refs.values()) {
        assert!(ids.insert(r.run_id));
        let csv = tmp.0.join("runs").join(format!(
            "{}-{}-{}-{}.csv",
            r.experiment,
            r.run_id,
            r.tick,
            r.samples.len()
        ));
        assert_eq!(fs::read_to_string(csv).unwrap(), r.csv());
    }
    let mut reopened = Visit::start(&tmp.0);
    for i in STATIONS {
        if i != WATER {
            reopened.next(i)
        }
        assert_eq!(reopened.run().tick, 0);
        reopened.wait_io(Load);
        assert_eq!(reopened.run(), &runs[&i]);
        assert_eq!(reopened.0.gallery.comparisons[&i], refs[&i]);
        assert!(!reopened.0.gallery.playing);
        assert_eq!(
            reopened.0.gallery.frame,
            runs[&i].frame(runs[&i].tick).unwrap()
        );
    }
    reopened.next(WATER);
    assert_eq!(reopened.0.gallery.runs, runs);
    assert_eq!(reopened.0.gallery.comparisons, refs);
}
