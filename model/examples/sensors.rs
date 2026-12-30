//! Offline CLI only. Run via cargo run --locked -p model --example sensors --
//! track replay|tracker < observations.jsonl (calibration first) or audio recipe.json.
//! Inputs use right-handed tracker coordinates, time in ns, and no identity fields.
use anyhow::{Result, bail, ensure};
use model::{
    lab::Recipe,
    sensors::{Monitor, SAMPLE_RATE, Tracker},
};
use std::{
    env, fs,
    io::{self, BufRead, Write},
};
fn track(source: &str) -> Result<()> {
    ensure!(matches!(source, "tracker" | "replay"));
    let mut lines = io::stdin().lock().lines();
    let mut tracker = Tracker::new(serde_json::from_str(
        &lines
            .next()
            .ok_or_else(|| anyhow::anyhow!("missing calibration"))??,
    )?)?;
    println!(
        "{}",
        serde_json::json!({"source":source,"scale":tracker.scale,"residual_m":tracker.residual_m})
    );
    let mut samples = vec![];
    for line in lines {
        let line = line?;
        ensure!(line.len() < 2048 && samples.len() < 100_000);
        let sample = tracker.sample(serde_json::from_str(&line)?)?;
        println!("{}", serde_json::to_string(&sample)?);
        samples.push(sample);
    }
    let duration = samples.last().map(|p| p.elapsed_ns).unwrap_or(1).max(1) as f64;
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="920" height="420"><rect width="100%" height="100%" fill="white"/><text x="20" y="25">Local XY (m)</text><text x="480" y="25">Height vs elapsed seconds</text>"#,
    );
    let extent = samples
        .iter()
        .filter_map(|p| p.point_m)
        .flat_map(|q| q.into_iter().map(f64::abs))
        .fold(0.01f64, f64::max);
    for pair in samples.windows(2) {
        if let (Some(a), Some(b)) = (pair[0].point_m, pair[1].point_m) {
            for time in [false, true] {
                let val = |x: f64, t: u64| {
                    if time {
                        480. + 410. * t as f64 / duration
                    } else {
                        220. + 180. * x / extent
                    }
                };
                svg += &format!(
                    r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="teal"/>"#,
                    val(a[0], pair[0].elapsed_ns),
                    215. - 180. * a[1] / extent,
                    val(b[0], pair[1].elapsed_ns),
                    215. - 180. * b[1] / extent
                );
            }
        }
    }
    svg += &format!(
        r#"<text x="20" y="411">±{extent:0.3} m</text><text x="480" y="411">0 .. {:0.6} s ({source})</text></svg>"#,
        duration * 1e-9
    );
    fs::write("dist/tracker.svg", svg)?;
    Ok(())
}
fn audio(path: &str) -> Result<()> {
    ensure!(fs::metadata(path)?.len() <= 2_000_000);
    let mut r = Recipe::restore(&fs::read_to_string(path)?)?;
    let end = r.tick;
    ensure!(end > 0 && matches!(r.experiment.as_str(), "REL-03" | "QO-01"));
    let mut m = Monitor::default();
    let blocks = end.min(200);
    let bytes = (blocks as usize * SAMPLE_RATE / 20 * 4) as u32;
    let mut dst = fs::File::create("dist/ports.wav")?;
    let rate = SAMPLE_RATE as u32;
    dst.write_all(b"RIFF")?;
    dst.write_all(&(36 + bytes).to_le_bytes())?;
    dst.write_all(b"WAVEfmt ")?;
    for word in [16, 0x20001, rate, rate * 4, 0x100004] {
        dst.write_all(&word.to_le_bytes())?;
    }
    dst.write_all(b"data")?;
    dst.write_all(&bytes.to_le_bytes())?;
    println!(
        "{} run {}. 440 Hz × frequency ratio or spatial clicks, 50 ms windows, {blocks} blocks, ticks 0..{end}. No playback.",
        r.experiment, r.run_id
    );
    r.tick = 0;
    m.block(&r, false, true)?;
    let mut dst = io::BufWriter::new(dst);
    for i in 1..=blocks {
        r.tick = i * end / blocks;
        for pair in m.block(&r, true, false)? {
            for s in pair {
                dst.write_all(&s.to_le_bytes())?;
            }
        }
    }
    dst.flush()?;
    Ok(())
}
fn main() -> Result<()> {
    fs::create_dir_all("dist")?;
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, src] if cmd == "track" => track(src),
        [cmd, path] if cmd == "audio" => audio(path),
        _ => bail!("track replay|tracker (JSONL stdin) or audio recipe.json"),
    }
}
