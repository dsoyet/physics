//! Disk IO stays on one bounded worker. Publish the comparison index last.
use anyhow::{Result, ensure};
use model::Run;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, SyncSender, channel, sync_channel},
    thread,
};

pub enum Work {
    Capture(Box<model::lab::Recipe>),
    ReadLab(usize),
    Save(Option<Run>, Box<Run>),
    Restore,
    Delete(u64),
}
pub enum Reply {
    Captured,
    Recipe(Box<model::lab::Recipe>),
    Saved,
    Loaded(Option<Run>, Box<Run>),
    Deleted,
}

pub struct Archive {
    tx: Option<SyncSender<Work>>,
    pub rx: Receiver<Result<Reply>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Archive {
    pub fn new(dir: PathBuf) -> Self {
        let (tx, jobs) = sync_channel(4);
        let (responses, rx) = channel();
        let worker = thread::spawn(move || {
            for job in jobs {
                if responses.send(process(&dir, job)).is_err() {
                    break;
                }
            }
        });
        Self {
            tx: Some(tx),
            rx,
            worker: Some(worker),
        }
    }
    pub fn submit(&self, work: Work) -> bool {
        self.tx.as_ref().unwrap().try_send(work).is_ok()
    }
}
impl Drop for Archive {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

// Include the recording boundary so later saves cannot alter an earlier export.
type Key = [u64; 3];
fn key(run: &Run) -> Key {
    let s = run.track(None).now;
    [s.run_id, s.tick, s.revision]
}
fn file(dir: &Path, [id, t, r]: Key) -> PathBuf {
    dir.join(format!("{id}-{t}-{r}.json"))
}
fn publish(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)?;
    Ok(())
}
fn process(dir: &Path, job: Work) -> Result<Reply> {
    fs::create_dir_all(dir)?;
    let index = dir.join("recent.json");
    let read = || -> Result<(Option<Key>, Key)> {
        ensure!(index.metadata()?.len() < 512, "bad index");
        Ok(serde_json::from_slice(&fs::read(&index)?)?)
    };
    match job {
        Work::Capture(r) => {
            let id = model::lab::CATALOG[r.index()?].0;
            let path = dir.join(format!(
                "{id}-{}-{}-{}.json",
                r.run_id,
                r.tick,
                r.samples.len()
            ));
            publish(&path.with_extension("csv"), &r.csv())?;
            let data = serde_json::to_string(&r)?;
            publish(&path, &data)?;
            publish(&dir.join(format!("{id}.json")), &data)?;
            Ok(Reply::Captured)
        }
        Work::ReadLab(i) => {
            let id = model::lab::CATALOG[i].0;
            let path = dir.join(format!("{id}.json"));
            ensure!(path.metadata()?.len() <= 2_000_000);
            let r = model::lab::Recipe::restore(&fs::read_to_string(path)?)?;
            ensure!(r.experiment == id);
            Ok(Reply::Recipe(Box::new(r)))
        }
        Work::Save(a, b) => {
            for run in a.iter().chain([b.as_ref()]) {
                let path = file(dir, key(run));
                publish(&path.with_extension("csv"), &run.csv())?;
                publish(&path, &run.json()?)?;
            }
            publish(
                &index,
                &serde_json::to_string(&(a.as_ref().map(key), key(&b)))?,
            )?;
            Ok(Reply::Saved)
        }
        Work::Restore => {
            let (a, b) = read()?;
            let load = |k| -> Result<Run> {
                let path = file(dir, k);
                ensure!(
                    path.metadata()?.len() <= model::MAX_BYTES as u64,
                    "record size limit"
                );
                let r = Run::restore(&fs::read_to_string(path)?)?;
                ensure!(key(&r) == k, "wrong run");
                Ok(r)
            };
            Ok(Reply::Loaded(a.map(load).transpose()?, Box::new(load(b)?)))
        }
        Work::Delete(id) => {
            if index.exists() {
                let (a, b) = read()?;
                if b[0] == id {
                    if let Some(a) = a.filter(|k| k[0] != id) {
                        publish(&index, &serde_json::to_string(&(None::<Key>, a))?)?;
                    } else {
                        fs::remove_file(index)?;
                    }
                } else if a.is_some_and(|k| k[0] == id) {
                    publish(&index, &serde_json::to_string(&(None::<Key>, b))?)?;
                }
            }
            for entry in fs::read_dir(dir)? {
                let path = entry?.path();
                if path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.starts_with(&format!("{id}-")))
                    && matches!(
                        path.extension().and_then(|s| s.to_str()),
                        Some("json" | "csv")
                    )
                {
                    fs::remove_file(path)?;
                }
            }
            Ok(Reply::Deleted)
        }
    }
}
