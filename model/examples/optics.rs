//! Export real simulation measurements for independent checking by tools/optics.py.
//! The extra traces are host instrumentation, not additional in-app controls.
use anyhow::{Context, Result, ensure};
use model::{
    course::Hom,
    lab::{CATALOG, Frame, GOLD, MINT, Recipe, qo, wav},
    mentor::Evidence,
};
use protocol::Source;
use serde_json::{Value, json};
use std::{f64::consts::PI, fs, path::Path};

fn new(id: &str, run: u64) -> Recipe {
    let index = CATALOG.iter().position(|&(key, _)| key == id).unwrap();
    Recipe::new(index, run, Source::Headless).unwrap()
}

fn read(f: &Frame, key: &str) -> f64 {
    f.readings.iter().find(|r| r.0 == key).unwrap().1
}

fn capture(mut run: Recipe, ticks: &[u64]) -> Result<Value> {
    let missing = Evidence::selected(&run, 0, 1, false)?.hint(1);
    let mut direct = run.clone();
    for &tick in ticks {
        run.tick = tick;
        direct.tick = tick;
        run.measure()?;
        direct.measure()?;
        run = Recipe::restore(&serde_json::to_string(&run)?)?;
    }
    ensure!(run == direct);
    let selected = Evidence::selected(&run, 1, 2, false)?;
    let raw = serde_json::to_string(&run)?;
    let mut tampered = run.clone();
    tampered.samples[0].readings[0].1 += 1.;
    ensure!(Recipe::restore(&serde_json::to_string(&tampered)?).is_err());
    let child = run.branch(run.run_id + 1000000, run.tick, 0, run.params[0])?;
    ensure!(child.samples.is_empty() && raw == serde_json::to_string(&run)?);
    Ok(
        json!({"recipe":run,"csv":run.csv(),"restored":true,"tamper_rejected":true,
              "empty_hint":missing,"hint":selected.hint(1)}),
    )
}

fn water() -> Result<Value> {
    let mut cases = vec![];
    for (j, (phase, x, z)) in [
        (0., 0., 0.30),
        (PI, 0., 0.30),
        (PI, 0., 0.16),
        (PI, 0., 0.46),
        (PI, 0.025, 0.30),
    ]
    .into_iter()
    .enumerate()
    {
        let mut r = new("WAV-01", 100 + j as u64);
        r.params[0] = phase;
        r.params[3] = x;
        r.params[4] = z;
        // The instrument uses 460.8 Hz. This is faster than the scene cursor.
        let taps = (0..256)
            .map(|k| {
                let t = 1. - (255 - k) as f64 / (3.6 * 128.);
                let f = wav::solve(1, &r.params, t, r.seed);
                [
                    t,
                    read(&f, "瞬时左"),
                    read(&f, "瞬时右"),
                    read(&f, "瞬时合成"),
                ]
            })
            .collect::<Vec<_>>();
        let mut item = capture(r.clone(), &[150])?;
        let base = r.frame(150)?;
        for layer in [1., 2.] {
            r.params[5] = layer;
            ensure!(base.readings == r.frame(150)?.readings);
        }
        item["t_s_left_mm_right_mm_sum_mm"] = json!(taps);
        item["layers_identical"] = json!(true);
        cases.push(item);
    }
    let r = new("WAV-01", 100);
    let t = (0.12_f64.hypot(0.30) / 0.12 - 0.25) / 3.6;
    let zero = wav::solve(1, &r.params, t, r.seed);
    Ok(json!({"cases":cases,"crossing":{"run_id":100,"t_s":t,"readings":zero.readings}}))
}

fn optics() -> Result<Value> {
    let mut cases = vec![];
    for s in [-0.012_f64, 0.012] {
        let x = 2000. * s / (1. - s * s).sqrt();
        for (a, d, blocked, probe) in [
            (40., 150., 0., x),
            (50., 150., 0., x),
            (50., 150., 1., x),
            (40., 160., 0., x),
            (50., 150., 0., 24. * s.signum()),
        ] {
            let mut r = new("OPT-01", 200 + cases.len() as u64);
            r.params = vec![a, d, 600., probe, 0., blocked];
            cases.push(capture(r, &[0, 150, 450])?);
        }
    }
    Ok(json!(cases))
}

fn quantum() -> Result<Value> {
    let mut cases = vec![];
    for (j, a) in [0., PI / 3., PI / 2.].into_iter().enumerate() {
        let mut r = new("QM-01", 300 + j as u64);
        r.params[0] = a;
        let mut events = Vec::<u16>::new();
        let mut prefixes = vec![];
        let ticks = [1, 64, 1024, 16384];
        // Query each actual detector latch. No reimplementation of the sampler.
        for tick in 1..=16384 {
            let frame = r.frame(tick)?;
            let pix = read(&frame, "末次像素");
            ensure!(pix.fract() == 0. && (0.0..400.).contains(&pix));
            events.push(pix as u16);
            if ticks.contains(&tick) {
                let mut overlay = r.clone();
                overlay.params[3] = 1.;
                let visible = overlay.frame(tick)?;
                ensure!(frame.readings == visible.readings && frame.balls == visible.balls);
                let bars = |f: &Frame| {
                    f.lines
                        .iter()
                        .filter(|line| line.2 == MINT)
                        .copied()
                        .collect::<Vec<_>>()
                };
                ensure!(bars(&frame) == bars(&visible));
                prefixes.push(json!({"tick":tick,"bars":bars(&frame),"spots":frame.balls,"overlay_identical":true}));
            }
        }
        let mut item = capture(r.clone(), &ticks)?;
        item["pixels"] = json!(events);
        item["prefixes"] = json!(prefixes);
        r.params[3] = 1.;
        let visible = r.frame(16384)?;
        item["phase_curve"] = json!(
            visible
                .lines
                .iter()
                .filter(|l| l.2 == GOLD && l.0[2] < -0.2)
                .collect::<Vec<_>>()
        );
        cases.push(item);
    }
    Ok(json!(cases))
}

fn hom() -> Result<Value> {
    let mut settings = vec![];
    for a in [0., PI / 4., PI / 2.] {
        for j in -30..=30 {
            let mut r = new("QO-01", 400 + settings.len() as u64);
            r.params[0] = 10. * j as f64;
            r.params[1] = a;
            let pairs = (0..4096)
                .map(|i| qo::photon_pair(&r.params, r.seed, i))
                .collect::<Vec<_>>();
            let mut item = capture(r.clone(), &[1, 4096])?;
            item["pairs"] = json!(pairs);
            let mut threshold = r;
            threshold.run_id += 1000;
            threshold.params[2] = 1.;
            item["threshold"] = capture(threshold, &[1, 4096])?;
            settings.push(item);
        }
    }
    let mut faults = vec![];
    for seed in [5101, 5102] {
        let mut exercise = Hom::new(seed);
        exercise.start_fault()?;
        ensure!(exercise.reveal().is_err());
        exercise.scan()?;
        exercise.calibrate();
        ensure!(exercise.reveal().is_err());
        faults.push(exercise);
    }
    Ok(json!({"settings":settings,"diagnostics":faults}))
}

fn main() -> Result<()> {
    let out = Path::new("dist/optics");
    fs::create_dir_all(out)?;
    for (id, collect) in [
        ("WAV-01", water as fn() -> Result<Value>),
        ("OPT-01", optics),
        ("QM-01", quantum),
        ("QO-01", hom),
    ] {
        let value = collect().with_context(|| id)?;
        let bytes = serde_json::to_vec(&value)?;
        fs::write(out.join(format!("{id}.json")), &bytes)?;
        println!("{id} {} bytes", bytes.len());
    }
    Ok(())
}
