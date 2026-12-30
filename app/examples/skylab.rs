//! Missing controls only, after task controls. The rendered UI is driven
//! through Lab::frame, never through model setters. Measured values come
//! from the saved JSON after validation against the archived CSV.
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
    path::Path,
    time::{Duration, Instant},
};

struct Station {
    lab: Lab,
    now: i64,
}
impl Station {
    fn frame(&mut self, h: Hand, dt: i64) -> Output<'_> {
        self.now += dt;
        self.lab.frame(Input {
            focused: true,
            head: Mat4::IDENTITY,
            time_ns: self.now,
            hands: [Hand::default(), h],
            ..Default::default()
        })
    }
    fn tap(&mut self, t: Target) -> Result<()> {
        let out = self.frame(Hand::default(), 0);
        if let P(k) = t {
            ensure!(
                out.scene
                    .board
                    .is_some_and(|b| b.tiles.iter().any(|t| t.action == Some(k))),
                "missing {t:?}"
            );
        }
        let target = view::center(&out.scene, t);
        let h = Hand {
            aim: Some((out.bench.transform_point3(target + Vec3::Z), Vec3::NEG_Z)),
            ..Default::default()
        };
        self.frame(h, 0);
        self.frame(Hand { trigger: 1., ..h }, 0);
        self.frame(h, 0);
        Ok(())
    }
    fn capture(&mut self, id: &str, steps: &[i32], tick: u64, path: &Path) -> Result<Value> {
        let i = CATALOG
            .iter()
            .position(|e| e.0 == id)
            .context("unknown lab")?;
        self.tap(P(Menu))?;
        self.tap(P(Domain(i / 8)))?;
        self.tap(P(Open(i)))?;
        let (spec, _) = lookup(i).context("missing spec")?;
        ensure!(tick <= spec.ticks() && steps.len() <= spec.params.len());
        let mut commands = 0;
        for (j, &step) in steps.iter().enumerate() {
            if step != 0 {
                ensure!(step.unsigned_abs() <= 24);
                self.tap(P(Parameter(j)))?;
                for _ in 0..step.unsigned_abs() {
                    self.tap(P(Change(step.signum())))?;
                }
                commands += step.unsigned_abs();
            }
        }
        if tick > 0 {
            self.tap(P(Run))?;
            let mut dt = (tick * 10_000_000_000).div_ceil(spec.ticks()) as i64;
            while dt > 0 {
                let step = dt.min(100_000_000);
                self.frame(Hand::default(), step);
                dt -= step;
            }
            if tick < spec.ticks() {
                self.tap(P(Run))?;
            }
        }
        self.tap(P(Sample))?;
        let s = self.frame(Hand::default(), 0).scene;
        ensure!(s.message.contains("已记录 #1"), "sampling {}", s.message);
        let b = s.board.context("no board")?;
        // The two overlaid sectors should be visible at the same anchor.
        let sectors: Vec<_> = b
            .lines
            .iter()
            .filter(|(_, _, c)| *c == model::lab::MINT || *c == model::lab::GOLD)
            .map(|(p, q, c)| (p.to_array(), q.to_array(), *c))
            .collect();
        let sector_data = if id == "AST-04" {
            json!(sectors)
        } else {
            Value::Null
        };
        self.tap(P(Save))?;
        let start = Instant::now();
        while self.frame(Hand::default(), 0).scene.message != "已保存配方与模拟读数" {
            ensure!(start.elapsed() < Duration::from_secs(4), "save timeout");
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut archive = None;
        for item in fs::read_dir(path.join("runs"))? {
            let f = item?.path();
            if f.extension().is_some_and(|ext| ext == "json")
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
                    archive.is_none()
                        && r.tick == tick
                        && r.experiment == id
                        && r.samples.len() == 1
                );
                ensure!(fs::read_to_string(f.with_extension("csv"))? == r.csv());
                for (j, p) in spec.params.iter().enumerate() {
                    let target = p.default + *steps.get(j).unwrap_or(&0) as f64 * p.step;
                    ensure!(
                        (r.params[j] - target).abs() <= p.step * 1e-10,
                        "{id} {} {}",
                        p.name,
                        r.params[j]
                    );
                }
                archive = Some(r);
            }
        }
        Ok(
            json!({"steps":steps,"changes":commands,"sectors":sector_data,"run":archive.context("no exported run")?}),
        )
    }
}

fn main() -> Result<()> {
    let rows: Vec<(String, String, Vec<i32>, u64)> =
        serde_json::from_reader(std::io::stdin().lock())?;
    let root = Path::new("dist/fork-skylab");
    let mut failed = 0;
    for (id, label, steps, tick) in rows {
        ensure!(!label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric()));
        ensure!(CATALOG.iter().any(|k| k.0 == id));
        let path = root.join(&id).join(&label);
        fs::create_dir_all(&path)?;
        let report = path.join("capture.json");
        ensure!(!report.exists(), "existing {}", report.display());
        let mut rig = Station {
            lab: Lab::new(path.clone(), false),
            now: 1_000_000,
        };
        match rig.capture(&id, &steps, tick, &path) {
            Ok(data) => fs::write(report, serde_json::to_vec(&data)?)?,
            Err(err) => {
                failed += 1;
                eprintln!("{id} {label} {err}");
            }
        }
    }
    ensure!(failed == 0, "{failed} failed captures");
    Ok(())
}
