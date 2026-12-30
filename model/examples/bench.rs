//! Capture the ordinary Recipe instrument and serialization path.
//! Numerical reference values and verdicts are external (tools/bench.py).
use anyhow::{Result, ensure};
use model::lab::{CATALOG, Recipe};
use protocol::Source;
use serde::Deserialize;
use serde_json::json;
use std::io::{self, BufWriter};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    experiment: String,
    params: Vec<f64>,
    ticks: Vec<u64>,
    #[serde(default)]
    snapshot: bool,
    #[serde(default)]
    seed: Option<u64>,
    #[serde(default)]
    resume_tick: Option<u64>,
}

fn main() -> Result<()> {
    let requests: Vec<Request> = serde_json::from_reader(io::stdin().lock())?;
    let mut output = Vec::new();
    let mut run_id = 1_000_000u64;
    for req in requests {
        let index = CATALOG
            .iter()
            .position(|row| row.0 == req.experiment)
            .ok_or_else(|| anyhow::anyhow!("unknown experiment"))?;
        ensure!(!req.ticks.is_empty() && req.ticks.windows(2).all(|w| w[0] < w[1]));
        let mut series = Vec::new();
        let mut points = Vec::new();
        let mut notes = Vec::new();
        let mut checkpoints = Vec::new();
        // Respect the public archive limit. Each adjoining interval is a
        // fresh run of the same seeded conditions at the requested instants.
        for window in req.ticks.chunks(128) {
            run_id += 1;
            let mut r = Recipe::new(index, run_id, Source::Headless)
                .ok_or_else(|| anyhow::anyhow!("not a gallery experiment"))?;
            r.params.clone_from(&req.params);
            if let Some(s) = req.seed {
                r.seed = s;
            }
            for &tick in window {
                r.tick = tick;
                r.measure()?;
                if Some(tick) == req.resume_tick {
                    let archived = serde_json::to_string(&r)?;
                    r = Recipe::restore(&archived)?;
                    checkpoints.push(r.clone());
                }
                if req.snapshot || tick == req.ticks[0] {
                    let frame = r.frame(tick)?;
                    if !frame.note.is_empty() {
                        notes.push((tick, frame.note));
                    }
                    if req.snapshot {
                        points.push((tick, frame.balls));
                    }
                }
            }
            let restored = Recipe::restore(&serde_json::to_string(&r)?)?;
            ensure!(restored == r, "restored run differs");
            series.push(restored);
        }
        output.push(
            json!({"recipes":series,"points":points,"notes":notes,"checkpoints":checkpoints}),
        );
    }
    serde_json::to_writer(BufWriter::new(io::stdout().lock()), &output)?;
    Ok(())
}
