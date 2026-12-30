//! Export host-simulated instrument data for tools/cosmos.py. No answer table.
use anyhow::{Context, Result, ensure};
use model::lab::{CATALOG, Recipe};
use serde::Deserialize;
use std::io::{self, Write};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    code: String,
    params: Vec<f64>,
    ticks: Vec<u64>,
}
fn main() -> Result<()> {
    let requests: Vec<Request> = serde_json::from_reader(io::stdin().lock())?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (i, req) in requests.into_iter().enumerate() {
        let index = CATALOG
            .iter()
            .position(|x| x.0 == req.code)
            .context("unknown id")?;
        let mut run =
            Recipe::new(index, 1 + i as u64, protocol::Source::Headless).context("no solver")?;
        ensure!(req.params.len() <= run.params.len());
        run.params[..req.params.len()].copy_from_slice(&req.params);
        ensure!((1..=128).contains(&req.ticks.len()));
        ensure!(req.ticks.windows(2).all(|p| p[0] < p[1]));
        let mut status = "measured";
        let mut notes = Vec::new();
        for tick in req.ticks {
            run.tick = tick;
            match run.frame(tick) {
                Err(e) if e.to_string() == "out of range" => {
                    status = "rejected";
                    break;
                }
                Err(e) => return Err(e),
                Ok(f) if f.readings.is_empty() => {
                    status = "no reading";
                    notes.push((tick, f.note));
                    ensure!(run.measure().is_err());
                    break;
                }
                Ok(f) => {
                    if !f.note.is_empty() {
                        notes.push((tick, f.note));
                    }
                    run.measure()?;
                }
            }
        }
        let restored = Recipe::restore(&serde_json::to_string(&run)?);
        if status == "rejected" {
            ensure!(restored.is_err());
        } else {
            ensure!(restored? == run, "round trip");
        }
        let record = serde_json::json!({"run":run,"status":status,"notes":notes});
        serde_json::to_writer(&mut out, &record)?;
        writeln!(out)?;
    }
    out.flush()?;
    Ok(())
}
