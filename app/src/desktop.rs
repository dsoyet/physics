//! Read-only desktop observer. A private Lab shares the actual gallery and
//! M01 view paths. Seeking never appends samples or mutates the source archive.
use super::*;
use anyhow::{Result, ensure};
use model::lab::{CATALOG, Recipe};
use protocol::Panel;
use serde_json::{Value, json};
use std::fs;

pub struct Observer {
    lab: Lab,
    end: u64,
}
impl Observer {
    pub fn open(source: &str) -> Result<Self> {
        let mut lab = Lab::new(PathBuf::from("dist/observer"), false);
        let index = CATALOG.iter().position(|v| v.0 == source);
        let mut original = None;
        if index.is_none() {
            let path = std::path::Path::new(source);
            ensure!(path.is_file() && path.metadata()?.len() <= model::MAX_BYTES as u64);
            original = Some(fs::read_to_string(path)?);
        }
        let end;
        if index == Some(0)
            || original
                .as_ref()
                .is_some_and(|s| serde_json::from_str::<Value>(s).is_ok_and(|v| v["schema"] == 1))
        {
            lab.panel(Panel::Open(0));
            let run = if let Some(s) = original {
                Run::restore(&s)?
            } else {
                let mut r = Run::new(1, Params::default(), Source::Headless)?;
                r.apply(Action::Gate)?;
                r.advance(7200);
                r
            };
            let track = run.track(None);
            end = track.now.tick;
            lab.exp.params = track.params;
            lab.exp.b = Some(run);
        } else {
            let recipe = if let Some(s) = original {
                Recipe::restore(&s)?
            } else {
                let mut r = Recipe::new(index.unwrap(), 1, Source::Headless)
                    .ok_or_else(|| anyhow::anyhow!("experiment unavailable"))?;
                r.tick = r.clock.1;
                r
            };
            end = recipe.tick;
            let i = recipe.index()?;
            lab.gallery.loaded(recipe);
            lab.panel(Panel::Open(i));
            ensure!(i == lab.gallery.index);
        }
        Ok(Self { lab, end })
    }
    pub fn seek(&mut self, tick: u64) -> Result<(Scene<'_>, Mat4, Value)> {
        ensure!(tick <= self.end, "seek beyond recording");
        let lab = &mut self.lab;
        let i = lab.gallery.index;
        let mut data = json!({"id":CATALOG[i].0,"title":CATALOG[i].1,"tick":tick,"end":self.end});
        if i == 0 {
            lab.exp.cursor = Some(tick);
            let track = lab.exp.track();
            let s = track.now;
            data["run_id"] = json!(s.run_id);
            data["time"] = json!(tick as f64 / HZ as f64);
            data["unit"] = json!("s");
            data["readings"] = json!([
                ("摆角", s.theta, "rad"),
                ("角速度", s.omega, "rad/s"),
                ("机械能", s.energy_j, "J"),
                ("过门", s.count, "1")
            ]);
        } else {
            lab.gallery.cursor = Some(tick);
            ensure!(lab.gallery.refresh(), "frame unavailable");
            let r = &lab.gallery.runs[&i];
            let spec = model::lab::lookup(i).unwrap().0;
            data["run_id"] = json!(r.run_id);
            data["time"] = json!(spec.time(tick));
            data["unit"] = json!(r.clock.2);
            data["readings"] = json!(lab.gallery.frame.readings);
            data["note"] = json!(lab.gallery.frame.note);
        }
        lab.rebuild();
        Ok((lab.scene(), lab.placement.matrix(), data))
    }
}
#[test]
fn desktop_probe() {
    let mut r = Recipe::new(39, 11, Source::Headless).unwrap();
    r.tick = 600;
    r.measure().unwrap();
    let mut observer = Observer::open("THM-08").unwrap();
    let (_, _, first) = observer.seek(600).unwrap();
    assert_eq!(first["readings"], json!(r.samples[0].readings));
    observer.seek(20).unwrap();
    assert_eq!(observer.seek(600).unwrap().2, first);
}
