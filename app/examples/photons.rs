//! Follow-up input evidence for WAV/OPT/QM/QO-02..08.
//! The task controls records establish on-apparatus picking and tracking
//! cancellation. Here the *remaining* contrasts use actual controls to reach
//! settings from the independent task interference cases. No Lab mutation.
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Vec3};
use model::lab::{CATALOG, Recipe, lookup};
use physics::{Lab, Output};
use protocol::{
    Hand, Input,
    Panel::{self, *},
    Target::PanelAction,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

// Zero-based rows from the frozen instrument series and their required ticks.
// Adjacent settings differ in exactly one control.
fn plan(id: &str) -> Option<(&'static [usize], &'static [u64])> {
    Some(match id {
        "WAV-02" => (&[0, 1], &[300, 900]),
        "WAV-03" => (&[1, 2, 0, 3], &[120]),
        "WAV-04" => (&[0, 1], &[0, 35]),
        "WAV-05" => (&[0, 1], &[50]),
        "WAV-06" => (&[0, 3], &[0, 60, 120, 240]),
        "WAV-07" => (&[0, 1], &[300, 600]),
        "WAV-08" => (&[1, 2, 0, 3, 4], &[50]),
        "OPT-02" => (&[0, 2, 1], &[50]),
        "OPT-03" => (&[2, 0], &[50]),
        "OPT-04" => (&[1, 0, 2], &[50]),
        "OPT-05" => (&[0, 5, 6, 1], &[50]),
        "OPT-06" => (&[1, 0, 3, 4, 5], &[50]),
        "OPT-07" => (&[1, 3], &[50]),
        "OPT-08" => (&[0, 1, 3, 2], &[50]),
        "QM-02" => (&[0, 1], &[0, 300, 600]),
        "QM-03" => (&[1, 0, 2], &[0, 60, 120]),
        "QM-04" => (&[0, 1], &[1200]),
        "QM-05" => (&[0, 2], &[0, 300, 600]),
        "QM-06" => (&[0, 1, 3, 2], &[1200]),
        "QM-07" => (&[0, 2], &[16384]),
        "QM-08" => (&[1, 0, 2], &[1200]),
        "QO-02" => (&[5, 0, 1, 2, 6], &[16384]),
        "QO-03" => (&[0, 1, 4, 3], &[16384]),
        "QO-04" => (&[0, 1], &[65536]),
        "QO-05" => (&[0, 6, 7], &[16384]),
        "QO-06" => (&[0, 1, 3, 2], &[16384]),
        "QO-07" => (&[1, 2, 0, 5], &[16384]),
        "QO-08" => (&[2, 5, 4, 3, 0, 1], &[16384]),
        _ => return None,
    })
}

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
    fn aim(&mut self, p: Panel) -> Result<Hand> {
        let out = self.rest();
        ensure!(
            out.scene
                .board
                .is_some_and(|b| b.tiles.iter().any(|a| a.action == Some(p))),
            "missing {p:?}"
        );
        let c = view::center(&out.scene, PanelAction(p));
        let offset = if p == Handle(0)
            && out
                .scene
                .board
                .unwrap()
                .tiles
                .iter()
                .any(|t| t.text.starts_with("对角态权重"))
        {
            0.33
        } else {
            0.
        };
        let v = Vec3::new(offset, 0., 1.);
        Ok(Hand {
            aim: Some((
                out.bench.transform_point3(c + v),
                out.bench.transform_vector3(-v).normalize(),
            )),
            ..Default::default()
        })
    }
    fn tap(&mut self, p: Panel) -> Result<()> {
        let h = self.aim(p)?;
        self.frame(h, 0);
        self.frame(Hand { trigger: 1., ..h }, 0);
        self.frame(h, 0);
        Ok(())
    }
    fn adjust(&mut self, index: usize, prev: &[f64], desired: &[f64]) -> Result<Value> {
        let fields = prev
            .iter()
            .zip(desired)
            .enumerate()
            .filter(|(_, (a, b))| (*a - *b).abs() > 1e-10)
            .map(|(j, _)| j)
            .collect::<Vec<_>>();
        if fields.is_empty() {
            return Ok(json!(null));
        }
        let [j] = fields[..] else {
            anyhow::bail!("mixed intervention {fields:?}")
        };
        let (s, _) = lookup(index).context("experiment")?;
        let p = &s.params[j];
        let steps = ((desired[j] - prev[j]) / p.step).round() as i32;
        ensure!(
            (prev[j] + steps as f64 * p.step - desired[j]).abs() < 1e-10 && steps.abs() <= 32,
            "unreachable control"
        );
        let mode = if self
            .rest()
            .scene
            .board
            .unwrap()
            .tiles
            .iter()
            .any(|t| t.action == Some(Handle(j)))
        {
            let start = self.aim(Handle(j))?;
            let shift = self
                .rest()
                .bench
                .transform_vector3(Vec3::X * steps as f32 * 0.05);
            let (a, d) = start.aim.context("ray")?;
            let end = Hand {
                aim: Some((a + shift, d)),
                ..start
            };
            self.frame(start, 0);
            self.frame(
                Hand {
                    trigger: 1.,
                    ..start
                },
                0,
            );
            let msg = self.frame(Hand { trigger: 1., ..end }, 0).scene.message;
            ensure!(
                msg.contains(p.name) && msg.contains("松开采用"),
                "{} drag {msg}",
                p.name
            );
            self.frame(end, 0);
            "drag"
        } else {
            self.tap(Parameter(j))?;
            for _ in 0..steps.abs() {
                self.tap(Change(steps.signum()))?;
            }
            "panel"
        };
        Ok(json!({"field":j,"steps":steps,"control":p.name,"unit":p.unit,"input":mode}))
    }
    fn capture(&mut self, clock: u64, ticks: &[u64]) -> Result<()> {
        let mut prior = 0;
        for (i, &tick) in ticks.iter().enumerate() {
            if tick > prior {
                self.tap(Run)?;
                let mut ns = ((tick - prior) * 10_000_000_000).div_ceil(clock) as i64;
                while ns > 0 {
                    let dt = ns.min(100_000_000);
                    self.frame(Hand::default(), dt);
                    ns -= dt;
                }
                if tick < clock {
                    self.tap(Run)?;
                }
            }
            self.tap(Sample)?;
            let msg = self.rest().scene.message;
            ensure!(
                msg.contains(&format!("已记录 #{} ·", i + 1)),
                "sample {msg}"
            );
            prior = tick;
        }
        self.tap(Save)?;
        let start = Instant::now();
        while self.rest().scene.message != "已保存配方与模拟读数" {
            ensure!(
                start.elapsed() < Duration::from_secs(5),
                "save timeout: {}",
                self.rest().scene.message
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
    fn visit(
        &mut self,
        id: &str,
        index: usize,
        cases: &[usize],
        ticks: &[u64],
        path: &Path,
    ) -> Result<Vec<Value>> {
        let source: Value =
            serde_json::from_slice(&fs::read(format!("dist/interference/{id}.json"))?)?;
        let case = |n: usize| -> Result<Recipe> {
            Ok(serde_json::from_value(source[n]["recipe"].clone())?)
        };
        self.rest();
        for p in [Menu, Domain(index / 8), Open(index)] {
            self.tap(p)?;
        }
        let mut prev = case(0)?.params;
        let mut out = vec![];
        for &n in cases {
            let target = case(n)?;
            let action = self
                .adjust(index, &prev, &target.params)
                .with_context(|| format!("{id} row {n}"))?;
            self.capture(target.clock.1, ticks)?;
            let dir = path.join("runs");
            let entry: Value = serde_json::from_slice(&fs::read(dir.join(format!("{id}.json")))?)?;
            let key = if entry.is_array() {
                entry[1][0].clone()
            } else {
                entry["run_id"].clone()
            };
            let file = format!("{id}-{key}-{}-{}", ticks.last().unwrap(), ticks.len());
            let r: Recipe = serde_json::from_slice(&fs::read(dir.join(format!("{file}.json")))?)?;
            ensure!(
                r.experiment == id
                    && r.model == target.model
                    && r.seed == target.seed
                    && r.clock == target.clock
                    && r.units == target.units
                    && r.params.len() == target.params.len()
                    && r.params
                        .iter()
                        .zip(&target.params)
                        .all(|(a, b)| (a - b).abs() < 1e-10),
                "{id} settings {:?} vs {:?}",
                r.params,
                target.params
            );
            ensure!(
                r.samples.iter().map(|s| s.tick).eq(ticks.iter().copied())
                    && fs::read_to_string(dir.join(format!("{file}.csv")))? == r.csv(),
                "export mismatch"
            );
            out.push(json!({"index":n,"reference":target.run_id,"action":action,"file":file}));
            prev = r.params;
        }
        Ok(out)
    }
}
fn main() -> Result<()> {
    let root = Path::new("dist/fork-photons");
    fs::create_dir_all(root)?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    ensure!(args.iter().all(|a| plan(a).is_some()), "unknown ID");
    let mut failed = vec![];
    for (i, &(id, _)) in CATALOG.iter().enumerate() {
        let Some((cases, ticks)) = plan(id) else {
            continue;
        };
        if !args.is_empty() && !args.iter().any(|s| s == id) {
            continue;
        }
        let path = root.join(id);
        if path.join("visits.json").exists() {
            continue;
        }
        fs::create_dir_all(&path)?;
        let mut rig = Station {
            lab: Lab::new(path.clone(), false),
            now: 1_000_000,
        };
        match rig.visit(id, i, cases, ticks, &path) {
            Ok(v) => {
                fs::write(path.join("visits.json"), serde_json::to_vec_pretty(&v)?)?;
                println!("{id} {} conditions", v.len());
            }
            Err(e) => {
                eprintln!("{id} {e:#}");
                failed.push(id);
            }
        }
    }
    ensure!(failed.is_empty(), "incomplete: {failed:?}");
    Ok(())
}
