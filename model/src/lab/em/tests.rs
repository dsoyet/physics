use super::*;
fn r(n: u8, p: &[f64], t: f64) -> Vec<f64> {
    solve(n, p, t, 4101).readings.iter().map(|a| a.1).collect()
}
#[test]
fn induction() {
    let mut p = spec(1).defaults();
    let at = r(1, &p, 2.);
    assert!(at[0].abs() < 0.00005 && (at[1] - 0.0001).abs() < 1e-10);
    for (time, v) in [(1.75, -0.017173), (2.25, 0.017173)] {
        let a = r(1, &p, time);
        assert!((a[0] / v - 1.).abs() < 0.01);
        p[1] = -1.;
        let b = r(1, &p, time);
        assert!(b[0] == -a[0] && b[1] == -a[1]);
        p[1] = 1.;
        p[2] = -1.;
        let b = r(1, &p, time);
        assert!(b[0] == -a[0] && b[1] == a[1]);
        p[2] = 1.;
        p[0] = 0.2;
        assert!((r(1, &p, time / 2.)[0] / v - 2.).abs() < 0.02);
        p[0] = 0.1;
    }
    for speed in [0.1, 0.2] {
        p[0] = speed;
        for span in [0., 1.] {
            let h = 0.2 / speed;
            let diff = 100. * (r(1, &p, h * (span + 1.))[1] - r(1, &p, h * span)[1]);
            let mut err = 1.;
            for n in [100, 200] {
                let mut sum = 0.;
                for k in 0..n {
                    let a = r(1, &p, h * (span + (k as f64 + 0.5) / n as f64));
                    sum += a[0] * h / n as f64;
                    assert!((a[1] - a[4]).abs() < 1e-6);
                }
                let next = (sum + diff).abs();
                assert!(next < 0.0001 && next < err);
                err = next;
            }
        }
    }
    p[0] = 0.;
    p[3] = 0.03;
    assert_eq!(r(1, &p, 0.)[0], 0.);
}
#[test]
fn gauss_and_voltage() {
    for cube in [0., 1.] {
        let a = r(2, &[0.6, cube], 1.);
        assert!((a[0] * EPS * 1e9 - 1.).abs() < 0.01);
        assert!(r(2, &[0.2, cube], 1.)[0].abs() < 1.);
        assert!(solve(2, &[0.4, cube], 1., 4101).note.contains("奇"));
    }
    for j in [0., 1., 2.] {
        let a = r(3, &[j, 0.3], 4.);
        assert!((a[0] - a[2]).abs() < 0.001);
        if j == 2. {
            assert!(a[0].abs() < 0.001);
        }
    }
}
#[test]
fn helix_rc_resonance() {
    for sign in [-1., 1.] {
        let frame = |t| solve(4, &[1., sign, 1.], t, 4101);
        let point = |t| frame(t).balls[0].0;
        let (q, v, _) = *frame(0.25).lines.last().unwrap();
        let dv = sub(point(0.25001), point(0.24999));
        for k in 0..3 {
            let speed = dv[k] / (0.00002 * [0.42, 0.7, 0.7][k]);
            assert!((speed - (v[k] - q[k]) / 0.12).abs() < 1e-8);
        }
    }
    let a = r(4, &[1., 1., 1.], 1.);
    let b = r(4, &[2., -1., 1.], 1.);
    assert!((a[0] * 2. - b[0]).abs() < 1e-9 && a[1] == b[1] && a[2] == -b[2]);
    let a = r(5, &[1000., 0.001], 1.);
    assert!((a[0] / 5. - 0.632).abs() < 0.001 && (a[1] - a[2]).abs() < 1e-9);
    let mut p = spec(6).defaults();
    let a = r(6, &p, 0.);
    p[1] *= 2.;
    let b = r(6, &p, 0.);
    assert!((a[0] / b[0] - 2.).abs() < 1e-9 && (a[1] - a[2]).abs() < 1e-9);
    p[0] *= 1.2;
    assert!(r(6, &p, 0.)[0] < b[0]);
}
#[test]
fn power() {
    let mut heat = 0.;
    let mut work = 0.;
    for i in 0..240 {
        let t = i as f64 / 240.;
        let a = r(7, &[1., 1., 0.], t);
        heat += a[0] * a[0];
        work -= a[1] * 2. * PI;
    }
    assert!(heat > 0. && (work / heat - 1.).abs() < 1e-9);
    let a = r(7, &[1., 1., 1.], 0.25);
    assert!(a[0] != 0. && a[1] == 0.);
    let a = r(8, &[1., 0.25, 0., 0.], 1e-9);
    let b = r(8, &[2., 0.25, 0., 0.], 1e-9);
    assert!(
        (a[0] * 4. - b[0]).abs() < 1e-9
            && (0.25 / a[1] / 299792458. - 1.).abs() < 1e-9
            && (a[2] / a[3] / 299792458. - 1.).abs() < 1e-9
    );
    assert!(r(8, &[1., 0.25, 0., 1.], 1e-9)[0] == 0.);
}
