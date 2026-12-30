//! Validate an immutable app record and apply ONE explicit desktop operation.
//! stdin and stdout are JSON. The host journal handles identity, persistence
//! and revisions. Native records stay usable in the app and desktop observer.
use anyhow::{Context, Result, bail, ensure};
use model::{Run, lab::Recipe};
use protocol::{Action, HZ, Source};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{Read, stdin};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "op")]
enum Operation {
    Read,
    Sample {
        tick: u64,
    },
    Predict {
        value: i8,
    },
    Branch {
        id: u64,
        at: u64,
        field: usize,
        value: f64,
        unit: String,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    record: Value,
    action: Operation,
}

fn execute(q: Request) -> Result<Value> {
    let raw = q.record.to_string();
    let (record, csv, tick) = if q.record["experiment"] == "MEC-01" {
        let mut r = Run::restore(&raw)?;
        match q.action {
            Operation::Read => (),
            Operation::Sample { tick } => {
                let before = r.track(None).now.tick;
                ensure!(
                    tick > before && tick <= model::MAX_TICKS,
                    "tick outside pendulum interval"
                );
                if r.paused() {
                    r.apply(Action::Resume)?;
                }
                if !r.track(None).gate {
                    r.apply(Action::Gate)?;
                }
                r.advance(tick - before);
                if !r.paused() {
                    r.apply(Action::Pause)?;
                }
                ensure!(r.track(None).now.tick == tick);
            }
            Operation::Branch {
                id,
                at,
                field,
                value,
                unit,
            } => {
                // M01 branches start at the original release, not midway.
                ensure!(at == 0, "M01 only branches at release");
                let mut p = r.track(None).params;
                match (field, unit.as_str()) {
                    (0, "m") => p.length_m = value,
                    (1, "rad") => p.angle_rad = value,
                    (2, "m/s²") => p.gravity_m_s2 = value,
                    _ => bail!("pendulum parameter or unit unknown"),
                }
                ensure!(p != r.track(None).params && p.valid());
                r = r.branch(id, p, Source::Headless)?;
            }
            Operation::Predict { .. } => bail!("M01 predictions belong to the lesson"),
        }
        let t = r.track(None);
        ensure!(HZ == 240);
        (
            serde_json::from_str::<Value>(&r.json()?)?,
            r.csv(),
            t.now.tick,
        )
    } else {
        let mut r = Recipe::restore(&raw)?;
        match q.action {
            Operation::Read => (),
            Operation::Sample { tick } => {
                ensure!(
                    tick >= r.tick && tick <= r.clock.1,
                    "review cursor is read-only"
                );
                r.tick = tick;
                r.measure()?;
            }
            Operation::Predict { value } => {
                ensure!((-1..=1).contains(&value) && r.predictions.len() < 128);
                r.predictions.push((r.tick, value));
            }
            Operation::Branch {
                id,
                at,
                field,
                value,
                unit,
            } => {
                ensure!(
                    r.units.get(field) == Some(&unit) && r.params[field] != value,
                    "parameter or unit mismatch"
                );
                r = r.branch(id, at, field, value)?;
                r.source = Source::Headless;
            }
        }
        let text = serde_json::to_string(&r)?;
        ensure!(Recipe::restore(&text)? == r);
        (serde_json::to_value(&r)?, r.csv(), r.tick)
    };
    Ok(json!({"record":record,"csv":csv,"tick":tick}))
}
fn main() -> Result<()> {
    let mut data = Vec::new();
    stdin()
        .take(model::MAX_BYTES as u64 + 4097)
        .read_to_end(&mut data)?;
    ensure!(data.len() <= model::MAX_BYTES + 4096);
    let result = execute(serde_json::from_slice(&data).context("invalid action or archive")?)?;
    println!("{result}");
    Ok(())
}
