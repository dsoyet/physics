//! QO-01 projection data. Reuse the verified Recipe, desktop playback path
//! and original local-space anchors. No acquisition or control entry point.
use anyhow::{Context, Result, ensure};
use model::{
    course::Hom,
    lab::{Frame, MINT, Point, Recipe, WHITE, qo::photon_pair},
};
use physics::desktop::Observer;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn anchors(f: &Frame) -> Result<Value> {
    let source = |j| -> Result<Point> {
        Ok(f.handles
            .iter()
            .find(|h| h.1 == j)
            .context("input handle")?
            .0)
    };
    let a = source(0)?;
    let b = source(1)?;
    let bs = f.lines.iter().find(|l| l.0 == a).context("splitter")?.1;
    ensure!(f.lines.iter().any(|l| l.0 == b && l.1 == bs));
    let mut outputs: Vec<_> = f
        .lines
        .iter()
        .filter(|l| l.0 == bs && l.2 == WHITE)
        .map(|l| l.1)
        .collect();
    outputs.sort_by(|x, y| x[0].total_cmp(&y[0]));
    ensure!(outputs.len() == 2 && outputs[0][0] < outputs[1][0]);
    ensure!(
        outputs
            .iter()
            .all(|point| f.balls.iter().any(|p| p.0 == *point && p.2 == MINT))
    );
    Ok(json!({"A":a,"B":b,"BS":bs,"C":outputs[0],"D":outputs[1]}))
}

fn replay(source: &str) -> Result<Value> {
    let path = Path::new(source);
    ensure!(path.is_file() && path.metadata()?.len() <= 2_000_000);
    let raw = fs::read_to_string(path)?;
    let r = Recipe::restore(&raw)?;
    ensure!(r.model == "QO-01@1", "requires QO-01");
    let base = anchors(&r.frame(0)?)?;
    let mut observer = Observer::open(source)?;
    let mut samples = vec![];
    // Reconstruct each trial once, even for repeated captures at the same
    // tick. Keep the model channel private on a diagnostic run.
    let threshold = r.params[2] > 0.5;
    let mut trials = vec![];
    let mut histogram = [0; 3];
    for s in r.samples.iter().filter(|s| s.tick > 0) {
        let f = r.frame(s.tick)?;
        let (_, _, info) = observer.seek(s.tick)?;
        ensure!(
            info["readings"] == json!(s.readings)
                && info["run_id"] == r.run_id
                && info["tick"] == s.tick
        );
        ensure!(base == anchors(&f)?);
        for i in trials.len() as u64..s.tick {
            let (left, right) = photon_pair(&r.params, r.seed, i);
            ensure!(left + right == 2);
            histogram[right] += 1;
            trials.push(if threshold {
                [left.min(1), right.min(1)]
            } else {
                [left, right]
            });
        }
        let latch = trials.last().context("empty prefix")?;
        ensure!(s.readings[6].1 == latch[0] as f64 && s.readings[7].1 == latch[1] as f64);
        ensure!(
            histogram
                .iter()
                .zip(&s.readings)
                .all(|(n, (_, v, _))| *n as f64 == *v)
        );
        samples.push(json!({
            "tick":s.tick, "seq":s.seq, "latch":latch, "histogram":histogram,
            "sample_ids":([6,7].map(|k|format!("{}.{}.{k}",r.run_id,s.seq))),
            "mirror_um":s.readings[11].1, "rate":s.readings[3].1,
            "interval":[s.readings[4].1,s.readings[5].1],
            "p11":s.readings.iter().find(|q|q.0=="理论符合").map(|v|v.1)
        }));
    }
    ensure!(!samples.is_empty(), "no recorded detector latch");
    // Reuse the course's first scoring condition without putting an entry
    // in its gradebook or appending to its list of preparations.
    let mut lesson = Hom::default();
    let mut choices = vec![];
    for i in 0..3 {
        lesson.cell = Some(i);
        choices.push(lesson.grade()?[0].context("missing rule")?);
    }
    ensure!(fs::read_to_string(path)? == raw);
    Ok(
        json!({"run_id":r.run_id,"model":r.model,"params":r.params[..3],"anchors":base,
        "end":r.tick,"samples":samples,"choices":choices,"trials":trials,"source":r.source}),
    )
}

fn main() -> Result<()> {
    let source = std::env::args()
        .nth(1)
        .context("recorded QO-01 recipe path")?;
    println!("{}", replay(&source)?);
    Ok(())
}

#[test]
fn hidden_model_and_threshold_at_repeated_tick() -> Result<()> {
    let mut run = Recipe::new(56, 77, protocol::Source::Headless).context("HOM")?;
    run.params[2] = 1.;
    run.params[3] = 1.;
    for t in [0, 1, 64, 64, 512] {
        run.tick = t;
        run.measure()?;
    }
    let dir = Path::new("dist/fork-diagram");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(dir);
    fs::create_dir_all(&dir)?;
    let path = dir.join("threshold.json");
    let name = path.to_str().context("path")?;
    fs::write(&path, serde_json::to_vec(&run)?)?;
    let data = replay(name)?;
    ensure!(data["trials"].as_array().context("trials")?.len() == 512);
    let rows = data["samples"].as_array().context("captures")?;
    ensure!(rows.len() == 4 && rows[1]["sample_ids"] != rows[2]["sample_ids"]);
    ensure!(rows[1]["histogram"] == rows[2]["histogram"]);
    for row in rows {
        ensure!(row["p11"].is_null());
        ensure!(
            row["latch"]
                .as_array()
                .context("latch")?
                .iter()
                .all(|v| v == 0 || v == 1)
        );
    }
    Ok(())
}
