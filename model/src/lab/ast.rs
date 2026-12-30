//! Synthetic observations use SI internally, with wavelength in nm and date in days in the spectrometer.
use super::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
const DAY: f64 = 86400.;
const YEAR: f64 = 365.25 * DAY;
const C: f64 = 299792458.;
const G: f64 = 6.67430e-11;
const AU: f64 = 149597870700.;
const PC: f64 = AU * 648000. / PI;
const PERIOD: f64 = 10. * DAY;
const SOLAR_R: f64 = 695700000.;
const SIGMA: f64 = 5.670374419e-8;
#[cfg(test)]
mod tests {
    use super::*;
    fn r(f: &Frame, k: &str) -> f64 {
        f.readings.iter().find(|a| a.0 == k).unwrap().1
    }
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * b.abs().max(1.), "{a} vs {b}");
    }
    #[test]
    fn ast_01() {
        let a = solve(1, &[PI / 6., 30000., 1., 0.], 2. * PERIOD, 0);
        let b = solve(1, &[FRAC_PI_2, 15000., 1., 0.], 2. * PERIOD, 0);
        let mut peaks = vec![];
        let mut first = f64::NEG_INFINITY;
        let mut second = f64::NEG_INFINITY;
        for j in 0..160 {
            let t = j as f64 * 10800.;
            let x = solve(1, &[PI / 6., 30000., 0., 0.], t, 0);
            let y = solve(1, &[FRAC_PI_2, 15000., 0., 0.], t, 0);
            if j % 40 == 20 {
                assert!(!x.readings.iter().any(|v| v.0 == "波长一"));
                continue;
            }
            let speed = |f: &Frame, k| C * (r(f, k) - 500.) / 500.;
            let u = speed(&x, "波长一");
            let v = speed(&x, "波长二");
            assert!(
                (u - speed(&y, "波长一")).abs() <= 10. && (v - speed(&y, "波长二")).abs() <= 10.
            );
            if u > 14999. {
                peaks.push(t);
            }
            first = first.max(u);
            second = second.max(v);
        }
        assert_eq!(peaks.len(), 2);
        assert!(((peaks[1] - peaks[0]) / 864000. - 1.).abs() < 0.001);
        assert!((first / 15000. - 1.).abs() <= 0.001 && (second / 30000. - 1.).abs() <= 0.001);
        near(first / second, 0.5);
        near(r(&a, "总质量") / r(&b, "总质量"), 8.);
        let zero = solve(1, &[0., 30000., 1., 0.], 2. * PERIOD, 0);
        assert!(
            !zero
                .readings
                .iter()
                .any(|v| v.0 == "质量比" || v.0 == "投影质量")
        );
    }
    #[test]
    fn ast_02() {
        let loss = |b| r(&solve(2, &[b, 0.1], 3600., 0), "降幅");
        near(loss(0.), 0.01);
        near(loss(1.2), 0.);
        assert!(loss(1.) > 0.0048 && loss(1.) < 0.005);
    }
    #[test]
    fn ast_03() {
        for scale in [1., 3.] {
            let x = |t| r(&solve(3, &[10. * PC, scale], t, 0), "角位置");
            near(x(0.) - x(YEAR / 2.), 0.2);
        }
    }
    #[test]
    fn ast_04() {
        let f = |t| solve(4, &[0.5, 0., 0.], t, 0);
        near(r(&f(0.), "速率") / r(&f(YEAR / 2.), "速率"), 3.);
        for j in 0..24 {
            let a = r(&f((j as f64 + 1.) * YEAR / 24.), "最新扫面");
            near(a, PI * AU * AU * 0.75f64.sqrt() / 24.);
        }
    }
    #[test]
    fn ast_05() {
        let star = |t, a| solve(5, &[t, a, 1.], 1., 0);
        let a = star(4000., SOLAR_R);
        assert!((r(&a, "峰波长") * 4000. - 2.897771955e-3).abs() < 1e-9);
        let b = star(8000., SOLAR_R / 4.);
        near(r(&a, "光度"), r(&b, "光度"));
        near(r(&a, "峰波长") / r(&b, "峰波长"), 2.);
        near(r(&star(4000., SOLAR_R * 2.), "光度") / r(&a, "光度"), 4.);
    }
    #[test]
    fn ast_06() {
        let v = |m, x| r(&solve(6, &[m, x], 0., 0), "圆周速度");
        near(v(0., 1.), v(1., 1.));
        near(v(1., 0.25), v(1., 1.));
        near(v(0., 0.25) / v(1., 0.25), 2.);
    }
    #[test]
    fn ast_07() {
        let f = |i, q| solve(7, &[i, q], 1e16, 0);
        near(r(&f(0., 1.), "拟合斜率"), r(&f(1., 1.), "拟合斜率"));
        near(r(&f(0., 0.), "拟合斜率"), 0.);
    }
    #[test]
    fn ast_08() {
        let a = solve(8, &[2., 2.725], 0., 0);
        let b = solve(8, &[2., 2.725], 1e17, 0);
        near(r(&b, "峰波长") / r(&a, "峰波长"), 2.);
        near(r(&a, "温度") / r(&b, "温度"), 2.);
    }
}
pub fn spec(n: u8) -> Spec {
    match n {
        1 => Spec::new(
            vec![
                param("倾角", "rad", 0., FRAC_PI_2, PI / 6., PI / 12.),
                param("轨速一", "m/s", 15000., 30000., 30000., 1500.),
                param("揭开轨道", "1", 0., 1., 0., 1.),
                param("交点换线", "1", 0., 1., 0., 1.),
            ],
            2. * PERIOD,
            "用峰谷估质量比，倾角未知能称重吗",
            "双线圆轨道，静止线500nm，80点每周",
        ),
        2 => Spec::new(
            vec![
                param("掠距比", "1", 0., 1.5, 0., 0.1),
                param("半径比", "1", 0.05, 0.3, 0.1, 0.05),
            ],
            7200.,
            "用擦边凌星复核第一次半径估计",
            "均匀恒星盘，暗行星匀速横穿",
        ),
        3 => Spec::new(
            vec![
                param("距离", "m", 5. * PC, 30. * PC, 10. * PC, PC),
                param("角放大", "1", 1., 3., 1., 0.5),
            ],
            YEAR,
            "半年角差是全年视差吗",
            "极向近星，忽略自行和光行差",
        ),
        4 => Spec::new(
            vec![
                param("偏心率", "1", 0., 0.8, 0.5, 0.1),
                param("扇面", "1", 0., 23., 0., 1.),
                param("叠放", "1", 0., 1., 0., 1.),
            ],
            YEAR,
            "哪片扇面用时更久",
            "开普勒轨道，半长轴1天文单位",
        ),
        5 => Spec::new(
            vec![
                param("温度", "K", 3000., 12000., 6000., 500.),
                param(
                    "半径",
                    "m",
                    SOLAR_R / 4.,
                    2. * SOLAR_R,
                    SOLAR_R,
                    SOLAR_R / 4.,
                ),
                param("锁曝光", "1", 0., 1., 1., 1.),
            ],
            6.,
            "同光度下升温两倍，半径如何变",
            "黑体合成谱，伪彩超出屏幕色域",
        ),
        6 => Spec::new(
            vec![
                param("延展分布", "1", 0., 1., 0., 1.),
                param("半径比", "1", 0.2, 1., 1., 0.05),
            ],
            5e14,
            "两条曲线在外缘相等能证明同分布吗",
            "球对称圆轨道，外径尺度10kpc",
        ),
        7 => Spec::new(
            vec![
                param("观测者", "1", -1., 1., 0., 1.),
                param("膨胀", "1", 0., 1., 1., 1.),
            ],
            5e16,
            "换一个原点再拟合，存在中心吗",
            "同一时刻的空间切片，无本动速度",
        ),
        8 => Spec::new(
            vec![
                param("最终尺度比", "1", 1., 4., 2., 0.25),
                param("初温", "K", 2., 10., 2.725, 0.025),
            ],
            1e17,
            "用峰位与温度分别推回尺度比",
            "均匀背景，合成黑体谱为伪彩示意",
        ),
        _ => unreachable!(),
    }
}
fn plot(f: &mut Frame, n: usize, col: u32, g: impl Fn(f64) -> Point) {
    let mut a = g(0.);
    for i in 1..=n {
        let b = g(i as f64 / n as f64);
        f.line(a, b, col);
        a = b;
    }
}
fn binary_phase(j:usize)->f64{
    TAU * j as f64 / 80.
}
/// Wavelength pair at one acquisition date, before applying either tracking
/// hypothesis. A coincidence must not be assigned to an individual star.
pub fn wavelengths(p:&[f64],j:usize)->[f64;2] {
    let rv=p[1]*p[0].sin()*binary_phase(j).cos();
    [500.*(1.+rv/C),500.*(1.-2.*rv/C)]
}
fn binary(f: &mut Frame, p: &[f64], t: f64) {
    let (inc, v, reveal, swap) = (p[0], p[1], p[2] > 0.5, p[3] > 0.5);
    let n = ((t * 80. / PERIOD + 1e-10).floor() as usize).min(159);
    let waves = |j:usize| wavelengths(p,j);
    let mut series: [Vec<(usize, f64)>; 2] = Default::default();
    let mut mixed = 0;
    let chart = |j: usize, w: f64| [0.48 + 3.9 * (w - 500.), -0.53 + j as f64 * 0.0066, 0.];
    let mut epochs = vec![];
    for j in 0..=n {
        let [a, b] = waves(j);
        if (a - b).abs() < 1e-10 {
            mixed += 1;
            let c = chart(j, a);
            f.line([c[0] - 0.012, c[1], 0.], [c[0] + 0.012, c[1], 0.], WHITE);
            continue;
        }
        let mut data = [a, b];
        if swap && a < b {
            data.swap(0, 1)
        }
        for (i, w) in data.into_iter().enumerate() {
            let pt = chart(j, w);
            if let Some(&(h, prev)) = series[i].last() {
                if i == 0 || j % 3 != 0 {
                    f.line(chart(h, prev), pt, if i == 0 { MINT } else { GOLD });
                }
            }
            series[i].push((j, w));
            if j == n {
                f.ball(pt, 0.022, if i == 0 { MINT } else { GOLD });
                f.read(["波长一", "波长二"][i], w, "nm");
                f.read(["视速一", "视速二"][i], C * (w / 500. - 1.), "m/s");
            }
        }
        if j > 0 && (a - waves(0)[0]).abs() < 1e-11 && (a - waves(j - 1)[0]).abs() > 1e-11 {
            epochs.push(j);
        }
    }
    f.read("谱点", n as f64, "1");
    f.read("日期", n as f64 / 8., "d");
    f.read("混合点", mixed as f64, "1");
    if series[0].is_empty() {
        f.note = "全程未分辨，质量比不可辨识";
    } else if (waves(n)[0] - waves(n)[1]).abs() < 1e-10 {
        f.note = "双线重合，保留缺测";
    }
    if !epochs.is_empty() && !series[0].is_empty() {
        let k = series.map(|row| {
            let (min, max) = row
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (_, w)| {
                    (a.min(*w), b.max(*w))
                });
            C * (max - min) / 1000.
        });
        let period = epochs[0] as f64 * 10800.;
        f.read("周期", period, "s");
        f.read("半幅一", k[0], "m/s");
        f.read("半幅二", k[1], "m/s");
        if !swap {
            f.read("质量比", k[0] / k[1], "1");
            let projected = period * (k[0] + k[1]).powi(3) / (TAU * G);
            f.read("投影质量", projected, "kg");
            if reveal {
                f.read("总质量", projected / inc.sin().powi(3), "kg");
            }
        } else {
            f.note = "换线假设未验证，暂不反演";
        }
    }
    let pivot = [-0.51, 0., 0.];
    f.ball(pivot, 0.024, WHITE);
    f.handle(pivot, 2);
    f.handle([0.48, 0., 0.], 0);
    let [first,second]=waves(n);
    for (j,w) in [first,second].into_iter().enumerate() {
        if j==1 && (first-second).abs()<1e-10 { continue; }
        let x=-0.5+3.9*(w-500.);
        f.line([x,0.43,0.],[x,0.57,0.],MINT);
    }
    if reveal {
        for (s, col) in [(1., MINT), (-2., GOLD)] {
            let d = s * 0.19 * v / 30000.;
            let orbit = |q: f64| {
                [
                    -0.51 + d * q.cos(),
                    d * q.sin() * inc.cos(),
                    -d * q.sin() * inc.sin(),
                ]
            };
            plot(f, 64, col, |u| orbit(TAU * u));
            let pt = orbit(binary_phase(n));
            f.ball(pt, 0.027, col);
            f.handle(pt, 0);
            let (sin,cos)=binary_phase(n).sin_cos();
            let scale=0.56*d;
            let velocity=[pt[0]-scale*sin,pt[1]+scale*cos*inc.cos(),pt[2]-scale*cos*inc.sin()];
            let projection=[pt[0],pt[1],velocity[2]];
            f.line(pt,velocity,BLUE);
            f.line(velocity,projection,PINK);
            f.line(pt,projection,col);
        }
        f.read("间距", 3. * v * PERIOD / TAU, "m");
    }
}
fn transit(f: &mut Frame, p: &[f64], t: f64) {
    let (b, r) = (p[0], p[1]);
    let u = t / 7200.;
    let loss = |u: f64| {
        let d = (3. * u - 1.5).hypot(b);
        if d <= 1. - r {
            r * r
        } else if d >= 1. + r {
            0.
        } else {
            let a = (1. + d * d - r * r) / (2. * d);
            let c = (d - a) / r;
            (a.clamp(-1., 1.).acos() + r * r * c.clamp(-1., 1.).acos()
                - d * (1. - a * a).max(0.).sqrt())
                / PI
        }
    };
    let pt = |u: f64| [-0.48 + 0.3 * (3. * u - 1.5), 0.3 * b, 0.32];
    f.ball([-0.48, 0., 0.], 0.3, GOLD);
    f.ball(pt(u), r * 0.3, 0x152b49);
    f.handle(pt(u), 0);
    let light = |q: f64| [0.07 + 0.83 * q, 0.26 - loss(q) * 8., 0.];
    plot(f, 120, BLUE, light);
    f.ball(light(u), 0.019, MINT);
    f.handle(light(0.5), 1);
    f.read("降幅", loss(u), "1");
    f.read("通量", 1. - loss(u), "1");
    f.read("中心距", b.hypot(3. * u - 1.5), "R");
}
fn parallax(f: &mut Frame, p: &[f64], t: f64) {
    let shift = (AU / p[0]).atan() * 648000. / PI;
    let angle = TAU * t / YEAR;
    let orbit = |q: f64| [-0.47 + 0.32 * q.cos(), 0.32 * q.sin(), 0.3];
    let a = orbit(angle);
    let b = orbit(angle + PI);
    let star = [-0.47, 0., -0.48];
    f.ball(a, 0.025, MINT);
    f.ball(b, 0.017, BLUE);
    f.ball(star, 0.021, GOLD);
    f.handle(star, 0);
    f.line(a, b, WHITE);
    f.line(a, star, MINT);
    f.line(b, star, BLUE);
    let sky = |q: f64| {
        [
            0.46 + 0.67 * p[1] * shift * q.cos(),
            0.67 * p[1] * shift * q.sin(),
            0.,
        ]
    };
    plot(f, 48, BLUE, |u| sky(TAU * u));
    plot(f, 48, WHITE, |u| orbit(TAU * u));
    for (pt, col) in [(sky(angle), MINT), (sky(angle + PI), BLUE)] {
        f.ball(pt, 0.019, col);
    }
    f.handle(sky(angle), 1);
    f.read("角位置", shift * angle.cos(), "arcsec");
    f.read("年视差", shift, "arcsec");
    f.read("距离", p[0] / PC, "pc");
    f.read("角放大", p[1], "1");
}
pub fn anomaly(e: f64, u: f64) -> f64 {
    let m = TAU * u;
    let mut x = m;
    for _ in 0..12 {
        x -= (x - e * x.sin() - m) / (1. - e * x.cos());
    }
    x
}
fn orbit(f: &mut Frame, p: &[f64], t: f64) {
    let e = p[0];
    let b = (1. - e * e).sqrt();
    let anomaly = |u| anomaly(e, u);
    let pt = |u: f64| {
        let q = anomaly(u);
        [0.42 * q.cos() - 0.41, 0.42 * b * q.sin(), 0.]
    };
    let origin = [0.42 * e - 0.41, 0., 0.];
    let u = t / YEAR;
    plot(f, 128, BLUE, pt);
    f.ball(origin, 0.025, GOLD);
    f.ball(pt(u), 0.02, MINT);
    f.handle(pt(u), 0);
    f.line(origin, pt(u), PINK);
    let sectors = ((u * 24. + 1e-10).floor() as usize).min(24);
    for i in 0..sectors {
        f.line(origin, pt(i as f64 / 24.), WHITE);
    }
    let selected = (p[1] as usize).min(sectors.saturating_sub(1));
    if sectors > 0 {
        for i in (0..sectors).filter(|&i| i == selected || i == sectors - 1) {
            let a = i as f64 / 24.;
            let end = (i + 1) as f64 / 24.;
            let phase = if p[2] > 0.5 {
                let d = pt(a);
                (d[1] - origin[1]).atan2(d[0] - origin[0])
            } else {
                0.
            };
            let slice = |s: f64| {
                let d = pt(a + (end - a) * s);
                let (x, y) = (d[0] - origin[0], d[1] - origin[1]);
                [
                    0.13 + x * phase.cos() + y * phase.sin(),
                    -x * phase.sin() + y * phase.cos(),
                    0.,
                ]
            };
            let col = if i == selected { MINT } else { GOLD };
            plot(f, 20, col, slice);
            f.line([0.13, 0., 0.], slice(0.), col);
            f.line([0.13, 0., 0.], slice(1.), col);
            f.handle(slice(0.5), 1);
            let area = |x: f64| 0.5 * AU * AU * b * (x - e * x.sin());
            f.read(
                if i == selected && selected != sectors - 1 {
                    "选中扫面"
                } else {
                    "最新扫面"
                },
                area(anomaly(end)) - area(anomaly(a)),
                "m^2",
            );
        }
    }
    f.read(
        "速率",
        TAU * AU / YEAR * ((1. + e * anomaly(u).cos()) / (1. - e * anomaly(u).cos())).sqrt(),
        "m/s",
    );
    f.read("完整片数", sectors as f64, "1");
}

// Maximize Planck's B_lambda without a preloaded peak or Wien constant.
fn blackbody(f: &mut Frame, temp: f64, t: f64, exposure: f64) {
    let intensity = |x: f64| 1. / (x.powi(5) * (0.01438776877 / (x * temp)).exp_m1());
    // At the stationary point, x = hc/(lambda*kT) satisfies
    // 5*(1-exp(-x)) = x. Bracket the nonzero root on the decreasing
    // branch. Comparing adjacent intensities loses sqrt(epsilon) at a peak.
    let (mut lo, mut hi) = (4.0_f64, 6.0_f64);
    for _ in 0..55 {
        let x = (lo + hi) * 0.5;
        if -5. * (-x).exp_m1() > x {
            lo = x;
        } else {
            hi = x;
        }
    }
    let peak = 0.01438776877 / (0.5 * (lo + hi) * temp);
    let pt = |u: f64| {
        [
            0.06 + u * 0.84,
            -0.4 + 0.82 * (exposure * intensity((0.15 + u * 4.) * peak) / intensity(peak)).min(1.),
            0.,
        ]
    };
    plot(f, 80, BLUE, pt);
    f.ball(pt((1. - 0.15) / 4.), 0.025, GOLD);
    f.ball(pt(t), 0.017, MINT);
    f.read("峰波长", peak, "m");
    f.read("温度", temp, "K");
    f.read("扫谱波长", (0.15 + t * 4.) * peak, "m");
}
fn star(f: &mut Frame, p: &[f64], t: f64) {
    let (temp, r) = (p[0], p[1]);
    let l = 4. * PI * r * r * SIGMA * temp.powi(4);
    let pt = [-0.45, 0.19, 0.];
    f.ball(
        pt,
        0.14 * r / SOLAR_R,
        if temp >= 6000. { BLUE } else { GOLD },
    );
    f.handle(pt, 1);
    let hr = [
        -0.09 - 0.78 * (temp - 3000.) / 9000.,
        -0.52 + 0.065 * (l.log10() - 24.),
        0.,
    ];
    f.line([-0.9, -0.54, 0.], [-0.06, -0.54, 0.], BLUE);
    f.ball(hr, 0.021, MINT);
    f.handle(hr, 0);
    blackbody(
        f,
        temp,
        t / 6.,
        if p[2] > 0.5 {
            (temp / 12000.).powi(5) * (r / (2. * SOLAR_R)).powi(2)
        } else {
            1.
        },
    );
    f.read("光度", l, "W");
}
fn mass(f: &mut Frame, p: &[f64], t: f64) {
    let edge = 10000. * PC;
    let model = |x: f64| 200000f64.powi(2) * edge / G * if p[0] > 0.5 { x } else { 1. };
    let velocity = |x: f64| (G * model(x) / (x * edge)).sqrt();
    let pt = |x: f64, time: f64| {
        let q = time * velocity(x) / (x * edge);
        [
            -0.5 + 0.39 * x * q.cos(),
            0.32 * x * q.sin(),
            0.16 * x * q.sin(),
        ]
    };
    let chart = |x: f64| [0.05 + 0.87 * x, velocity(x) / 500000. - 0.46, 0.];
    for i in 1..=5 {
        let x = i as f64 * 0.2;
        f.ball(pt(x, t), 0.017, GOLD);
        plot(f, 32, BLUE, |q| pt(x, q * t));
    }
    plot(f, 60, MINT, |q| chart(0.2 + q * 0.8));
    plot(f, 60, GOLD, |q| {
        [0.05 + 0.87 * q, model(q) / model(1.) * 0.9 - 0.46, 0.]
    });
    f.ball(chart(p[1]), 0.022, WHITE);
    f.handle(chart(p[1]), 1);
    f.handle(pt(p[1], t), 0);
    f.read("圆周速度", velocity(p[1]), "m/s");
    f.read("包围质量", model(p[1]), "kg");
    f.read("半径", edge * p[1], "m");
}
fn expansion(f: &mut Frame, p: &[f64], t: f64) {
    let h = 70. * 1000. / (1e6 * PC) * p[1];
    let scale = (h * t).exp();
    let mut dv = 0.;
    let mut dd = 0.;
    for i in -2..=2 {
        for j in -2..=2 {
            let x = i as f64 - p[0];
            let y = j as f64;
            let pos = |a: f64| [-0.47 + 0.114 * x * a, 0.114 * y * a, 0.];
            let r = x.hypot(y);
            let d = r * 1e6 * PC * scale;
            let velocity = r * 1e6 * PC * h * scale;
            f.line(pos(1.), pos(scale), BLUE);
            f.ball(pos(scale), 0.016, if r == 0. { GOLD } else { MINT });
            f.ball(
                [0.08 + d / (5e6 * PC), -0.44 + velocity / 400000., 0.],
                0.014,
                GOLD,
            );
            dv += d * velocity;
            dd += d * d;
        }
    }
    f.handle([-0.47, 0., 0.], 0);
    f.read("拟合斜率", dv / dd * 1e6 * PC / 1000., "km/s/Mpc");
    f.read("尺度因子", scale, "1");
    f.read("右上共动", (2. - p[0]).hypot(2.), "Mpc");
    f.read("右上固有", (2. - p[0]).hypot(2.) * scale, "Mpc");
}
fn cmb(f: &mut Frame, p: &[f64], u: f64) {
    let ratio = 1. + u * (p[0] - 1.);
    blackbody(f, p[1] / ratio, u, 1.);
    for i in 0..7 {
        let q = i as f64 * 0.041 * ratio;
        if q < 0.43 {
            for sign in [-1., 1.] {
                let x = -0.5 + q * sign;
                f.line([x, -0.41, 0.], [x, 0.41, 0.], BLUE);
            }
        }
    }
    plot(f, 128, MINT, |x| {
        [
            -0.9 + x * 0.8,
            0.2 * (TAU * (x - 0.5) * 8. / ratio).cos(),
            0.,
        ]
    });
    f.handle([-0.5, 0.2, 0.], 0);
    f.read("红移", ratio - 1., "1");
}
pub fn solve(n: u8, p: &[f64], t: f64, _seed: u64) -> Frame {
    let mut f = Frame::default();
    match n {
        1 => binary(&mut f, p, t),
        2 => transit(&mut f, p, t),
        3 => parallax(&mut f, p, t),
        4 => orbit(&mut f, p, t),
        5 => star(&mut f, p, t),
        6 => mass(&mut f, p, t),
        7 => expansion(&mut f, p, t),
        8 => cmb(&mut f, p, t / 1e17),
        _ => unreachable!(),
    }
    f
}

/// Parallax errors are independent reported 1σ uncertainties. Accept inversion
/// only for positive values with signal-to-noise ≥ 5, and report the linearized uncertainty.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    source: String,
    version: String,
    units: [String; 3],
    stars: Vec<Star>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Star {
    id: String,
    parallax: Option<[f64; 2]>,
    temperature: Option<[f64; 2]>,
    luminosity: Option<[f64; 2]>,
}
pub fn import_star(data: &str, index: usize, hr: bool) -> anyhow::Result<serde_json::Value> {
    anyhow::ensure!(data.len() <= 8_000_000);
    let c: Catalog = serde_json::from_str(data)?;
    anyhow::ensure!(
        !c.source.trim().is_empty()
            && !c.version.trim().is_empty()
            && c.units == ["mas", "K", "W"]
            && index < c.stars.len()
            && c.stars.len() <= 20_000,
        "missing source, units or star"
    );
    let mut ids = std::collections::HashSet::new();
    for s in &c.stars {
        anyhow::ensure!(!s.id.trim().is_empty() && ids.insert(&s.id));
        for [value, sigma] in [s.parallax, s.temperature, s.luminosity]
            .into_iter()
            .flatten()
        {
            anyhow::ensure!(
                value.is_finite() && sigma > 0. && sigma.is_finite(),
                "invalid value or uncertainty"
            );
        }
    }
    let x = &c.stars[index];
    let mut f = Frame::default();
    if hr {
        if let Some(([temp, dt], [lum, dl])) = x.temperature.zip(x.luminosity) {
            anyhow::ensure!((100.0..=1e6).contains(&temp) && (1e10..1e50).contains(&lum));
            let radius = (lum / (4. * PI * SIGMA * temp.powi(4))).sqrt();
            let error = radius * (0.5 * dl / lum).hypot(2. * dt / temp);
            if (3000.0..=12000.).contains(&temp) && (SOLAR_R / 4.0..=2. * SOLAR_R).contains(&radius)
            {
                star(&mut f, &[temp, radius, 0.], 0.);
            } else {
                f.note = "超出演示图域，仅读表";
            }
            f.read("黑体半径", radius, "m");
            f.read("传播误差", error, "m");
        } else {
            f.note = "温度或光度缺测";
        }
    } else if let Some([q, dq]) = x.parallax {
        f.read("视差", q, "mas");
        f.read("标准差", dq, "mas");
        if q > 0. && q >= 5. * dq {
            let pc = 1000. / q;
            if (5.0..=30.).contains(&pc) {
                parallax(&mut f, &[pc * PC, 1.], 0.);
            } else {
                f.read("距离", pc, "pc");
                f.note = "超出演示图域，仅读表";
            }
            f.read("传播误差", pc * dq / q, "pc");
        } else {
            f.note = "非正或低信噪视差，禁止直接取倒数";
        }
    } else {
        f.note = "视差缺测";
    }
    anyhow::ensure!(f.readings.iter().all(|r| r.1.is_finite()));
    Ok(
        serde_json::json!({"source":c.source,"version":c.version,"id":x.id,"temperature_K":x.temperature,"luminosity_W":x.luminosity,"parallax_mas":x.parallax,"frame":f}),
    )
}
#[test]
fn star_source() {
    let data = r#"{"source":"synthetic","version":"1","units":["mas","K","W"],"stars":[{"id":"A","parallax":[100,1]}]}"#;
    let record = import_star(data, 0, false).unwrap();
    let obs = &record["frame"]["readings"];
    let value = |k: &str| &obs.as_array().unwrap().iter().find(|r| r[0] == k).unwrap()[1];
    assert_eq!(value("距离"), 10.);
    assert_eq!(value("传播误差"), 0.1);
    assert_eq!(
        import_star(&data.replace("100,1", "-1,1"), 0, false).unwrap()["frame"]["readings"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(import_star(&data.replace("mas", "arcsec"), 0, false).is_err());
}
