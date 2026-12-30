//! DATA-04. Exercise the serialized boundary, not just parameter setters.
use super::*;

fn accepted(run: &Recipe) -> bool {
    Recipe::restore(&serde_json::to_string(run).unwrap()).is_ok()
}

#[test]
fn tampered_archive() {
    let mut missed = vec![];
    for (i, (id, _)) in CATALOG.iter().enumerate().skip(1) {
        let mut r = Recipe::new(i, 10, protocol::Source::Headless).unwrap();
        r.tick = 1;
        r.seed = u64::MAX;
        r.predictions = vec![(0, -1), (1, 1)];
        r.measure().unwrap();
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(Recipe::restore(&json).unwrap(), r, "{id}");
        for (k, alter) in [
            (
                "schema",
                (|r: &mut Recipe| r.schema += 1) as fn(&mut Recipe),
            ),
            ("model", |r| r.model.push('!')),
            ("rng", |r| r.rng.push('!')),
            ("clock", |r| r.clock.1 += 1),
            ("parameter count", |r| r.params.clear()),
            ("unit", |r| r.units[0].clear()),
            ("tick", |r| r.tick = r.clock.1 + 1),
            ("parent", |r| r.parent = Some((r.run_id, 0))),
            ("seq", |r| r.samples[0].seq = 0),
            ("reading", |r| r.samples[0].readings[0].1 = -1e250),
            ("reading unit", |r| r.samples[0].readings[0].2.clear()),
            ("future sample", |r| r.samples[0].tick += 1),
            ("prediction count", |r| r.predictions = vec![(0, 1); 129]),
            ("prediction order", |r| r.predictions.reverse()),
        ] {
            let mut invalid = r.clone();
            alter(&mut invalid);
            if accepted(&invalid) {
                missed.push((id, k));
            }
        }
    }
    assert!(
        missed.is_empty(),
        "accepted {} corruptions, first {:?}",
        missed.len(),
        missed.first()
    );
}

#[test]
fn bounded_parameter_domains() {
    let mut missed = vec![];
    let mut cases = 0;
    for (i, (id, _)) in CATALOG.iter().enumerate().skip(1) {
        let (s, _) = lookup(i).unwrap();
        let mut r = Recipe::new(i, 10, protocol::Source::Headless).unwrap();
        for (j, d) in s.params.iter().enumerate() {
            let mut bad = vec![d.min.next_down(), d.max.next_up()];
            if d.unit == "1" && d.step >= 1. && !matches!(d.name, "质量比" | "形变放大") {
                bad.push(d.min + 0.5);
            }
            if matches!(d.name, "磁极" | "表笔" | "电荷符号") {
                bad.push(0.);
            }
            for v in bad {
                cases += 1;
                r.params[j] = v;
                if accepted(&r) {
                    missed.push((id, d.name, v));
                }
            }
            r.params[j] = d.default;
        }
    }
    eprintln!(
        "{} negative parameter cases over {} experiments",
        cases,
        CATALOG.len() - 1
    );
    assert!(
        missed.is_empty(),
        "accepted {} invalid parameters: {missed:?}",
        missed.len()
    );
    // Physical values are not restricted to panel increments.
    for (i, v) in [(1, 1.111), (32, 2.5)] {
        let mut r = Recipe::new(i, 10, protocol::Source::Headless).unwrap();
        r.params[0] = v;
        assert!(accepted(&r));
    }
}
