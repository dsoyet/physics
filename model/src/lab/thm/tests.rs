use super::*;
fn r(n: u8, p: &[f64], t: f64) -> Vec<f64> {
    solve(n, p, t, 4101).readings.iter().map(|a| a.1).collect()
}
#[test]
fn two_boxes() {
    let a = r(1, &[4., 300.], 3.);
    assert!((a[1] / a[0] - 0.5).abs() < 0.01 && (a[3] / a[2] - 1.).abs() < 0.02 && a[4] == 100000.);
    let b = r(2, &[0.5, 300.], 4.);
    assert!((b[0] - 2.).abs() < 0.02 && (b[1] - 2f64.powf(5. / 3.)).abs() < 0.03);
}
#[test]
fn piston_relative_motion_and_partition() {
    let flight = |t| solve(2, &[0.5, 300.], t, 4101).balls;
    let (a, b) = (flight(2.), flight(2.00001));
    let rel = |i: usize| {
        let y = |p: Point, t: f64| (p[1] + 0.45) / (1. - t / 8.);
        (y(b[i].0, 2.00001) - y(a[i].0, 2.)).abs()
    };
    assert!((rel(32) / rel(0) - 0.75_f64.powf(-1. / 3.)).abs() < 1e-5);
    let f = solve(4, &[8., 1000.], 0.01, 4101);
    assert!(
        f.lines
            .iter()
            .filter(|x| x.2 == GOLD)
            .all(|(a, b, _)| a[1].min(b[1]) >= 0.45)
    );
}
#[test]
fn reversible_cycle() {
    let p = spec(3).defaults();
    let mut v = r(3, &p, 0.);
    let mut sum = 0.;
    for i in 1..=1200 {
        let a = r(3, &p, i as f64 / 300.);
        sum += (a[0] - v[0]) * (a[1] + v[1]) * 0.5;
        v = a;
    }
    assert!((sum / v[2] - 0.5).abs() < 0.005 && ((sum - v[2] + v[3]) / v[2]).abs() < 0.005);
}
#[test]
fn expansion_diffusion() {
    for bins in [4., 16.] {
        let a = r(4, &[bins, 1000.], 0.);
        let b = r(4, &[bins, 1000.], 4.);
        assert!(
            (b[0] / a[0] - 1.).abs() < 0.01
                && (b[1] / (1000. * 1.380649e-23) - 2f64.ln()).abs() < 0.001
                && a[2] == 1000.
                && b[2] < 1000.
        );
    }
    let p = [0.01, 0.];
    let a = r(5, &p, 1.);
    let b = r(5, &p, 2.);
    for (v, t) in [(&a, 1.), (&b, 2.)] {
        assert!((v[0] / (0.06 * t) - 1.).abs() < 0.05 && v[4] == 10000.);
        for value in &v[1..4] {
            assert!((value / (0.02 * t) - 1.).abs() < 0.05);
        }
    }
    assert!((a[0] * 2. / b[0] - 1.).abs() < 0.05);
}
#[test]
fn thermal_relaxation() {
    for m in [1., 2.] {
        let a = r(6, &[m, 0.01, 0.], 1. / (0.01 * TAU * TAU * m * m));
        assert!((a[0] / 30. - (-1f64).exp()).abs() < 0.005 && (a[1] - 300.).abs() < 0.03);
        let b = r(7, &[10. * m, 400.], 5. / m);
        assert!(((b[0] - b[1]) / 100. - (-1f64).exp()).abs() < 0.005);
        let c = r(7, &[10. * m, 400.], 60.);
        assert!((c[0] - 350.).abs() < 0.1 && (c[0] + c[1] - 700.).abs() < 0.1);
    }
}
#[test]
fn melting_clock() {
    for m in [1., 2.] {
        let p = [0.1 * m, 100., 0.5];
        let end = (0..=720).find(|i| r(8, &p, *i as f64)[0] > 273.15).unwrap();
        assert!((end as f64 - 300. * m).abs() <= 1.);
        assert!((r(8, &p, 150. * m)[1] - 0.5).abs() < 1e-9);
    }
}
