//! Example commands: preview, draft, feedback, scan, validate, infer.
//! Inference is opt-in and restricted to a preinstalled loopback model.
//! No commands are read from the response.
use anyhow::{Context, Result, bail, ensure};
use model::{
    Run,
    lab::Recipe,
    mentor::{Draft, Evidence, Scan, inference::Job, validate},
};
use protocol::{Action, Params, Source};
use std::{fs::File, io::Read, time::Duration};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str).context("Missing argument");
    let mut run = Run::new(
        1,
        Params {
            length_m: 1.,
            angle_rad: 60f64.to_radians(),
            gravity_m_s2: 9.81,
        },
        Source::Headless,
    )?;
    run.apply(Action::Gate)?;
    run.advance(240 * 24);
    let e = Evidence::gates(
        run.track(None),
        match args.get(1).map(String::as_str) {
            Some("none") => &[],
            Some("ten") => &[0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20],
            _ => &[0, 1],
        },
        3,
        false,
    )?;
    match arg(0)? {
        "preview" => {
            println!("{}", serde_json::to_string_pretty(&e)?);
            println!("{}", e.hint(2));
        }
        "draft" => {
            let prompt = arg(2)?;
            let draft = Draft::from_selection(&e, prompt)?;
            println!("{}", serde_json::to_string_pretty(&draft)?);
        }
        "feedback" => {
            println!(
                "{}",
                e.feedback(args.get(2).map(|s| s.parse::<u64>()).transpose()?)
            );
        }
        "scan" => {
            let mut r = Recipe::new(56, 1, Source::Headless).context("HOM unavailable")?;
            r.params[3] = 1.;
            let mut scan = Scan::new(&r, (-30..=30).map(|j| 10. * j as f64).collect(), 4096)?;
            while scan.step() {}
            println!("{}", serde_json::to_string_pretty(&scan)?);
            println!("{}", scan.diagnosis());
        }
        "validate" => {
            let mut text = String::new();
            File::open(arg(2)?)?.take(8193).read_to_string(&mut text)?;
            println!("{:?}", validate(&text, "q7", &e)?);
        }
        "infer" => {
            let model = arg(2)?;
            let q = arg(3)?;
            println!(
                "Ollama · 127.0.0.1:11434 · {model} · 180 tokens · 20 s\n{q}\n{}",
                serde_json::to_string_pretty(&e)?
            );
            ensure!(
                args.get(4).is_some_and(|s| s == "--allow-local"),
                "Preview only. Approve explicitly with --allow-local after reviewing."
            );
            let job = Job::start(&e, q, model, 11434, true)?;
            for _ in 0..230 {
                if let Some(response) = job.poll() {
                    println!("{}", response?);
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(100))
            }
            bail!("Timeout");
        }
        _ => bail!(
            "preview [ten|none] | draft ten PROMPT | feedback ten [N] | scan | validate pair FILE | infer pair MODEL QUESTION [--allow-local]"
        ),
    }
    Ok(())
}
