//! cargo run -p model --example dataset -- AST-03 local.json 0
use model::lab::{ast, hep};
use std::{env, fs::File, io::Read};
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() {
        println!("HEP-05 <file> [row=0] [beta=0] [pt_min=0]\nAST-03 or AST-05 <file> [row=0]");
        println!(
            "{}",
            r#"{"source":"synthetic","version":"1","selection":"opposite","units":"GeV","events":[{"event":21,"minus":[45,45,0,0],"plus":[45,-45,0,0]}]}
{"source":"synthetic","version":"1","units":["mas","K","W"],"stars":[{"id":"A","parallax":[100,1],"temperature":[5800,10],"luminosity":[3.8e26,1e24]}]}"#
        );
        return Ok(());
    }
    let id = &args[0];
    let index = args.get(2).map(|x| x.parse()).transpose()?.unwrap_or(0);
    let input = (|| -> anyhow::Result<_> {
        let file = File::open(
            args.get(1)
                .ok_or_else(|| anyhow::anyhow!("missing data file"))?,
        )?;
        anyhow::ensure!(file.metadata()?.is_file());
        let mut s = String::new();
        file.take(8_000_001).read_to_string(&mut s)?;
        match id.as_str() {
            "HEP-05" => hep::import_pairs(
                &s,
                index,
                args.get(3).map(|x| x.parse()).transpose()?.unwrap_or(0.),
                args.get(4).map(|x| x.parse()).transpose()?.unwrap_or(0.),
            ),
            "AST-03" | "AST-05" => ast::import_star(&s, index, id == "AST-05"),
            _ => anyhow::bail!("unknown experiment"),
        }
    })();
    match input {
        Ok(r) => println!("{}", serde_json::to_string_pretty(&r)?),
        Err(e) => {
            let (n, run): (u8, fn(u8, &[f64], f64, u64) -> model::lab::Frame) = match id.as_str() {
                "HEP-05" => (5, hep::solve),
                "AST-03" => (3, ast::solve),
                "AST-05" => (5, ast::solve),
                _ => return Err(e),
            };
            let spec = if id == "HEP-05" {
                hep::spec(n)
            } else {
                ast::spec(n)
            };
            let frame = run(n, &spec.defaults(), spec.duration, spec.seed);
            println!(
                "{}",
                serde_json::json!({"source":"synthetic fallback","frame":frame})
            );
            return Err(e);
        }
    }
    Ok(())
}
