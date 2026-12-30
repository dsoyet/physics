//! Offline evidence using normal input, gallery, archive, and scene. No Android entry point.
use super::*;
use model::lab::{CATALOG, Recipe, lookup};
use protocol::{Hand, Panel as P, Target::*};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

struct Visit(Lab, Vec<String>);
impl Visit {
    fn send(&mut self, hand: Hand, elapsed: i64) {
        let l = &mut self.0;
        l.frame(Input {
            hands: [Hand::default(), hand],
            head: Mat4::IDENTITY,
            focused: true,
            time_ns: l.now + elapsed,
            ..Default::default()
        });
    }
    fn project(&self, target: Target) -> Value {
        let s = self.0.scene();
        let p = view::center(&s, target);
        let bench = self.0.placement.matrix();
        let [left, right] = self.0.views.unwrap().map(|(vp, eye)| {
            let local = (vp * bench, bench.inverse().transform_point3(eye));
            let clip = local.0 * p.extend(1.);
            let projected = clip.truncate() / clip.w;
            json!({"ndc":projected.to_array(),"visible":view::visible(&s,p,[local;2]),"w":clip.w})
        });
        json!({"L":left,"R":right})
    }
    fn press(&mut self, t: Target, to: Option<Vec3>) {
        let origin = view::center(&self.0.scene(), t);
        self.send(script::aimed(&self.0, origin, 1, false), 0);
        assert_eq!(self.0.controls.hover, Some(t), "{}", self.0.gallery.index);
        self.1.push(format!("{t:?}"));
        self.send(script::aimed(&self.0, origin, 1, true), 0);
        if let Some(dest) = to {
            self.send(script::aimed(&self.0, dest, 1, true), 0);
        }
        self.send(script::aimed(&self.0, to.unwrap_or(origin), 1, false), 0);
    }
    fn click(&mut self, p: P) {
        self.press(PanelAction(p), None);
    }
    fn text(&self) -> Vec<String> {
        self.0.board.tiles.iter().map(|t| t.text.clone()).collect()
    }
    fn wait(&mut self, message: &str) {
        let start = Instant::now();
        while self.0.scene().message != message {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "archive {}",
                self.0.message
            );
            std::thread::sleep(Duration::from_millis(1));
            self.send(Hand::default(), 0);
        }
    }
    fn zoom(&mut self) -> [f32; 2] {
        let before = self.0.scene().scale;
        self.send(
            Hand {
                aim: Some((Vec3::ZERO, Vec3::NEG_Z)),
                primary: true,
                stick: [0., 1.],
                ..Default::default()
            },
            50_000_000,
        );
        [before, self.0.scene().scale]
    }
    fn run(&self) -> &Recipe {
        &self.0.gallery.runs[&self.0.gallery.index]
    }

    fn gallery(&mut self, i: usize) -> Value {
        let s = lookup(i).unwrap().0;
        let base = self.run().clone();
        let intro = self.text();
        self.click(P::Mentor(0));
        let hidden = self.text();
        self.click(P::Mentor(13));
        let t = PanelAction(P::Handle(0));
        let step = if s.params[0].default == s.params[0].max {
            -1.
        } else {
            1.
        };
        let dest = view::center(&self.0.scene(), t) + Vec3::X * (step * 0.055);
        self.press(t, Some(dest));
        self.click(P::Advance);
        self.click(P::Sample);
        let first = self.run().clone();
        assert_ne!(first.run_id, base.run_id);
        self.click(P::Mentor(0));
        self.click(P::Mentor(3));
        let mut hint = self.text();
        self.click(P::Mentor(17));
        let mut feedback = self.text();
        self.click(P::Mentor(13));
        self.click(P::Run);
        assert!(self.0.gallery.playing);
        self.click(P::Run);
        let paused = self.run().tick;
        self.send(Hand::default(), 50_000_000);
        let pause = [paused, self.run().tick];
        self.click(P::Skip);
        self.click(P::Sample);
        let second = self.run().clone();
        let locked = model::mentor::Evidence::selected(&second, 2, 1, true)
            .unwrap()
            .hint(2);
        // A variance needs more than one trial. Check the tutor again after
        // a real second capture, without using the theoretical substitute.
        if i == 61 {
            self.click(P::Mentor(0));
            self.click(P::Mentor(3));
            hint = self.text();
            self.click(P::Mentor(17));
            feedback = self.text();
            self.click(P::Mentor(13));
        }
        self.click(P::Chart(0));
        self.click(P::Chart(2));
        self.click(P::Chart(5));
        let readout = self.0.gallery.frame.readings.clone();
        let cursor = self.0.gallery.cursor;
        self.click(P::Sample);
        let read_only = self.0.scene().message.to_owned();
        let scale = self.zoom();
        assert_eq!(self.run(), &second);
        self.click(P::Save);
        self.wait("已保存配方与模拟读数");
        self.click(P::Reset);
        self.click(P::Load);
        self.wait("配方与样本核对完成");
        let restored = self.run().clone();
        let comparison = self.0.gallery.comparisons.get(&i).cloned();
        // Separate range check at the regular command handler. The recorded
        // experimental manipulation above used the held controller, not this call.
        self.0.panel(P::Parameter(0));
        self.0.panel(P::Change(-100_000));
        let limit = self.run().params[0];
        self.0.panel(P::Change(-1));
        let boundary = self.0.scene().message.to_owned();
        json!({"base":base,"first":first,"second":second,"restored":restored,"comparison":comparison,
               "intro":intro,"hidden":hidden,"locked":locked,"hint":hint,"feedback":feedback,"pause":pause,
               "scale":scale,"cursor":cursor,"readout":readout,"read_only":read_only,
               "limit":limit,"minimum":s.params[0].min,"boundary":boundary,"question":s.question})
    }

    fn pendulum(&mut self) -> Value {
        self.press(Ball, None);
        self.press(Gate, None);
        self.0.exp.b.as_mut().unwrap().advance(2700);
        self.press(Pause, None);
        self.press(Keep, None);
        self.press(Reset, None);
        self.press(
            Length,
            Some(view::knob(Params {
                length_m: 1.,
                ..Default::default()
            })),
        );
        self.press(Ball, None);
        self.press(Gate, None);
        self.0.exp.b.as_mut().unwrap().advance(5400);
        self.press(Pause, None);
        let tick = self.0.exp.track().now.tick;
        self.send(Hand::default(), 50_000_000);
        let pause = [tick, self.0.exp.track().now.tick];
        self.press(Mark(0), None);
        self.press(Mark(1), None);
        let opposite = self.0.scene().message.to_owned();
        self.click(P::Hide);
        self.click(P::Mentor(0));
        let hidden = self.text();
        self.click(P::Mentor(13));
        self.click(P::Hide);
        self.click(P::Mentor(0));
        let hint = self.text();
        self.click(P::Mentor(13));
        self.press(Mark(4), None);
        self.press(Mark(12), None);
        let cursor = self.0.exp.track().now.tick;
        let before = self.0.exp.b.as_ref().unwrap().json().unwrap();
        let scale = self.zoom();
        assert_eq!(self.0.exp.b.as_ref().unwrap().json().unwrap(), before);
        self.press(Export, None);
        self.wait("已保存配方和过门表");
        self.press(Restore, None);
        self.wait("已恢复，点击继续或回看");
        let a = self.0.exp.a.as_ref().unwrap().json().unwrap();
        let b = self.0.exp.b.as_ref().unwrap().json().unwrap();
        json!({"pause":pause,"scale":scale,"cursor":cursor,"opposite":opposite,
               "hint":hint,"hidden":hidden,"a":a,"b":b,"before":before})
    }
}

#[test]
#[ignore = "task quality-observations"]
fn capture() {
    let revision = std::env::var("PHYSICS_REVISION").unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dist/quality/q04")
        .join(&revision)
        .join("observations");
    let mut failures = vec![];
    for (i, &(id, _)) in CATALOG.iter().enumerate() {
        let folder = root.join(id);
        let output = folder.join("host.json");
        if output.exists() {
            continue;
        }
        let result = std::panic::catch_unwind(|| {
            fs::create_dir_all(&folder).unwrap();
            let mut visit = Visit(Lab::new(folder, false), vec![]);
            visit.0.views = Some(crate::silent::quality::eyes(false));
            visit.send(Hand::default(), 0);
            assert!(visit.0.gallery.menu);
            visit.click(P::Domain(i / 8));
            let card = visit.project(PanelAction(P::Open(i)));
            visit.click(P::Open(i));
            let actual = CATALOG[visit.0.gallery.index].0;
            let ret = visit.project(PanelAction(P::Menu));
            visit.click(P::Menu);
            let back = visit.0.gallery.menu;
            visit.click(P::Open(i));
            visit.click(P::Next);
            let next = CATALOG[visit.0.gallery.index].0;
            visit.click(P::Previous);
            assert_eq!(visit.0.gallery.index, i);
            let result = if i == 0 {
                visit.pendulum()
            } else {
                visit.gallery(i)
            };
            let data = json!({"id":id,"revision":revision,"card":card,"return":ret,"back":back,
                  "actual":actual,"next":next,"events":visit.1,"capture":result});
            fs::write(output, serde_json::to_vec(&data).unwrap()).unwrap();
        });
        if result.is_err() {
            failures.push(id);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
