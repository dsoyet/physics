//! Black-box replay through the same controller mapping as the ordinary APK.
//! All poses synthetic. Reads task paths, writes to a new folder under dist.
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Vec3};
use model::lab::{CATALOG, Recipe, lookup};
use physics::{Lab, Output};
use protocol::{
    Hand, Input,
    Panel::*,
    Target::{self, PanelAction as P},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

struct Station {
    lab: Lab,
    now: i64,
}
impl Station {
    fn frame(&mut self, h: Hand, ns: i64) -> Output<'_> {
        self.now += ns;
        self.lab.frame(Input {
            focused: true,
            head: Mat4::IDENTITY,
            time_ns: self.now,
            hands: [Hand::default(), h],
            ..Default::default()
        })
    }
    fn rest(&mut self) -> Output<'_> {
        self.frame(Hand::default(), 0)
    }
    fn aim(&mut self, t: Target) -> Result<Hand> {
        let out = self.rest();
        if let P(k) = t {
            ensure!(
                out.scene
                    .board
                    .is_some_and(|b| b.tiles.iter().any(|a| a.action == Some(k))),
                "missing {t:?}"
            );
        }
        let c = view::center(&out.scene, t);
        Ok(Hand {
            aim: Some((out.bench.transform_point3(c + Vec3::Z), Vec3::NEG_Z)),
            ..Default::default()
        })
    }
    fn tap(&mut self, t: Target) -> Result<()> {
        let h = self.aim(t)?;
        self.frame(h, 0);
        self.frame(Hand { trigger: 1., ..h }, 0);
        self.frame(h, 0);
        Ok(())
    }
    fn wait(&mut self, mut dt: i64) {
        while dt > 0 {
            let step = dt.min(100_000_000);
            self.frame(Hand::default(), step);
            dt -= step;
        }
    }
    fn gates(&mut self) -> Result<Value> {
        use Target::*;
        let mut results = vec![];
        for (length, reference) in [(0.25, 1.003511), (1., 2.007022)] {
            if length == 1. {
                self.tap(Keep)?;
                self.tap(Reset)?;
                let h = self.aim(Length)?;
                self.frame(h, 0);
                let down = Hand { trigger: 1., ..h };
                self.frame(down, 0);
                for _ in 0..2 {
                    self.frame(
                        Hand {
                            stick: [1., 0.],
                            ..down
                        },
                        0,
                    );
                    self.frame(down, 0);
                }
                self.frame(h, 0);
            }
            self.tap(Ball)?;
            let s = self.rest().scene;
            ensure!(
                !s.ready
                    && s.b.now.omega == 0.
                    && s.b.params.length_m == length
                    && (s.b.params.angle_rad.to_degrees() - 5.).abs() < 1e-6
            );
            self.tap(Gate)?;
            self.tap(Gravity)?;
            let s = self.rest().scene;
            ensure!(
                s.message.contains("锁定") && s.b.params.gravity_m_s2 == 9.81,
                "gravity {}",
                s.message
            );
            self.wait(22_000_000_000);
            self.tap(Pause)?;
            let t = self.rest().scene.b;
            let events = t
                .events
                .iter()
                .filter(|e| e.negative)
                .take(11)
                .collect::<Vec<_>>();
            ensure!(events.len() == 11);
            let dt = (events[10].time_s - events[0].time_s) / 10.;
            ensure!(
                (dt / reference - 1.).abs() <= 0.005
                    && (dt - t.period.context("period")?).abs() < 1e-12
            );
            results.push(json!({"run":t.now.run_id,"length":length,"period":dt,"samples":events.iter().map(|e|e.time_s).collect::<Vec<_>>()}));
        }
        self.tap(Target::Mark(0))?;
        self.tap(Target::Mark(1))?;
        let msg = self.rest().scene.message.to_owned();
        ensure!(msg.contains("方向相反"), "direction {msg}");
        self.tap(Target::Mark(0))?;
        self.tap(Target::Mark(20))?;
        let s = self.rest().scene;
        ensure!(
            s.message.contains("同向间隔") && s.a.is_some(),
            "{}",
            s.message
        );
        Ok(json!({"id":"MEC-01","runs":results,"counter":msg,"repair":s.message}))
    }
    fn drag(&mut self, id: &str, j: usize, delta: f32, cancel: bool) -> Result<String> {
        let mut h = self.aim(P(Handle(j)))?;
        if id == "QO-08" {
            // At normal incidence the Z basis physically occludes the centre.
            let (o, d) = h.aim.unwrap();
            let offset = Vec3::X * 0.21;
            h.aim = Some((o + offset, (d * 0.62 - offset).normalize()));
        }
        let dx = self.rest().bench.transform_vector3(Vec3::X * delta);
        let (o, d) = h.aim.unwrap();
        let end = Hand {
            aim: Some((o + dx, d)),
            ..h
        };
        self.frame(h, 0);
        self.frame(Hand { trigger: 1., ..h }, 0);
        let text = self
            .frame(Hand { trigger: 1., ..end }, 0)
            .scene
            .message
            .to_string();
        ensure!(text.contains("松开采用"), "no preview {text}");
        let out = self.frame(if cancel { Hand::default() } else { end }, 0);
        if cancel {
            ensure!(
                out.scene.message.contains("未提交"),
                "no cancellation {text}"
            );
        }
        Ok(text)
    }
    fn record(&mut self, r: &Recipe) -> Result<()> {
        self.tap(P(Run))?;
        self.wait(((r.tick * 10_000_000_000).div_ceil(r.clock.1)) as i64);
        if r.tick < r.clock.1 {
            self.tap(P(Run))?;
        }
        self.tap(P(Sample))?;
        let s = self.rest().scene;
        ensure!(s.message.contains("已记录 #1"), "sampling {}", s.message);
        Ok(())
    }
    fn compare(
        &mut self,
        i: usize,
        id: &str,
        path: &Path,
        variant: Option<(usize, i32)>,
    ) -> Result<Value> {
        self.tap(P(Menu))?;
        self.tap(P(Domain(i / 8)))?;
        self.tap(P(Open(i)))?;
        let file: Value = serde_json::from_slice(&fs::read(format!("dist/paths/{id}.json"))?)?;
        let mut a: Recipe = serde_json::from_value(file["a"].clone())?;
        if variant.is_some() && matches!(id, "QM-01" | "QO-01" | "AST-01") {
            a.tick = a.clock.1;
        }
        let b: Recipe = serde_json::from_value(file["b"].clone())?;
        let (s, _) = lookup(i).unwrap();
        let j = variant.map_or(usize::from(id == "HEP-06"), |v| v.0);
        let p = &s.params[j];
        let n = (b.params[0] - a.params[0]) / s.params[0].step;
        ensure!((n.abs() - 1.).abs() < 1e-7 && a.params[1..] == b.params[1..]);
        let delta = variant.map_or(if j == 1 { 1. } else { n as f32 }, |v| v.1 as f32) * 0.05;
        let preview = self.drag(id, j, delta, true)?;
        ensure!(preview.contains(p.name), "overlap {preview}");
        self.record(&a)?;
        self.tap(P(Compare))?;
        let changed = self.drag(id, j, delta, false)?;
        ensure!(changed.contains(p.name), "occluded {changed}");
        self.record(if variant.is_some() { &a } else { &b })?;
        self.tap(P(Save))?;
        let start = Instant::now();
        while self.rest().scene.message != "已保存配方与模拟读数" {
            ensure!(start.elapsed() < Duration::from_secs(4), "save timeout");
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut actual = vec![];
        for f in fs::read_dir(path.join("runs"))? {
            let f = f?.path();
            if f.extension().is_some_and(|e| e == "json")
                && f.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(&format!("{id}-"))
            {
                actual.push(Recipe::restore(&fs::read_to_string(f)?)?);
            }
        }
        actual.sort_by_key(|v| v.run_id);
        ensure!(
            actual.len() == 2 && actual[1].parent == Some((actual[0].run_id, a.tick)),
            "branch"
        );
        if let Some((field, steps)) = variant {
            let mut params = a.params.clone();
            params[field] += p.step * steps as f64;
            for (r, expected) in actual.iter().zip([&a.params, &params]) {
                ensure!(
                    &r.params == expected
                        && r.seed == a.seed
                        && r.tick == a.tick
                        && r.samples.len() == 1
                        && r.samples[0].tick == a.tick,
                    "unexpected change"
                );
            }
            return Ok(
                json!({"id":id,"field":field,"control":p.name,"steps":steps,"preview":preview,"a":actual[0],"b":actual[1]}),
            );
        }
        for (idx, (r, exp)) in actual.iter().zip([&a, &b]).enumerate() {
            if id == "HEP-06" && idx == 1 {
                // The spatial dial selects the mode, not the mass button.
                ensure!(r.params == [1., 2., 8.] && r.tick == a.tick && r.seed == a.seed);
                let v = &r.samples[0].readings;
                let w = 5f64.sqrt();
                ensure!(v[0].0 == "模频率" && (v[0].1 - w).abs() < 1e-12 && v[3].1 == -2.);
                let t = r.clock.0 * r.tick as f64 / r.clock.1 as f64;
                ensure!((v[1].1 - (-1f64 / 6.).exp() * (w * t).cos()).abs() < 1e-12);
                ensure!(v[2] == a.samples[0].readings[2]);
                continue;
            }
            ensure!(
                r.params == exp.params
                    && r.seed == exp.seed
                    && r.tick == exp.tick
                    && r.samples == exp.samples,
                "{id} archived conditions or samples"
            );
        }
        Ok(
            json!({"id":id,"control":p.name,"unit":p.unit,"preview":preview,"drag":changed,"a":actual[0],"b":actual[1]}),
        )
    }
}
fn main() -> Result<()> {
    let root = PathBuf::from("dist/controls");
    fs::create_dir_all(&root)?;
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|arg| arg == "contrast") {
        // Frozen scenarios from experiments/ and coverage.md. Distinct directories preserve raw evidence.
        for (label, field, steps) in [
            ("WAV-01", 0, 12),
            ("OPT-01", 0, 2),
            ("EM-01", 1, -1),
            ("QM-01", 0, 6),
            ("QO-01", 0, 10),
            ("QO-01-polar", 1, 6),
            ("REL-01", 0, -12),
            ("AST-01", 0, -2),
        ] {
            if args.len() > 1 && !args[1..].iter().any(|k| k == label) {
                continue;
            }
            let id = label.trim_end_matches("-polar");
            let path = root.join("contrast").join(label);
            fs::create_dir_all(&path)?;
            ensure!(!path.join("report.json").exists(), "existing {label}");
            let mut rig = Station {
                lab: Lab::new(path.clone(), false),
                now: 1_000_000,
            };
            rig.rest();
            let i = CATALOG.iter().position(|c| c.0 == id).unwrap();
            let data = rig
                .compare(i, id, &path, Some((field, steps)))
                .with_context(|| label)?;
            fs::write(path.join("report.json"), serde_json::to_vec_pretty(&data)?)?;
            println!("{label} {}", data["b"]["tick"]);
        }
        return Ok(());
    }
    let mut failed = vec![];
    for (i, &(id, _)) in CATALOG.iter().enumerate() {
        if !args.is_empty() && !args.iter().any(|s| s == id) {
            continue;
        }
        let path = root.join(id);
        ensure!(!path.join("report.json").exists(), "existing report {id}");
        fs::create_dir_all(&path)?;
        let mut rig = Station {
            lab: Lab::new(path.clone(), false),
            now: 1_000_000,
        };
        rig.rest();
        let res = if i == 0 {
            rig.gates()
        } else {
            rig.compare(i, id, &path, None)
        };
        match res {
            Ok(value) => fs::write(path.join("report.json"), serde_json::to_vec_pretty(&value)?)?,
            Err(e) => {
                eprintln!("{id} {e:#}");
                failed.push(id);
            }
        }
    }
    ensure!(failed.is_empty(), "{failed:?}");
    Ok(())
}
