//! Classroom cast, offline replay preparation. This process never opens a socket.
//! Only the classroom instrument projection reaches the preview. In particular
//! no run identifier, seed, fault, answer, grading, pose or prediction is output.
use anyhow::{Result, ensure};
use model::{
    course::room::Projection,
    lab::{BLUE, MINT, PINK, Recipe, WHITE},
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};

fn frame(r: &Recipe) -> Result<Value> {
    let mut p = Projection::preview(r, 0, 0)?;
    // Filter the remaining geometries: Projection also has private teaching
    // layers that are not sent to the spectator (envelope, theory, etc.).
    match p.experiment.as_str() {
        "QO-01" => {
            // The model's phase arrows also start at z=0. Only the three
            // count columns, the four paths and the plate are public.
            p.lines.retain(|(a, b, c)| {
                (a[2] == 0.36 && b[2] == 0.36 && a[0] == b[0])
                    || (a[2] == 0. && b[2] == 0. && (*a == [0.; 3] || *b == [0.; 3] || *c == WHITE))
            });
            p.points.retain(|(a, _, _)| a[2] >= 0.);
        }
        "QM-01" => {
            p.lines.retain(|(_, _, c)| *c == MINT);
            p.points.retain(|(_, _, c)| *c == WHITE);
        }
        "OPT-01" => {
            p.lines
                .retain(|(a, b, c)| [BLUE, PINK, WHITE].contains(c) && a[2] >= 0. && b[2] >= 0.);
            p.points.clear();
        }
        _ => anyhow::bail!("no classroom projection"),
    }
    p.check()?;
    ensure!(p.lines.len() <= 500 && p.points.len() <= 12);
    Ok(json!({"id":p.experiment, "tick":r.tick,
        "controls":p.controls, "rows":p.samples, "points":p.points, "lines":p.lines}))
}

fn main() -> Result<()> {
    let src = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("recording required"))?;
    let path = Path::new(&src);
    ensure!(path.is_file() && path.metadata()?.len() <= 2_000_000);
    let mut r = Recipe::restore(&fs::read_to_string(path)?)?;
    let ticks: BTreeSet<_> = (0..=48)
        .map(|i| r.tick * i / 48)
        .chain(r.samples.iter().map(|s| s.tick))
        .collect();
    for tick in ticks {
        r.tick = tick;
        let v = frame(&r)?;
        for s in r.samples.iter().filter(|s| s.tick == tick) {
            for row in v["rows"].as_array().unwrap() {
                ensure!(
                    s.readings.iter().any(|m| json!(m) == *row),
                    "public sample has changed"
                );
            }
        }
        println!("{v}");
    }
    Ok(())
}

#[test]
fn hide_forecasts_and_teaching_geometry() -> Result<()> {
    for id in ["QM-01", "QO-01", "OPT-01"] {
        let index = model::lab::CATALOG.iter().position(|p| p.0 == id).unwrap();
        let mut r = Recipe::new(index, 12345, protocol::Source::Headless).unwrap();
        r.tick = 45;
        let v = frame(&r)?;
        r.predictions.push((11, 1));
        r.run_id += 1;
        if id == "QM-01" {
            r.params[3] = 1.;
        }
        ensure!(frame(&r)? == v);
        if id == "QO-01" {
            r.params[3] = 1.;
            let hidden = frame(&r)?;
            ensure!(hidden["controls"] == v["controls"]);
            ensure!(
                hidden["rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|row| row[0] != "理论符合")
            );
            ensure!(
                hidden["lines"].as_array().unwrap().len() == v["lines"].as_array().unwrap().len()
            );
        }
    }
    Ok(())
}
