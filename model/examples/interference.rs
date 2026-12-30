//! SCI-07. Capture live model data for tools/interference.py. The added
//! traces use public frame primitives and counters, before XR rasterisation.
use anyhow::{Context, Result, ensure};
use model::{
    lab::{CATALOG, Frame, MINT, PINK, Recipe, qo},
    mentor::Evidence,
};
use protocol::Source;
use serde_json::{Value, json};
use std::{f64::consts::PI, fs, path::Path};

// (earlier run in this series, parameter index, replacement value).
fn branches(code: &str) -> Vec<(usize, usize, f64)> {
    match code {
        "WAV-02" => vec![(0, 0, 1.), (0, 1, 0.25)],
        "WAV-03" => vec![(0, 2, 1. / 3.), (0, 2, 2. / 3.), (0, 0, 4.), (3, 3, 2.)],
        "WAV-04" => vec![(0, 0, 1.), (0, 1, 0.5), (1, 1, 1.), (1, 2, 2.)],
        "WAV-05" => vec![(0, 0, -68.), (0, 0, 0.)],
        "WAV-06" => vec![(0, 0, 0.), (1, 1, PI), (0, 0, 1.)],
        "WAV-07" => vec![(0, 2, 1.), (0, 0, 2.), (0, 1, 0.01)],
        "WAV-08" => vec![
            (0, 0, PI / 2.),
            (0, 0, -PI / 2.),
            (0, 1, 1.),
            (3, 3, PI / 2.),
            (1, 2, 4.),
        ],
        "OPT-02" => vec![(0, 0, 0.1), (0, 0, 0.2), (0, 0, 0.3), (3, 2, 0.6)],
        "OPT-03" => vec![
            (0, 0, 0.),
            (0, 0, PI / 6.),
            (0, 2, 0.),
            (0, 2, 1.),
            (0, 0, PI / 3.),
        ],
        "OPT-04" => vec![(0, 0, 0.), (0, 0, PI / 2.), (0, 1, 0.), (0, 0, PI / 6.)],
        "OPT-05" => [-300., -150., -75., 75., 150., 300.]
            .map(|d| (0, 0, d))
            .to_vec(),
        "OPT-06" => [0., 50., 200., 300., 400.].map(|d| (0, 0, d)).to_vec(),
        "OPT-07" => vec![
            (0, 2, PI / 6.),
            (1, 0, 4.),
            (1, 0, 16.),
            (0, 2, 0.25_f64.asin()),
            (0, 2, (1. / 6_f64).asin()),
        ],
        "OPT-08" => vec![(0, 0, 0.), (0, 2, 0.125), (1, 2, 0.125), (0, 1, 8.)],
        "QM-02" => vec![(0, 0, 0.5), (0, 0, 1.5), (0, 1, -0.5), (0, 2, 1.)],
        "QM-03" => vec![(0, 3, 1.), (0, 0, 2.), (0, 1, 1.), (0, 2, PI)],
        "QM-04" => vec![(0, 0, 2.), (0, 1, 1.5)],
        "QM-05" => vec![(0, 1, 2.), (0, 2, 1.), (0, 0, 2.)],
        "QM-06" => vec![
            (0, 2, 0.5),
            (0, 0, 2.),
            (2, 2, 0.5),
            (0, 0, 0.),
            (4, 1, 0.),
            (4, 1, 1.),
        ],
        "QM-07" => vec![(0, 0, 0.), (0, 0, PI), (0, 0, PI / 3.), (3, 1, 0.)],
        "QM-08" => vec![(0, 1, 1.), (0, 2, 1.), (0, 0, PI), (0, 0, 0.)],
        "QO-02" => vec![
            (0, 0, 1.),
            (0, 0, 2.),
            (0, 1, 4.),
            (2, 1, 4.),
            (0, 2, 0.2),
            (2, 3, 1.),
        ],
        "QO-03" => vec![(0, 0, PI), (0, 0, PI / 2.), (0, 1, 0.), (1, 1, 0.)],
        "QO-04" => vec![(0, 4, 1.), (0, 2, 0.)],
        "QO-05" => {
            let mut v: Vec<_> = (1..6).map(|j| (0, 0, j as f64)).collect();
            for j in 0..6 {
                v.extend([(j, 1, 1.), (6 + 2 * j, 2, 1.)]);
            }
            v
        }
        "QO-06" => vec![
            (0, 0, PI / 2.),
            (0, 2, 0.5),
            (1, 2, 0.5),
            (0, 1, 0.),
            (0, 0, PI / 4.),
        ],
        "QO-07" => vec![
            (0, 0, 0.),
            (0, 0, PI / 4.),
            (0, 0, 3. * PI / 4.),
            (0, 0, PI),
            (0, 1, 0.),
            (0, 1, 1.),
        ],
        "QO-08" => vec![(0, 1, 1.), (0, 1, 2.), (0, 0, 0.), (3, 1, 1.), (3, 1, 2.)],
        _ => unreachable!(),
    }
}

fn ticks(r: &Recipe) -> Vec<u64> {
    match r.experiment.as_str() {
        "WAV-02" => vec![0, 150, 300, 570, 600, 630, 900, 1050, 1200],
        "WAV-03" => vec![0, 40, 80, 120, 160, 240, 1200],
        "WAV-04" => vec![0, 17, 35, 71, 105, 140, 210, 1200],
        "WAV-06" => (0..=100).map(|i| i * 12).collect(),
        "QM-03" => (0..=120).map(|i| i * 10).collect(),
        "QM-05" => (0..=16).map(|i| i * 75).collect(),
        _ if r.clock.2 == "trial" => vec![0, 1, 2, 3, 4, 64, 1024, r.clock.1],
        _ => vec![0, 50, 300, 600, 900, 1200],
    }
}

fn total(f: &Frame, k: &str) -> f64 {
    f.readings.iter().find(|r| r.0 == k).unwrap().1
}

// Read the displayed detector windows once each. The pulse histogram clips
// at eight, so use successive counter differences at the affected ticks.
fn pulses(r: &Recipe) -> Result<Vec<[u32; 2]>> {
    let mut pairs = vec![];
    let lag = r.params[1] as u64;
    for end in (64..=r.tick).step_by(64) {
        let f = r.frame(end)?;
        let bars = f
            .lines
            .iter()
            .filter(|l| l.2 == model::lab::BLUE || l.2 == PINK)
            .filter(|l| l.0[1] == -0.35)
            .collect::<Vec<_>>();
        let start = (end - 64).max(lag);
        ensure!(bars.len() == 2 * (end - start) as usize);
        for (i, b) in (start..end).zip(bars.as_chunks::<2>().0) {
            let mut pair = [0; 2];
            for j in 0..2 {
                let h = (b[j].1[1] - b[j].0[1]) * 10.;
                ensure!((h - h.round()).abs() < 1e-8);
                pair[j] = if h.round() == 8. {
                    let key = ["左计数", "右计数"][j];
                    (total(&r.frame(i + 1)?, key) - total(&r.frame(i)?, key)) as u32
                } else {
                    h.round() as u32
                };
            }
            pairs.push(pair);
        }
    }
    Ok(pairs)
}

fn extra(r: &Recipe) -> Result<Value> {
    let end = r.frame(r.tick)?;
    let bars = || {
        end.lines
            .iter()
            .filter(|l| l.2 == MINT)
            .map(|l| l.1[1] - l.0[1])
            .collect::<Vec<_>>()
    };
    Ok(match r.experiment.as_str() {
        "WAV-04" => json!(
            r.samples
                .iter()
                .map(|s| r.frame(s.tick).map(|f| f.balls[0].0[0]))
                .collect::<Result<Vec<_>>>()?
        ),
        "WAV-06" => json!(
            end.lines
                .iter()
                .filter(|l| l.0[1] == -0.55 && l.0[2] == 0.3)
                .map(|l| l.0[0])
                .collect::<Vec<_>>()
        ),
        "WAV-08" => json!(
            end.lines
                .iter()
                .filter(|l| l.2 == MINT)
                .map(|l| l.0)
                .collect::<Vec<_>>()
        ),
        "OPT-02" => json!(end.lines.iter().filter(|l| l.2 == PINK).count()),
        "OPT-08" | "QM-06" | "QO-05" | "QO-06" => json!(bars()),
        "QM-07" | "QO-03" => {
            let mut events = vec![];
            let spin = r.experiment == "QM-07";
            let size = if spin { 100 } else { 64 };
            while events.len() < r.tick as usize {
                let count = size.min(r.tick as usize - events.len());
                let f = r.frame(events.len() as u64 + count as u64)?;
                ensure!(f.balls.len() >= count);
                for (p, _, _) in f.balls.iter().skip(f.balls.len() - count) {
                    events.push(if spin && p[0] == 0. {
                        0
                    } else if p[1] < 0. {
                        -1
                    } else {
                        1
                    });
                }
            }
            json!(events)
        }
        "QO-02" => json!(pulses(r)?),
        "QO-04" => json!(
            (0..r.tick as usize)
                .map(|i| qo::joint(&r.params, r.seed, i))
                .collect::<Vec<_>>()
        ),
        "QO-08" => json!(end.balls[0].0),
        _ => Value::Null,
    })
}

fn capture(r: &mut Recipe) -> Result<Value> {
    let mut replay = r.clone();
    let ticks = ticks(r);
    let missing = Evidence::selected(r, 0, 1, false)?.hint(1);
    for (j, &tick) in ticks.iter().enumerate() {
        r.tick = tick;
        r.measure()?;
        replay.tick = tick;
        replay.measure()?;
        if j == ticks.len() / 2 {
            let checkpoint = serde_json::to_string(&replay)?;
            let paused = replay.frame(tick)?;
            replay = Recipe::restore(&checkpoint)?;
            ensure!(replay.frame(tick)? == paused && r.frame(tick)? == paused);
        }
    }
    ensure!(replay == *r && Recipe::restore(&serde_json::to_string(r)?)? == *r);
    let mut altered = r.clone();
    altered.samples[0].readings[0].1 += 1.;
    ensure!(Recipe::restore(&serde_json::to_string(&altered)?).is_err());
    let seq = ticks.len() as u64;
    let hint = Evidence::selected(r, seq, 2, false)?.hint(1);
    Ok(
        json!({"recipe":r,"csv":r.csv(),"restored":true,"tamper_rejected":true,
        "empty_hint":missing,"hint":hint,"selected_seq":seq,"trace":extra(r)?}),
    )
}

fn series(code: &str) -> Result<Vec<Value>> {
    let index = CATALOG.iter().position(|x| x.0 == code).unwrap();
    let id = (index as u64 + 1) * 100;
    let mut initial = Recipe::new(index, id, Source::Headless).unwrap();
    let mut results = vec![capture(&mut initial)?];
    let mut runs = vec![initial];
    for (parent, j, v) in branches(code) {
        let original = serde_json::to_string(&runs[parent])?;
        let mut child = runs[parent].branch(id + runs.len() as u64, runs[parent].tick, j, v)?;
        ensure!(
            child.tick == 0
                && child.samples.is_empty()
                && child.params[j] != runs[parent].params[j]
        );
        results.push(capture(&mut child)?);
        ensure!(original == serde_json::to_string(&runs[parent])?);
        runs.push(child);
    }
    Ok(results)
}

fn main() -> Result<()> {
    let out = Path::new("dist/interference");
    fs::create_dir_all(out)?;
    for domain in ["QO", "QM", "OPT", "WAV"] {
        for n in 2..=8 {
            let code = format!("{domain}-{n:02}");
            let runs = series(&code).with_context(|| code.clone())?;
            fs::write(out.join(format!("{code}.json")), serde_json::to_vec(&runs)?)?;
            println!("{code} {} runs", runs.len());
        }
    }
    Ok(())
}
