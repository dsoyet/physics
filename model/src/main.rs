use anyhow::{Context, Result, bail, ensure};
use model::{Run, convergence, read_samples};
use protocol::{Action, HZ, Params, Source};
use serde_json::{Value, json};
use std::{env, f64::consts::TAU, fs, path::Path};

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, dir] if cmd == "science" => science(Path::new(dir)),
        [cmd, input, out] if cmd == "replay" || cmd == "samples" => {
            ensure!(
                fs::metadata(input)?.len() <= model::MAX_BYTES as u64,
                "record too large"
            );
            let json = fs::read_to_string(input)?;
            let csv = if cmd == "replay" {
                Run::restore(&json)?.csv()
            } else {
                read_samples(&json)?
            };
            let mut file = fs::File::create_new(out)?;
            std::io::Write::write_all(&mut file, csv.as_bytes())?;
            Ok(())
        }
        _ => bail!(
            "usage: model science DIR | model replay RUN.json NEW.csv | model samples RUN.json NEW.csv"
        ),
    }
}

// Independent nonlinear reference. This does not use the simulated states.
fn reference(p: Params) -> f64 {
    let (mut a, mut b) = (1., (p.angle_rad / 2.).cos());
    for _ in 0..8 {
        (a, b) = ((a + b) / 2., (a * b).sqrt());
    }
    TAU * (p.length_m / p.gravity_m_s2).sqrt() / a
}

// Recalculate from the persisted instrument table with the theory layer absent.
fn measure(csv: &str) -> Result<(Vec<u64>, f64)> {
    let mut ids = vec![];
    let mut times = vec![];
    for line in csv.lines().skip(1) {
        let row: Vec<_> = line.split(',').collect();
        ensure!(
            row.len() == 10 && row[6..] == ["gate", "s", "simulated", "valid"],
            "invalid channel"
        );
        if row[5] == "negative" {
            ids.push(row[1].parse()?);
            times.push(row[4].parse::<f64>()?);
        }
    }
    ensure!(
        times.len() == 11 && times.windows(2).all(|w| w[0] < w[1]),
        "missing ordered crossings"
    );
    Ok((ids, (times[10] - times[0]) / 10.))
}

fn verify_checkpoint(original: &Run) -> Result<()> {
    let t = original.track(None);
    let mut other = Run::new(t.now.run_id, t.params, Source::Headless)?;
    other.apply(Action::Gate)?;
    other.advance(t.now.tick / 2);
    other.apply(Action::Pause)?;
    let before = other.track(None).now;
    other.advance(HZ);
    ensure!(before == other.track(None).now, "time moved while paused");
    let mut restored = Run::restore(&other.json()?)?;
    for run in [&mut other, &mut restored] {
        run.apply(Action::Resume)?;
        run.advance(t.now.tick - before.tick);
        let r = run.track(None);
        ensure!(r.events.len() == t.events.len(), "event count mismatch");
        for (a, b) in t.events.iter().zip(r.events) {
            ensure!(
                a == b,
                "first divergence at sample {}: {a:?} vs {b:?}",
                a.sample_id
            );
        }
        ensure!(
            r.period == t.period
                && r.now.theta == t.now.theta
                && r.now.omega == t.now.omega
                && r.now.energy_j == t.now.energy_j,
            "readout mismatch at tick {}",
            t.now.tick
        );
    }
    Ok(())
}

const TOLERANCE: f64 = 0.005;
fn trial(dir: &Path, id: u64, p: Params) -> Result<(f64, Value)> {
    let mut run = Run::new(id, p, Source::Headless)?;
    run.apply(Action::Gate)?;
    while run.track(None).period.is_none() && run.track(None).now.tick < 40 * HZ {
        run.advance(1);
    }
    let path = dir.join(format!("run-{id}"));
    fs::write(path.with_extension("json"), run.json()?)?;
    fs::write(path.with_extension("csv"), run.csv())?;
    let csv = fs::read_to_string(path.with_extension("csv"))?;
    let (ids, t) = measure(&csv)?;
    let track = run.track(None);
    let expected = reference(p);
    let initial = track.history[0].energy_j;
    let drift = track
        .history
        .iter()
        .map(|s| (s.energy_j - initial).abs())
        .fold(0., f64::max);
    let (half, half_drift) = convergence(p, track.now.tick)?;
    let error = (t / expected - 1.).abs();
    let half_error = (half / expected - 1.).abs();
    println!(
        "run={id} L={} angle={} g={} T={t:.12} ref={expected:.12} error={error:.6e} drift={drift:.6e} J half_T={half:.12} half_error={half_error:.6e} half_drift={half_drift:.6e} J",
        p.length_m,
        p.angle_rad.to_degrees().round(),
        p.gravity_m_s2
    );
    ensure!(
        track.period == Some(t) && error <= TOLERANCE,
        "SCI-01 period"
    );
    ensure!(
        half_error < error && half_drift < drift,
        "SCI-07 convergence"
    );
    ensure!(
        Run::restore(&fs::read_to_string(path.with_extension("json"))?)?.csv() == csv,
        "journal replay differs from original CSV"
    );
    verify_checkpoint(&run)?;
    Ok((
        t,
        json!({
            "run_id":id, "initial":p, "tick":track.now.tick, "events":track.events.len(),
            "samples":ids, "T_s":t, "agm_s":expected, "prediction_s":track.prediction,
            "relative_error":error, "initial_j":initial, "final_j":track.now.energy_j,
            "max_drift_j":drift, "max_relative_drift":drift/initial,
            "half_step":{"T_s":half,"relative_error":half_error,"max_drift_j":half_drift},
            "pause_restore_replay":"exact","result":"pass"
        }),
    ))
}

fn science(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut rows = vec![];
    let mut fit = vec![];
    for &length_m in &[0.25, 0.50, 1.] {
        for degrees in [5_f64, 60.] {
            let id = rows.len() as u64 + 1;
            let p = Params {
                length_m,
                angle_rad: degrees.to_radians(),
                ..Default::default()
            };
            let (t, row) = trial(dir, id, p).with_context(|| format!("run {id}"))?;
            rows.push(row);
            if degrees == 5. {
                fit.push((id, length_m, t));
            }
        }
    }
    let (low, row) = trial(
        dir,
        7,
        Params {
            length_m: 0.5,
            gravity_m_s2: 2.4525,
            ..Default::default()
        },
    )?;
    rows.push(row);
    let ratio = low / fit[1].2;
    let ratio_error = (ratio / 2. - 1.).abs();
    ensure!(ratio_error <= TOLERANCE, "gravity ratio");
    let slope = fit.iter().map(|(_, l, t)| l * t * t).sum::<f64>()
        / fit.iter().map(|(_, l, _)| l * l).sum::<f64>();
    let g = TAU.powi(2) / slope;
    let error = (g / 9.81 - 1.).abs();
    let inputs: Vec<_> = fit
        .iter()
        .map(|&(id, l, t)| {
            json!({
                "run_id":id,"weight":1,"residual_s2":t*t-slope*l
            })
        })
        .collect();
    println!(
        "gravity ratio={ratio:.12} error={ratio_error:.6e}, small-angle fit g={g:.10} m/s^2 error={error:.6e}"
    );
    fs::write(
        dir.join("summary.json"),
        serde_json::to_vec_pretty(&json!({
            "threshold":TOLERANCE,"time_step_s":[1,HZ],"runs":rows,
            "gravity_ratio":{"expected":2,"actual":ratio,"relative_error":ratio_error},
            "small_angle_fit":{"inputs":inputs,"excluded":[],"slope_s2_m":slope,
                "g_m_s2":g,"relative_error":error}
        }))?,
    )?;
    Ok(())
}
