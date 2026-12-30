use super::*;
fn r(n: u8, params: &[f64], t: f64) -> Vec<f64> {
    solve(n, params, t, 4101)
        .readings
        .iter()
        .map(|x| x.1)
        .collect()
}
#[test]
fn hydrostatics() {
    let mut p = spec(1).defaults();
    for j in 0..3 {
        p[2] = j as f64;
        let a = r(1, &p, 1.);
        assert!((a[0] - 4905.).abs() < 5.);
        p[1] = 800.;
        assert!((r(1, &p, 1.)[0] - 3924.).abs() < 5.);
        p[1] = 1000.;
    }
    let a = r(2, &[0.5, 0.], 1.);
    assert!((a[0] - 0.5).abs() < 0.01);
    let a = r(2, &[0.7, 0.5], 1.);
    let b = r(2, &[0.7, 0.8], 1.);
    assert!((a[1] / b[1] - 1.).abs() < 0.01 && a[0] == 1.);
}
#[test]
fn flow() {
    let a = r(3, &[0.5, 1., 0., 0.], 1.);
    assert!((a[0] - 2.).abs() < 0.02 && (a[1] - 1500.).abs() < 15.);
    assert!(r(3, &[0.5, 1., 0.1, 0.], 1.)[1] > a[1]);
    let a = r(4, &[0.001, 0.01], 1.);
    let b = r(4, &[0.002, 0.01], 1.);
    assert!(b[3] < 2000. && (b[0] / a[0] - 16.).abs() < 0.16 && (a[1] / a[2] - 2.).abs() < 0.02);
    let a = r(5, &[0.01, 0.1, 0.1, 0.5], 1.);
    let b = r(5, &[0.005, 0.1, 0.1, 0.5], 1.);
    assert!((a[0] - 0.05).abs() < 0.0005 && (a[1] - 1.).abs() < 0.01 && (b[1] - 2.).abs() < 0.02);
    let a = r(6, &[0.0001, 0.1], 0.02);
    let b = r(6, &[0.0002, 0.1], 0.02);
    assert!(b[1] < 0.01 && (b[0] / a[0] - 4.).abs() < 0.04);
    for w in [2., 4.] {
        for j in 1..=10 {
            let x = j as f64 * 0.025;
            let a = r(7, &[w, x, 0.], 1.);
            assert!((a[0] * 2. * 9.81 / (w * x).powi(2) - 1.).abs() < 0.01);
        }
    }
}
#[test]
fn transit_markers() {
    for radius in [0.0001, 0.0002, 0.0003] {
        let p = [radius, 0.1, 0.1, 0.9];
        let gates = stokes_gates(&p);
        assert!(gates[0].1 < gates[1].1 && gates[1].1 < 0.02);
        for (x, t, v) in gates {
            let s = solve(6, &p, t, 4101);
            assert!((s.readings[2].1 - x).abs() < 1e-14);
            assert_eq!(s.readings[0].1, v);
            assert!(
                s.lines
                    .iter()
                    .any(|(a, _, c)| *c == GOLD && (a[1] - s.balls[0].0[1]).abs() < 1e-9)
            );
        }
    }
    let profile = solve(5, &[0.01, 0.2, 0.1, 0.5], 5., 4101);
    assert!((profile.balls.last().unwrap().0[0] - 0.84).abs() < 1e-8);
}
#[test]
fn legacy_clamps() {
    let mut recipe = Recipe::new(45, 42, protocol::Source::Headless).unwrap();
    recipe.tick = 375;
    recipe.measure().unwrap();
    let mut old = recipe.clone();
    old.params.truncate(2);
    old.units.truncate(2);
    let export = old.csv();
    let restored = Recipe::restore(&serde_json::to_string(&old).unwrap()).unwrap();
    assert_eq!(restored, recipe);
    assert_eq!(restored.csv(), export);
    let alternate = stokes_gates(&[0.0001, 0.1, 0.4, 0.7]);
    let default = stokes_gates(&restored.params);
    assert!(alternate[0].1 > default[0].1 && alternate[1] == default[1]);
}
#[test]
fn wake() {
    let mut valley = vec![];
    let mut s = vec![];
    for i in 0..=500 {
        s.push(r(8, &[0.5, 0.2, 0.], i as f64 * 0.01)[0]);
    }
    for i in 1..500 {
        if s[i - 1] > s[i] && s[i] <= s[i + 1] {
            valley.push(i);
        }
    }
    assert!(valley.len() >= 14);
    for v in valley.windows(2) {
        assert!((32..=34).contains(&(v[1] - v[0])));
        let a = r(8, &[0.5, 0.2, 0.], v[0] as f64 * 0.01);
        let b = r(8, &[0.5, 0.2, 0.], v[1] as f64 * 0.01);
        // Within 10 ms binning uncertainty and wake-grid curl quantization.
        assert!((a[1] - b[1]).abs() < 10.);
    }
    assert!(solve(8, &[0.5, 0.2, 0.], 5.1, 4101).readings.is_empty());
}
