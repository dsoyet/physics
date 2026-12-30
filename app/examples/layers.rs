//! Synthetic controller actions, saved instrument records and retained Board
//! geometry. No GPU device, presentation, texture transfer or system capture.
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Vec3};
use model::lab::{CATALOG, Recipe};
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
    fn tap(&mut self, t: Target) -> Result<Option<usize>> {
        let h = self.aim(t)?;
        self.frame(h, 0);
        let pulse = self.frame(Hand { trigger: 1., ..h }, 0).pulse;
        self.frame(h, 0);
        Ok(pulse)
    }
    fn wait(&mut self, mut dt: i64) {
        while dt > 0 {
            let step = dt.min(100_000_000);
            self.frame(Hand::default(), step);
            dt -= step;
        }
    }
    fn action_label(&mut self, key: protocol::Panel) -> Result<String> {
        self.rest()
            .scene
            .board
            .context("board")?
            .tiles
            .iter()
            .find(|t| t.action == Some(key))
            .map(|t| t.text.clone())
            .context("no tile")
    }
    fn enter(&mut self, id: &str) -> Result<()> {
        let i = CATALOG
            .iter()
            .position(|c| c.0 == id)
            .context("unknown ID")?;
        self.tap(P(Domain(i / 8)))?;
        self.tap(P(Open(i)))?;
        Ok(())
    }
    fn measure(&mut self, dt: i64, n: usize) -> Result<()> {
        self.tap(P(Run))?;
        self.wait(dt);
        self.tap(P(Run))?;
        self.tap(P(Sample))?;
        ensure!(self.rest().scene.message.contains(&format!("已记录 #{n}")));
        Ok(())
    }
    fn capture(&mut self, path: &Path, id: &str, stage: &str) -> Result<Recipe> {
        let board = self.rest().scene.board.context("missing state")?;
        let lines = board
            .lines
            .iter()
            .map(|(a, b, c)| (a.to_array(), b.to_array(), *c))
            .collect::<Vec<_>>();
        let points = board
            .beads
            .iter()
            .map(|(a, r, c)| (a.to_array(), *r, *c))
            .collect::<Vec<_>>();
        let labels = board
            .tiles
            .iter()
            .filter(|t| t.action.is_none() && t.at.y < -0.57 && t.at.y > -0.61)
            .map(|t| t.text.clone())
            .collect::<Vec<_>>();
        let detail = board.detail;
        let speed = self.action_label(Slow)?;
        self.tap(P(Save))?;
        let at = Instant::now();
        while self.rest().scene.message != "已保存配方与模拟读数" {
            ensure!(at.elapsed() < Duration::from_secs(5), "save");
            std::thread::sleep(Duration::from_millis(3));
        }
        let dir = path.join("runs");
        let key: Value = serde_json::from_slice(&fs::read(dir.join(format!("{id}.json")))?)?;
        let r = if key.is_array() {
            ensure!(key[0] == "comparison@1");
            let [run, tick, count, revision]: [u64; 4] = serde_json::from_value(key[1].clone())?;
            let suffix = if revision == 0 {
                "".into()
            } else {
                format!("-r{revision}")
            };
            let file = dir.join(format!("{id}-{run}-{tick}-{count}{suffix}.json"));
            Recipe::restore(&fs::read_to_string(file)?)?
        } else {
            Recipe::restore(&key.to_string())?
        };
        ensure!(r.experiment == id && r.samples.last().is_some_and(|s| s.tick == r.tick));
        fs::write(
            path.join(format!("{stage}.json")),
            serde_json::to_vec(
                &json!({"run":r,"lines":lines,"points":points,"labels":labels,"detail":detail,"speed":speed}),
            )?,
        )?;
        Ok(r)
    }
    fn quantum(&mut self, path: &Path) -> Result<()> {
        let id = "QM-01";
        self.enter(id)?;
        self.measure(3_750_000_000, 1)?;
        let base = self.capture(path, id, "off")?;
        self.tap(P(Parameter(3)))?;
        self.tap(P(Change(1)))?;
        let on = self.capture(path, id, "on")?;
        ensure!(
            base.run_id == on.run_id
                && base.tick == 6144
                && base.samples == on.samples
                && on.params[3] == 1.
        );
        self.tap(P(Change(-1)))?;
        ensure!(self.capture(path, id, "off-again")? == base);
        self.tap(P(Menu))?;
        ensure!(self.action_label(Haptics)?.contains('关'));
        self.tap(P(Haptics))?;
        ensure!(self.action_label(Haptics)?.contains('开'));
        self.tap(P(Theme))?;
        ensure!(self.action_label(Theme)?.contains('开'));
        self.tap(P(Quality(0)))?;
        self.tap(P(Quality(1)))?;
        self.tap(P(Quality(2)))?;
        self.tap(P(Quality(4)))?;
        self.tap(P(Quality(0)))?;
        self.enter(id)?;
        let active = self.tap(P(Palette))?;
        self.tap(P(Motion))?;
        ensure!(self.capture(path, id, "adapted")? == base);
        self.tap(P(Menu))?;
        self.tap(P(Haptics))?;
        ensure!(self.action_label(Haptics)?.contains('关'));
        self.tap(P(Theme))?;
        ensure!(self.action_label(Theme)?.contains('关'));
        self.tap(P(Quality(0)))?;
        self.tap(P(Quality(6)))?;
        self.enter(id)?;
        let disabled = self.tap(P(Palette))?;
        self.tap(P(Motion))?;
        ensure!(self.capture(path, id, "restored")? == base);
        ensure!(active == Some(1) && disabled.is_none());
        fs::write(
            path.join("haptic.json"),
            serde_json::to_vec(&json!({"on":active,"off":disabled}))?,
        )?;
        Ok(())
    }
    fn binary(&mut self, path: &Path) -> Result<()> {
        let id = "AST-01";
        self.enter(id)?;
        self.measure(2_500_000_000, 1)?;
        let original = self.capture(path, id, "hidden")?;
        self.tap(P(Parameter(2)))?;
        self.tap(P(Change(1)))?;
        self.measure(2_500_000_000, 1)?;
        let first = self.capture(path, id, "orbit-a")?;
        ensure!(first.parent == Some((original.run_id, original.tick)) && first.params[2] == 1.);
        self.measure(625_000_000, 2)?;
        let second = self.capture(path, id, "orbit-b")?;
        ensure!(first.run_id == second.run_id && second.samples.first() == first.samples.first());
        Ok(())
    }
}

fn main() -> Result<()> {
    let root = Path::new("dist/fork-layers");
    fs::create_dir_all(root)?;
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    for id in ["QM-01", "AST-01"] {
        if !args.is_empty() && !args.iter().any(|k| k == id) {
            continue;
        }
        let path = root.join(id);
        fs::create_dir(&path)?;
        let mut station = Station {
            lab: Lab::new(path.clone(), false),
            now: 1_000_000,
        };
        station.rest();
        station.tap(P(Menu))?;
        if id == "AST-01" {
            station.binary(&path)?
        } else {
            station.quantum(&path)?
        }
        println!("{id} retained geometry and sample archive");
    }
    Ok(())
}
