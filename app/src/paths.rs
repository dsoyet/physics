//! Desktop repetition of the user-facing keys. No calls to panel() or timeline setters.
use super::*;
use protocol::{Hand, Input};
use serde_json::json;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

struct Driver {
    app: Lab,
    ns: i64,
    keys: Vec<String>,
}

impl Driver {
    fn frame(&mut self, target: Option<Panel>, dt: i64) {
        self.ns += dt;
        let mut input = Input {
            time_ns: self.ns,
            focused: true,
            ..Default::default()
        };
        input.hands[1].aim = Some((Vec3::ZERO, Vec3::NEG_Z));
        if let Some(t) = target {
            let p = self
                .app
                .board
                .tiles
                .iter()
                .find(|k| k.action == Some(t))
                .unwrap_or_else(|| panic!("{t:?} unavailable"))
                .at;
            let m = self.app.placement.matrix();
            input.hands[1] = Hand {
                aim: Some((
                    m.transform_point3(p + Vec3::Z),
                    m.transform_vector3(Vec3::NEG_Z).normalize(),
                )),
                trigger: 1.,
                ..Default::default()
            };
            self.keys.push(format!("{t:?}"));
        }
        self.app.frame(input);
    }
    fn press(&mut self, k: Panel) {
        self.frame(Some(k), 13_888_889);
        self.frame(None, 13_888_889);
    }
    fn text(&self, key: &str) -> String {
        self.app
            .board
            .tiles
            .iter()
            .find(|t| t.text.contains(key))
            .unwrap_or_else(|| panic!("missing {key} at {:?}", self.keys))
            .text
            .clone()
    }
    fn wait(&mut self, restore: bool) {
        let start = Instant::now();
        while if restore {
            self.app.restoring
        } else {
            !self.app.message.starts_with("已保存配方与模拟读数")
        } {
            assert!(
                start.elapsed() < Duration::from_secs(4),
                "archive timeout {}",
                self.app.message
            );
            std::thread::sleep(Duration::from_millis(1));
            self.frame(None, 13_888_889);
        }
    }
    fn play(&mut self) {
        self.press(Run);
        for _ in 0..20 {
            self.frame(None, 100_000_000);
        }
        self.press(Run);
        assert!(!self.app.gallery.playing);
        self.press(Sample);
    }
    fn check(&mut self, dir: &std::path::Path, i: usize, id: &str) {
        self.frame(None, 0);
        self.frame(None, 13_888_889);
        self.press(Menu);
        self.press(Domain(i / 8));
        self.press(Open(i));
        assert_eq!(self.app.gallery.index, i);
        let (s, _) = lookup(i).unwrap();
        self.text(s.question);
        self.press(Help);
        let missing = self.text("证据不足");
        assert!(missing.contains(s.limit));
        self.press(Mentor(0));
        self.text("未选样本");
        self.press(Mentor(2));
        self.text("证据不足");
        self.press(Mentor(13));
        self.press(Guess(-1));
        self.play();
        let a = self.app.gallery.runs[&i].clone();
        assert_eq!(a.samples.len(), 1);
        assert!(a.tick > 1);
        let hint = self.text("本地提示");
        let c = &a.samples[0];
        let (name, value, unit) = &c.readings[0];
        for k in [name, unit, &fmt(*value), &format!("#{}", c.seq), s.limit] {
            assert!(hint.contains(k), "{hint}");
        }
        self.press(Help);
        self.press(Mentor(0));
        self.text("本地引用");
        self.text(&format!("tick {}", a.tick));
        self.press(Mentor(2));
        self.text(name);
        self.press(Mentor(3));
        let explanation = self
            .app
            .board
            .tiles
            .iter()
            .filter(|t| t.action.is_none())
            .map(|t| t.text.as_str())
            .collect::<String>();
        assert!(explanation.contains(name));
        self.press(Mentor(13));
        self.press(Guess(1));
        self.press(Compare);
        self.press(Save);
        self.wait(false);
        let saved = self.app.gallery.runs[&i].clone();
        assert_eq!(saved.predictions, [(0, -1), (a.tick, 1)]);
        self.press(Rewind);
        let cursor = self.app.gallery.cursor.unwrap();
        assert!(cursor < a.tick);
        assert_eq!(self.app.gallery.frame, saved.frame(cursor).unwrap());
        self.press(Sample);
        self.text("回看只读");
        assert_eq!(self.app.gallery.runs[&i], saved);
        self.press(Parameter(0));
        self.press(Change(if s.params[0].default >= s.params[0].max {
            -1
        } else {
            1
        }));
        self.play();
        let b = self.app.gallery.runs[&i].clone();
        assert_eq!(b.parent, Some((a.run_id, cursor)));
        assert_eq!(a.tick, b.tick);
        assert_eq!(b.params[1..], a.params[1..]);
        assert_ne!(a.params[0], b.params[0]);
        assert_eq!(self.app.gallery.comparisons[&i], saved);
        self.text("按同一时刻");
        self.press(Chart(0));
        self.text("模拟仪器");
        self.text("B #1");
        self.press(Chart(1));
        self.press(Palette);
        self.press(Rotate);
        self.press(Slow);
        assert_eq!(b, self.app.gallery.runs[&i]);
        self.press(Load);
        self.wait(true);
        assert_eq!(self.app.gallery.runs[&i], saved);
        assert!(!self.app.gallery.playing);
        self.press(Slow);
        self.play();
        let resumed = self.app.gallery.runs[&i].clone();
        assert!(resumed.tick > saved.tick);
        let mut direct = Recipe::new(i, saved.run_id, saved.source).unwrap();
        direct.predictions = saved.predictions.clone();
        for tick in [saved.tick, resumed.tick] {
            direct.tick = tick;
            direct.measure().unwrap();
        }
        assert_eq!(direct, resumed);
        self.press(Chart(0));
        self.text("B #2");
        self.press(Chart(2));
        self.text("B #1");
        self.press(Chart(4));
        self.press(Chart(5));
        assert_eq!(self.app.gallery.cursor, Some(saved.tick));
        assert_eq!(self.app.gallery.runs[&i], resumed);
        self.press(Menu);
        assert!(self.app.gallery.menu);
        let data = json!({"id":id,"question":s.question,"missing":missing,"hint":hint,"cursor":cursor,"keys":self.keys,"explanation":explanation,"a":saved,"b":b,"resume":resumed,"source":"host synthetic right trigger"});
        std::fs::write(
            dir.join(format!("{id}.json")),
            serde_json::to_vec(&data).unwrap(),
        )
        .unwrap();
    }
}
#[test]
#[ignore = "Use task paths for measurement, review, export and reload"]
fn evidence_paths() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/paths");
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("PHYSICS_IDS").unwrap_or_default();
    let mut errors = vec![];
    for (i, &(id, _)) in CATALOG.iter().enumerate().skip(1) {
        if !only.is_empty() && !only.split(',').any(|e| e == id) {
            continue;
        }
        eprintln!("checking {id}");
        let result = std::panic::catch_unwind(|| {
            let mut d = Driver {
                app: Lab::new(dir.clone(), false),
                ns: 0,
                keys: vec![],
            };
            d.check(&dir, i, id)
        });
        if result.is_err() {
            errors.push(id);
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
}
