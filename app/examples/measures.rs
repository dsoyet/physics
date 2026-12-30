//! Complete previously missing instrument interactions without repeating the
//! tag-by-tag controller grab/cancel tests. Input and output are local only.
//! Run via tools/measures.py. Use real trigger hit tests and saved recipes.
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Vec3};
use model::lab::{CATALOG, Recipe, lookup};
use physics::{Lab, Output};
use protocol::{
    Hand, Input,
    Panel::*,
    Target::{self, PanelAction as P},
};
use serde_json::Value;
use std::{
    fs,
    path::Path,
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
    fn take(&mut self, id: &str, path: &Path, req: &Value) -> Result<()> {
        let i = CATALOG
            .iter()
            .position(|t| t.0 == id)
            .context("experiment")?;
        let (s, _) = lookup(i).unwrap();
        let values: Vec<f64> = serde_json::from_value(req["params"].clone())?;
        ensure!(s.params.len() == values.len());
        self.tap(P(Menu))?;
        self.tap(P(Domain(i / 8)))?;
        self.tap(P(Open(i)))?;
        for (j, (val, param)) in values.iter().zip(&s.params).enumerate() {
            let diff = (val - param.default) / param.step;
            ensure!(
                (diff.round() - diff).abs() < 1e-8 && diff.abs() <= 60.,
                "control {j}"
            );
            if diff.abs() > 0.5 {
                self.tap(P(Parameter(j)))?;
                for _ in 0..(diff.abs().round() as usize) {
                    self.tap(P(Change(diff.signum() as i32)))?;
                }
            }
        }
        let slow = req["slow"].as_bool().unwrap_or(false);
        if slow {
            self.tap(P(Slow))?;
        }
        let ticks: Vec<u64> = serde_json::from_value(req["ticks"].clone())?;
        let mut before = 0;
        for (j, &tick) in ticks.iter().enumerate() {
            ensure!(tick <= s.ticks() && (j == 0 || tick > before));
            if tick > before {
                self.tap(P(Run))?;
                self.wait(
                    ((tick - before) * if slow { 40_000_000_000 } else { 10_000_000_000 })
                        .div_ceil(s.ticks()) as i64,
                );
                if tick < s.ticks() {
                    self.tap(P(Run))?;
                }
            }
            self.tap(P(Sample))?;
            let scene = self.rest().scene;
            ensure!(
                scene.message.contains(&format!("已记录 #{}", j + 1)),
                "sampling {}",
                scene.message
            );
            if id == "EM-02" && (values[0] - 0.4).abs() < 1e-8 {
                // Keep the failed A/B presentation as a separate observation.
                let has_message = |scene: protocol::Scene| {
                    scene
                        .board
                        .unwrap()
                        .tiles
                        .iter()
                        .any(|t| t.text.contains("奇点"))
                };
                let paired = has_message(scene);
                self.tap(P(Compare))?;
                let normal = has_message(self.rest().scene);
                fs::write(
                    path.join("warning.json"),
                    serde_json::to_vec(&serde_json::json!({"paired":paired,"normal":normal}))?,
                )?;
                ensure!(normal, "singularity warning");
            }
            before = tick;
        }
        self.tap(P(Save))?;
        let start = Instant::now();
        while self.rest().scene.message != "已保存配方与模拟读数" {
            ensure!(start.elapsed() < Duration::from_secs(4), "save timeout");
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut selected = 0;
        for f in fs::read_dir(path.join("runs"))? {
            let f = f?.path();
            if f.extension().is_some_and(|e| e == "json")
                && f.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(&format!("{id}-"))
            {
                let r = Recipe::restore(&fs::read_to_string(&f)?)?;
                if r.samples.is_empty() {
                    continue;
                }
                ensure!(
                    r.experiment == id
                        && r.params.len() == values.len()
                        && r.params
                            .iter()
                            .zip(&values)
                            .all(|(x, y)| (x - y).abs() < 1e-12)
                        && r.samples.iter().map(|s| s.tick).eq(ticks.iter().copied())
                        && r.csv() == fs::read_to_string(f.with_extension("csv"))?,
                    "wrong sample or control"
                );
                fs::write(path.join("selection.json"), serde_json::to_vec(&r)?)?;
                selected += 1;
            }
        }
        ensure!(selected == 1);
        Ok(())
    }
}

fn main() -> Result<()> {
    let root = Path::new("dist/fork-measures");
    ensure!(root.is_dir());
    let jobs: Vec<Value> = serde_json::from_reader(std::io::stdin())?;
    let mut failed = false;
    for req in jobs {
        let id = req["experiment"].as_str().context("id")?;
        let key = req["label"].as_str().context("label")?;
        ensure!(
            [id, key]
                .iter()
                .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        );
        let path = root.join(id).join(key);
        ensure!(!path.join("selection.json").exists());
        fs::create_dir_all(&path)?;
        let mut rig = Station {
            lab: Lab::new(path.clone(), false),
            now: 1_000_000,
        };
        rig.rest();
        if let Err(e) = rig.take(id, &path, &req) {
            failed = true;
            eprintln!("{id} {key} {e}");
        }
    }
    ensure!(!failed, "incomplete captures");
    Ok(())
}
