//! Disk IO stays on one bounded worker. Publish the comparison index last.
use anyhow::{Result, ensure};
use model::{
    Run,
    lab::{CATALOG, Recipe},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, SyncSender, channel, sync_channel},
    thread,
};

pub enum Work {
    Capture(Box<Recipe>, Option<Box<Recipe>>),
    ReadLab(usize),
    Save(Option<Run>, Box<Run>),
    Restore,
    Delete(u64),
}
pub enum Reply {
    Captured,
    Recipe(Box<Recipe>, Option<Box<Recipe>>),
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

// DATA-04. B is the current run and A the optional comparison. The first
// snapshot retains the legacy filename. A revision distinguishes even two
// prediction edits with identical tick, sample count and prediction count.
type LabKey = [u64; 4];
const PAIR: &str = "comparison@1";
fn lab_file(dir: &Path, id: &str, [run, tick, count, revision]: LabKey) -> PathBuf {
    let stem = format!("{id}-{run}-{tick}-{count}");
    dir.join(if revision == 0 {
        format!("{stem}.json")
    } else {
        format!("{stem}-r{revision}.json")
    })
}
fn lab_text(path: &Path) -> Result<String> {
    ensure!(path.metadata()?.len() <= 2_000_000, "recipe size limit");
    Ok(fs::read_to_string(path)?)
}
fn snapshot(dir: &Path, r: &Recipe, data: &str) -> Result<LabKey> {
    let csv = r.csv();
    let matches = |path: &Path, text: &str| -> Result<bool> {
        Ok(path.try_exists()?
            && path.metadata()?.len() == text.len() as u64
            && fs::read(path)? == text.as_bytes())
    };
    let mut key = [r.run_id, r.tick, r.samples.len() as u64, 0];
    loop {
        let path = lab_file(dir, &r.experiment, key);
        let table = path.with_extension("csv");
        if !path.try_exists()? && !table.try_exists()? {
            // Never truncate another export. A failed write cannot publish a
            // new latest entry; a subsequent attempt skips an incomplete pair.
            fs::File::create_new(&table)?.write_all(csv.as_bytes())?;
            fs::File::create_new(&path)?.write_all(data.as_bytes())?;
            return Ok(key);
        }
        if matches(&path, data)? && matches(&table, &csv)? {
            return Ok(key);
        }
        key[3] = key[3]
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("revision overflow"))?;
    }
}
fn read_lab(dir: &Path, id: &str) -> Result<(Box<Recipe>, Option<Box<Recipe>>)> {
    let text = lab_text(&dir.join(format!("{id}.json")))?;
    let restore = |raw: &str| -> Result<Box<Recipe>> {
        let r = Recipe::restore(raw)?;
        ensure!(r.experiment == id, "wrong experiment");
        Ok(Box::new(r))
    };
    if !text.trim_start().starts_with('[') {
        return Ok((restore(&text)?, None));
    }
    ensure!(text.len() < 512, "bad comparison index");
    let (version, b, a): (String, LabKey, LabKey) = serde_json::from_str(&text)?;
    ensure!(version == PAIR, "unsupported comparison index");
    let load = |key: LabKey| -> Result<Box<Recipe>> {
        // The manifest contains only integer keys, never file paths.
        let recipe = restore(&lab_text(&lab_file(dir, id, key))?)?;
        ensure!(
            [recipe.run_id, recipe.tick, recipe.samples.len() as u64] == key[..3],
            "wrong snapshot"
        );
        Ok(recipe)
    };
    Ok((load(b)?, Some(load(a)?)))
}
fn capture_lab(dir: &Path, b: &Recipe, a: Option<&Recipe>) -> Result<()> {
    let id = CATALOG[b.index()?].0;
    let checked = |recipe: &Recipe| -> Result<String> {
        ensure!(recipe.experiment == id, "mixed experiments");
        let text = serde_json::to_string(recipe)?;
        ensure!(Recipe::restore(&text)? == *recipe, "snapshot mismatch");
        Ok(text)
    };
    let data = checked(b)?;
    let other = a.map(checked).transpose()?;
    let path = dir.join(format!("{id}.json"));
    if path.try_exists()? {
        // A pre-upgrade installation may only have the old latest file.
        // Preserve it before replacing it, and leave unreadable data alone.
        let (prior, comparison) = read_lab(dir, id)?;
        if comparison.is_none() {
            snapshot(dir, &prior, &serde_json::to_string(&prior)?)?;
        }
    }
    let current = snapshot(dir, b, &data)?;
    let latest = if let Some((recipe, raw)) = a.zip(other) {
        let reference = snapshot(dir, recipe, &raw)?;
        serde_json::to_string(&(PAIR, current, reference))?
    } else {
        data
    };
    publish(&path, &latest)
}

fn process(dir: &Path, job: Work) -> Result<Reply> {
    fs::create_dir_all(dir)?;
    let index = dir.join("recent.json");
    let read = || -> Result<(Option<Key>, Key)> {
        ensure!(index.metadata()?.len() < 512, "bad index");
        Ok(serde_json::from_slice(&fs::read(&index)?)?)
    };
    match job {
        Work::Capture(b, a) => {
            capture_lab(dir, &b, a.as_deref())?;
            Ok(Reply::Captured)
        }
        Work::ReadLab(i) => {
            let id = CATALOG
                .get(i)
                .ok_or_else(|| anyhow::anyhow!("unknown experiment"))?
                .0;
            let (b, a) = read_lab(dir, id)?;
            Ok(Reply::Recipe(b, a))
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

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::Source;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Result<Self> {
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            let path =
                std::env::temp_dir().join(format!("physics-lab-{}-{stamp}", std::process::id()));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn sample() -> Result<Recipe> {
        let mut a = Recipe::new(8, 11, Source::Headless).unwrap();
        a.tick = 12;
        a.measure()?;
        a.predictions.push((12, -1));
        Ok(a)
    }
    fn expect(dir: &Path, b: &Recipe, a: Option<&Recipe>) -> Result<()> {
        let Reply::Recipe(current, reference) = process(dir, Work::ReadLab(8))? else {
            panic!("missing recipe")
        };
        assert_eq!(current.as_ref(), b);
        assert_eq!(reference.as_deref(), a);
        Ok(())
    }

    #[test]
    fn legacy_single_then_pair_and_prediction_revision() -> Result<()> {
        let tmp = Temp::new()?;
        let dir = &tmp.0;
        let latest = dir.join("WAV-01.json");
        let a = sample()?;
        let old = serde_json::to_string(&a)?;
        fs::write(&latest, &old)?;
        expect(dir, &a, None)?;
        let mut b = a.branch(12, 12, 0, std::f64::consts::PI)?;
        b.tick = 12;
        b.measure()?;
        b.predictions.push((12, -1));
        let pair = |b: &Recipe| {
            process(
                dir,
                Work::Capture(Box::new(b.clone()), Some(Box::new(a.clone()))),
            )
        };
        assert!(matches!(pair(&b)?, Reply::Captured));
        expect(dir, &b, Some(&a))?;
        let original = serde_json::to_string(&b)?;
        b.predictions[0].1 = 1;
        pair(&b)?;
        expect(dir, &b, Some(&a))?;
        assert_eq!(fs::read_to_string(dir.join("WAV-01-11-12-1.json"))?, old);
        assert_eq!(
            fs::read_to_string(dir.join("WAV-01-12-12-1.json"))?,
            original
        );
        assert_eq!(fs::read_to_string(dir.join("WAV-01-12-12-1.csv"))?, b.csv());
        assert_eq!(
            fs::read_to_string(dir.join("WAV-01-12-12-1-r1.json"))?,
            serde_json::to_string(&b)?
        );
        process(dir, Work::Capture(Box::new(b.clone()), None))?;
        expect(dir, &b, None)?;
        assert_eq!(Recipe::restore(&fs::read_to_string(latest)?)?, b);
        Ok(())
    }

    #[test]
    fn rejects_invalid_pair_and_keeps_latest_on_write_failure() -> Result<()> {
        let tmp = Temp::new()?;
        let dir = &tmp.0;
        let a = sample()?;
        let b = a.branch(19, 12, 0, 1.)?;
        capture_lab(dir, &b, Some(&a))?;
        let other = Recipe::new(9, 23, Source::Headless).unwrap();
        assert!(capture_lab(dir, &b, Some(&other)).is_err());
        let mut bad = a.clone();
        bad.samples[0].readings[0].1 += 1.;
        assert!(capture_lab(dir, &b, Some(&bad)).is_err());
        fs::create_dir(dir.join("WAV-01.tmp"))?;
        assert!(capture_lab(dir, &a, None).is_err());
        expect(dir, &b, Some(&a))?;
        fs::write(dir.join("WAV-01-11-12-1.json"), serde_json::to_string(&b)?)?;
        assert!(process(dir, Work::ReadLab(8)).is_err());
        assert!(process(dir, Work::ReadLab(usize::MAX)).is_err());
        Ok(())
    }
}
