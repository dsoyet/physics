//! Invert a measured pendulum period. No recording is modified in place.
use anyhow::{Context, Result, bail, ensure};
use model::{MAX_BYTES, MAX_TICKS, Run, mentor::inverse};
use protocol::{Action, Params, Source};
use serde_json::json;
use std::{
    fs::File,
    io::{Read, Write},
};

fn period(r: &Run) -> Result<f64> {
    let track = r.track(None);
    let mut same = track.events.iter().filter(|s| s.negative);
    let start = same.next().context("need negative-direction crossings")?;
    let end = same
        .nth(9)
        .context("need 11 negative-direction crossings")?;
    Ok((end.time_s - start.time_s) / 10.)
}

fn proposal(p: Params, ratio: f64, key: &str, bounds: [f64; 2]) -> Result<Params> {
    let [low, high] = bounds;
    ensure!(
        low.is_finite() && high.is_finite() && low <= high && ratio.is_finite() && ratio > 0.,
        "invalid limits or period"
    );
    // At fixed amplitude, the entire dimensionless trajectory depends on
    // t sqrt(g/L). The finite-amplitude correction cancels in a ratio.
    let candidate = match key {
        "gravity" => inverse(p, ratio, false)?,
        "length" => Params {
            length_m: p.length_m * ratio.powi(2),
            ..p
        },
        "locked" => return inverse(p, ratio, true),
        _ => bail!("adjust gravity or length, or lock both"),
    };
    let x = if key == "gravity" {
        candidate.gravity_m_s2
    } else {
        candidate.length_m
    };
    ensure!(
        candidate.valid() && (low..=high).contains(&x),
        "no solution inside the requested interval and the instrument range"
    );
    Ok(candidate)
}
fn measured(parent: &Run, p: Params, id: u64) -> Result<Run> {
    let mut trial = parent.branch(id, p, Source::Headless)?;
    trial.apply(Action::Gate)?;
    while trial.track(None).period.is_none() && trial.track(None).now.tick < MAX_TICKS {
        trial.advance(240);
    }
    period(&trial)?;
    Ok(trial)
}
fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    ensure!(
        args.len() == 5 || (args.len() == 8 && args[5] == "--confirm"),
        "design RUN.json RATIOx|SECONDS gravity|length|locked LOWER_SI UPPER_SI [--confirm NEW_ID NEW.json]"
    );
    let mut raw = String::new();
    File::open(&args[0])?
        .take((MAX_BYTES + 1) as u64)
        .read_to_string(&mut raw)?;
    let base = Run::restore(&raw)?;
    let old = base.track(None);
    let original = period(&base)?;
    let ratio = if let Some(x) = args[1].strip_suffix('x') {
        x.parse::<f64>()?
    } else {
        args[1].parse::<f64>()? / original
    };
    let target = ratio * original;
    let candidate = proposal(
        old.params,
        ratio,
        &args[2],
        [args[3].parse()?, args[4].parse()?],
    )?;
    let expected = original
        * (candidate.length_m * old.params.gravity_m_s2
            / (old.params.length_m * candidate.gravity_m_s2))
            .sqrt();
    let mut report = json!({"source":"MEC-01","mode":"local physical model","parent":old.now.run_id,
        "assumptions":"ideal pendulum, zero initial speed, fixed nonzero amplitude, positive uniform gravity",
        "adjustable":args[2],"base":old.params,"candidate":candidate,
        "measured_base_s":original,"target_s":target,"expected_s":expected,
        "estimated_residual_s":expected-target,"limit_s":180,"maximum_ticks":MAX_TICKS});
    if args.len() == 8 {
        let trial = measured(&base, candidate, args[6].parse()?)?;
        let text = trial.json()?;
        let restored = Run::restore(&text)?;
        let observed = period(&restored)?;
        report["measured"] = json!({"run":restored.track(None).now.run_id,
            "period_s":observed,"ratio":observed/original,"residual_s":observed-target,
            "source":"simulated gate","crossings":restored.track(None).events.len()});
        File::create_new(&args[7])?.write_all(text.as_bytes())?;
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[test]
fn fixed_amplitude_inversion() -> Result<()> {
    let p = Params {
        angle_rad: 60f64.to_radians(),
        ..Params::default()
    };
    let mut parent = Run::new(2, p, Source::Headless)?;
    parent.apply(Action::Gate)?;
    parent.advance(240 * 20);
    let before = parent.json()?;
    for (key, limits) in [("length", [0.25, 1.]), ("gravity", [0., 9.81])] {
        let q = proposal(p, 2., key, limits)?;
        assert_eq!(q.angle_rad, p.angle_rad);
        let trial = measured(&parent, q, 3)?;
        assert!((period(&trial)? / period(&parent)? - 2.).abs() < 1e-7);
    }
    assert_eq!(before, parent.json()?);
    assert!(proposal(p, 2., "locked", [0., 0.]).is_err());
    assert!(proposal(p, 2., "length", [0.25, 0.99]).is_err());
    assert!(proposal(p, 0.5, "gravity", [0., 9.81]).is_err());
    assert!(proposal(p, f64::NAN, "gravity", [0., 9.81]).is_err());
    Ok(())
}
