//! DATA-04. A bounded journal plus the original samples and a final
//! checkpoint. Rebuild the short history by validating commands in order.
use super::{MAX_COMMANDS, MAX_TICKS, Run, prediction};
use anyhow::{Context, Result, ensure};
use protocol::{Command, Event, HZ, Params, Snapshot};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

pub const MAX_BYTES: usize = 20 * 1024 * 1024;
const SCHEMA: u32 = 1;
const EXPERIMENT: &str = "MEC-01";
const MODEL: &str = "pendulum-nonlinear@1";
const SOLVER: &str = "rk4-hermite@1";

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Parent {
    pub run_id: u64,
    pub tick: u64,
    pub initial: Params,
}

#[derive(Serialize, Deserialize)]
struct Samples {
    channel: String,
    unit: String,
    origin: String,
    quality: String,
    rows: Vec<Event>,
}

#[derive(Serialize, Deserialize)]
struct Recipe {
    schema: u32,
    experiment: String,
    model: String,
    solver: String,
    dt_seconds: [u64; 2],
    rng: Option<()>,
    rng_position: u64,
    run_id: u64,
    parent: Option<Parent>,
    initial: Params,
    omega_rad_s: f64,
    commands: Vec<Command>,
    checkpoint: Snapshot,
    paused: bool,
    gate: bool,
    samples: Samples,
    small_angle_prediction_s: Option<f64>,
}

impl Run {
    pub fn json(&self) -> Result<String> {
        let serialized = serde_json::to_string(&Recipe {
            schema: SCHEMA,
            experiment: EXPERIMENT.into(),
            model: MODEL.into(),
            solver: SOLVER.into(),
            dt_seconds: [1, HZ],
            rng: None,
            rng_position: 0,
            run_id: self.current().run_id,
            parent: self.parent,
            initial: self.params,
            omega_rad_s: 0.,
            commands: self.commands.clone(),
            checkpoint: self.current(),
            paused: self.paused,
            gate: self.gate,
            samples: Samples {
                channel: "gate".into(),
                unit: "s".into(),
                origin: "simulated".into(),
                quality: "valid".into(),
                rows: self.events.clone(),
            },
            small_angle_prediction_s: prediction(self.params),
        })?;
        ensure!(serialized.len() <= MAX_BYTES, "record size limit");
        Ok(serialized)
    }

    pub fn restore(json: &str) -> Result<Self> {
        ensure!(json.len() <= MAX_BYTES, "record size limit");
        let r: Recipe = serde_json::from_str(json)?;
        ensure!(
            r.schema == SCHEMA
                && r.experiment == EXPERIMENT
                && r.model == MODEL
                && r.solver == SOLVER
                && r.dt_seconds == [1, HZ]
                && r.rng.is_none()
                && r.rng_position == 0
                && r.omega_rad_s == 0.,
            "unsupported version or units, use samples for read-only access"
        );
        ensure!(
            r.commands.len() <= MAX_COMMANDS && r.checkpoint.tick <= MAX_TICKS,
            "record limit"
        );
        r.samples.validate(r.run_id)?;
        if let Some(parent) = r.parent {
            ensure!(
                parent.run_id != r.run_id && parent.tick == 0 && parent.initial.valid(),
                "invalid branch origin"
            );
        }
        let first = r.commands.first().context("missing release")?;
        let mut run = Self::new(r.run_id, r.initial, first.source)?;
        run.parent = r.parent;
        ensure!(&run.commands[0] == first, "invalid release");
        for cmd in &r.commands[1..] {
            ensure!(cmd.tick <= r.checkpoint.tick, "command exceeds recording");
            run.seek_forward(cmd.tick)?;
            run.apply(cmd.action)?;
            ensure!(
                run.commands.last() == Some(cmd),
                "invalid reference at seq {}",
                cmd.seq
            );
        }
        run.seek_forward(r.checkpoint.tick)?;
        let now = run.current();
        ensure!(
            run.gate == r.gate
                && run.paused == r.paused
                && now.run_id == r.checkpoint.run_id
                && now.revision == r.checkpoint.revision
                && now.count == r.checkpoint.count
                && now.count == r.samples.rows.len(),
            "checkpoint mismatch at tick {}",
            now.tick
        );

        // libm can differ slightly between Android and the analysis host.
        // Allow only round-off, never a change to direction, tick or identity.
        let close = |a: f64, b: f64| (a - b).abs() < 1e-10;
        for (a, b) in run.events.iter().zip(&r.samples.rows) {
            ensure!(
                a.negative == b.negative && a.tick == b.tick && close(a.time_s, b.time_s),
                "first gate mismatch: sample {} at tick {}",
                a.sample_id,
                a.tick
            );
        }
        ensure!(
            close(now.theta, r.checkpoint.theta)
                && close(now.omega, r.checkpoint.omega)
                && close(now.energy_j, r.checkpoint.energy_j),
            "state mismatch at tick {}",
            now.tick
        );
        ensure!(
            prediction(run.params) == r.small_angle_prediction_s,
            "invalid prediction"
        );
        Ok(run)
    }

    fn seek_forward(&mut self, tick: u64) -> Result<()> {
        self.advance(tick.saturating_sub(self.current().tick));
        ensure!(self.current().tick == tick, "unreachable tick {tick}");
        Ok(())
    }

    pub fn csv(&self) -> String {
        csv(&self.events)
    }
}

impl Samples {
    fn validate(&self, id: u64) -> Result<()> {
        ensure!(
            self.channel == "gate"
                && self.unit == "s"
                && self.origin == "simulated"
                && self.quality == "valid",
            "invalid measurement metadata"
        );
        let mut last = 0;
        for (i, e) in self.rows.iter().enumerate() {
            ensure!(
                e.run_id == id
                    && e.sample_id == i as u64 + 1
                    && e.tick > last
                    && e.tick <= MAX_TICKS
                    && e.time_s > (e.tick - 1) as f64 / HZ as f64
                    && e.time_s <= e.tick as f64 / HZ as f64,
                "invalid sample {}",
                i + 1
            );
            last = e.tick;
        }
        Ok(())
    }
}

/// Read-only fallback for a newer recipe with the same instrument encoding.
/// No commands are parsed or applied.
pub fn read_samples(json: &str) -> Result<String> {
    #[derive(Deserialize)]
    struct Archive {
        run_id: u64,
        dt_seconds: [u64; 2],
        samples: Samples,
    }
    ensure!(json.len() <= MAX_BYTES, "record size limit");
    let archive: Archive = serde_json::from_str(json)?;
    ensure!(archive.dt_seconds == [1, HZ], "unrecognised time base");
    archive.samples.validate(archive.run_id)?;
    Ok(csv(&archive.samples.rows))
}

fn csv(events: &[Event]) -> String {
    let mut out = String::from(
        "run_id,sample_id,tick,offset_s,time_s,direction,channel,unit,origin,quality\n",
    );
    for e in events {
        let offset = e.time_s - (e.tick - 1) as f64 / HZ as f64;
        let direction = if e.negative { "negative" } else { "positive" };
        writeln!(
            out,
            "{},{},{},{offset},{},{direction},gate,s,simulated,valid",
            e.run_id, e.sample_id, e.tick, e.time_s
        )
        .unwrap();
    }
    out
}
