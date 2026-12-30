use super::*;
fn r(n: u8, p: &[f64], t: f64) -> Vec<f64> {
    solve(n, p, t, 0).readings.iter().map(|u| u.1).collect()
}
#[test]
fn projectile() {
    let a = r(2, &[1., 1., 0.], 1.);
    let b = r(2, &[2., 1., 0.], 1.);
    assert!((a[0] - b[0]).abs() < 0.001 && (b[1] / a[1] - 2.).abs() < 0.02);
    let c = r(2, &[2., 1., 1.], 1.);
    assert!(c[1] < b[1]);
    let start = r(2, &[1., 1., 0.], 0.);
    assert_eq!(&start[2..4], &[1., 0.]);
}
#[test]
fn rolling() {
    let a = r(3, &[PI / 6., 0.], 4.);
    let b = r(3, &[PI / 6., 1.], 4.);
    assert!(
        a[0] > a[1]
            && a[1] > a[2]
            && a[0] == b[2]
            && (a[0].powi(2) / (10. * G / 7.) - 1.).abs() < 0.01
    );
}
#[test]
fn impact() {
    for e in [0., 1.] {
        let a = r(4, &[e, 1., 0., 0.], 2.);
        assert!((a[0] - 0.5 * (1. - e)).abs() < 0.005 && (a[1] - 0.5 * (1. + e)).abs() < 0.005);
        let b = r(4, &[e, 1., 0., 1.], 2.);
        assert!((b[0] + b[1]).abs() < 1e-9);
    }
}
#[test]
fn radial() {
    let start = r(5, &[0.5, 1.], 0.);
    let end = r(5, &[0.5, 1.], 2.);
    assert!((end[0] / start[0] - 2.).abs() < 0.01 && (end[1] / start[1] - 2.).abs() < 0.01);
    assert!((end[2] / start[2] - 1.).abs() < 0.005 && r(5, &[0.5, 1.], 1.)[3] > 0.);
}
#[test]
fn sectors() {
    let mut old = 1.;
    for k in [12., 24.] {
        let p = [0.5, k, 0.];
        let areas: Vec<_> = (1..=24)
            .map(|j| r(6, &p, j as f64 * TAU / 24.)[1])
            .collect();
        let reference = PI * 0.75f64.sqrt() / 24.;
        let err = areas
            .iter()
            .map(|a| (a / reference - 1.).abs())
            .fold(0., f64::max);
        assert!(err < 0.01 && err < old);
        old = err;
        assert!((r(6, &p, 0.)[0] / r(6, &p, PI)[0] - 3.).abs() < 0.03);
    }
}
#[test]
fn divergence() {
    let t = 2.;
    assert_eq!(r(7, &[0., 2., 1.], 20.)[0], 0.);
    let coarse = r(7, &[0.01f64.to_radians(), 2., 1.], t);
    let fine = r(7, &[0.01f64.to_radians(), 2., 2.], t);
    assert!((coarse[0] - fine[0]).abs() < 0.00001);
    for m in [1., 2.] {
        println!(
            "MEC07 steps {m} {:?}",
            r(7, &[0.01f64.to_radians(), 2., m], 20.)
        );
    }
}
#[test]
fn attractor() {
    assert!(r(8, &[0.5, 1., 0.], 100.)[0] < 0.001);
    for m in [1., 2.] {
        let v = r(8, &[28., m, 0.], 100.);
        println!("MEC08 steps {m} {v:?}");
        assert!(v[1] > 0. && v[1] < 1.);
    }
}

#[test]
fn rolling_encoder_contact_and_latched_gate() {
    for tilt in [PI / 12., PI / 6., PI / 4.] {
        for swap in [0., 1.] {
            let frame = |tick| {
                solve(3, &[tilt, swap], spec(3).time(tick), 0)
                    .rolling
                    .unwrap()
            };
            let mut last = frame(0);
            for tick in 1..=630 {
                let now = frame(tick);
                for (u, v) in last.into_iter().zip(now) {
                    let delta = v.distance - u.distance;
                    assert!((delta - RADIUS * (v.angle - u.angle)).abs() < 1e-12);
                    assert!(v.contact_speed().abs() < 1e-12);
                    assert!(
                        (v.translation + v.rotation - G * tilt.sin() * v.distance).abs() < 1e-12
                    );
                    if u.arrival.is_some() {
                        assert_eq!(u, v);
                        assert_eq!(v.omega, 0.);
                        assert!(v.meter_speed > 0.);
                    } else if v.arrival.is_none() {
                        assert!((delta * 300. - 0.5 * (v.speed + u.speed)).abs() < 1e-12);
                        let mut slip = v;
                        slip.omega *= 0.75;
                        assert!(slip.contact_speed() > 0.);
                    }
                }
                last = now;
            }
            assert!(last.iter().all(|w| w.arrival.is_some()));
        }
    }
}

#[test]
fn original_mechanics_archives_are_validated_without_replacing_samples() {
    for index in [1, 2] {
        let mut r = Recipe::new(index, 22, protocol::Source::Headless).unwrap();
        r.tick = 900;
        r.measure().unwrap();
        if index == 1 {
            r.params.pop();
            r.units.pop();
        } else {
            let data = &mut r.samples[0].readings;
            data.truncate(data.iter().position(|q| q.0 == "接触点速度").unwrap() + 1);
        }
        let restore = |r: &Recipe| Recipe::restore(&serde_json::to_string(r).unwrap());
        assert_eq!(restore(&r).unwrap().samples, r.samples);
        r.samples[0].readings[0].1 += 1.;
        assert!(restore(&r).is_err());
    }
}
