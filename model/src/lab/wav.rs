//! WAV-01..08. All oscillations use the experiment clock. Distances in m,
//! angles in radians, phase advances toward +x for cos(kx - wt).
use super::*;
use std::f64::consts::{PI, TAU};

// Steady illumination. The two virtual level sensors sample exactly 256
// times at f*128 ending at the cursor, with no duplicate right endpoint.
fn sources(x: f64, z: f64, p: &[f64]) -> Option<[(f64, f64); 2]> {
    let r1 = (x - p[1]).hypot(z);
    let r2 = (x - p[2]).hypot(z);
    if r1.min(r2) < 0.06 {
        return None;
    }
    Some([
        ((0.30 / r1).sqrt(), TAU * r1 / 0.12),
        ((0.30 / r2).sqrt(), TAU * r2 / 0.12 + p[0]),
    ])
}

fn level(w: &[(f64, f64); 2], t: f64) -> [f64; 3] {
    let [a, b] = w.map(|(amp, phase)| amp * (phase - TAU * 3.6 * t).cos());
    [a, b, a + b]
}

fn amplitude(w: &[(f64, f64); 2], t: f64) -> [(f64, f64); 3] {
    let mut bounds = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for tick in 0..256 {
        let y = level(w, t - f64::from(tick) / (128. * 3.6));
        for (v, (lo, hi)) in y.into_iter().zip(&mut bounds) {
            *lo = lo.min(v);
            *hi = hi.max(v);
        }
    }
    bounds
}

/// Simultaneous probes along the bisector, using exactly the sensor's
/// two-period window. Missing near-field locations are never zero-filled.
pub fn bisector(p: &[f64], t: f64) -> Vec<(f64, f64, f64)> {
    let mid = (p[1] + p[2]) * 0.5;
    (5..=25)
        .filter_map(|i| {
            let z = i as f64 * 0.02;
            let wave = sources(mid, z, p)?;
            let [(a, b), _, (c, d)] = amplitude(&wave, t);
            Some((z, (d - c) / 2., (d - c) / (b - a)))
        })
        .collect()
}

/// Amplitudes registered by the 20 mm sensor grid below the tank. Each
/// element takes the same 256 samples as the movable probe. Factor the common
/// clock out of the spatial phases to avoid a trig call per pixel per tick.
pub fn level_map(p: &[f64], t: f64) -> [[f64; 31]; 21] {
    let phases: [_; 256] =
        std::array::from_fn(|i| (TAU * 3.6 * (t - i as f64 / (128. * 3.6))).sin_cos());
    std::array::from_fn(|j| {
        std::array::from_fn(|i| {
            // The entire grid lies at z >= 10 cm, beyond both source masks.
            let w = sources((i as f64 - 15.) * 0.02, (j + 5) as f64 * 0.02, p).unwrap();
            let [(a, u), (b, v)] = w;
            let x = a * u.cos() + b * v.cos();
            let y = a * u.sin() + b * v.sin();
            let mut hi = f64::NEG_INFINITY;
            let mut lo = f64::INFINITY;
            for &(s, c) in &phases {
                let h = x * c + y * s;
                hi = hi.max(h);
                lo = lo.min(h);
            }
            (hi - lo) * 0.5
        })
    })
}

fn beam(theta: f64, p: &[f64]) -> f64 {
    let phase = TAU * p[1] * theta.sin() - p[0];
    let mut r = 0.;
    let mut i = 0.;
    let mut m = 0.;
    for j in 0..8 {
        if p[2] as i32 == j + 1 {
            continue;
        }
        let (s, c) = (f64::from(j) * phase).sin_cos();
        r += c;
        i += s;
        m += 1.;
    }
    r.hypot(i) / m
}
#[cfg(test)]
mod tests {
    use super::*;
    fn obs(n: u8, adjust: &[(usize, f64)], t: f64) -> Vec<f64> {
        let mut p = spec(n).defaults();
        for &(k, v) in adjust {
            p[k] = v;
        }
        let f = solve(n, &p, t, 0);
        println!("WAV-{n:02} {p:?} {t} {:?}", f.readings);
        f.readings.into_iter().map(|r| r.1).collect()
    }
    #[test]
    fn water() {
        let a = obs(1, &[], 0.);
        let b = obs(1, &[(0, PI)], 0.);
        assert!((a[0] / a[1] - 2.).abs() < 0.01 && b[0] / b[1] < 0.01);
        assert!(obs(1, &[(0, PI), (3, 0.025)], 0.)[0] > 0.1);
        let zero = obs(1, &[], (0.12f64.hypot(0.30) / 0.12 - 0.25) / 3.6);
        assert!(zero[3].abs() < 1e-10 && zero[0] > 1.);
        let mut p = spec(1).defaults();
        p[1] = -0.22;
        let a = bisector(&p, 0.12);
        assert_eq!(a.len(), 21);
        assert!(a.iter().all(|v| (v.2 - 2.).abs() < 0.01));
        p[0] = PI;
        assert!(bisector(&p, 0.12).iter().all(|v| v.2 < 0.01));
        for phase in [0., PI, 0.73] {
            p[0] = phase;
            let grid = level_map(&p, 0.123);
            for (j, i) in [(0, 0), (10, 15), (20, 30)] {
                let w = sources((i as f64 - 15.) * 0.02, (j + 5) as f64 * 0.02, &p).unwrap();
                let (lo, hi) = amplitude(&w, 0.123)[2];
                assert!((grid[j][i] - (hi - lo) / 2.).abs() < 1e-12);
            }
        }
    }
    #[test]
    fn reflection() {
        for end in [0., 1.] {
            let a = obs(2, &[(0, end)], 0.5);
            let b = obs(2, &[(0, end)], 1.5);
            assert!((a[0].abs() - b[1].abs()).abs() < 0.02);
            assert_eq!(a[0].signum() * b[1].signum(), end * 2. - 1.);
            let c = obs(2, &[(0, end)], 0.95);
            assert!(c[2 + end as usize].abs() < 1e-9);
        }
    }
    #[test]
    fn standing() {
        for x in [1. / 3., 2. / 3.] {
            assert!(obs(3, &[(2, x)], 0.)[1].abs() < 0.01);
        }
        assert!((obs(3, &[(0, 4.)], 0.)[0] / obs(3, &[], 0.)[0] - 2.).abs() < 0.01);
    }
    #[test]
    fn tube() {
        let a = obs(4, &[], 0.);
        let b = obs(4, &[(0, 1.)], 0.);
        assert!((a[0] - 170.).abs() < 1.7 && (b[0] - 85.).abs() < 0.85);
        assert_eq!((a[1] / a[0], b[1] / b[0]), (2., 3.));
        assert!(b[2].abs() > 0.99 && b[3].abs() < 1e-9);
        // p = -ρc² ∂ξ/∂x. At the open left end the pressure decreases
        // toward the centre, so ξ is negative at t=0 and flips at T/2.
        for (t, sign) in [(0., -1.), (1. / 340., 1.)] {
            let frame = solve(4, &spec(4).defaults(), t, 0);
            let trace = frame.lines.iter().find(|l| l.2 == GOLD).unwrap().0;
            let measured = frame.readings[3].1;
            assert!((measured - sign * 1e6 / (1.2 * 340. * TAU * 170.)).abs() < 1e-9);
            assert!((frame.balls[0].0[0] + 0.43 - 0.024 * sign).abs() < 1e-9);
            assert!((trace[1] + 0.42 - 0.12 * sign).abs() < 1e-9);
        }
    }
    #[test]
    fn doppler() {
        let a = obs(5, &[], 0.);
        let b = obs(5, &[(0, -68.)], 0.);
        assert!((a[0] / a[2] - 1.25).abs() < 0.01 && (a[1] / a[2] - 5. / 6.).abs() < 0.008);
        assert!((a[0] - b[1]).abs() < 1e-9);
        let mut p = spec(5).defaults();
        p[2] = 1.;
        let left = arrival(&p, 3., -1.);
        let right = arrival(&p, 3., 1.);
        assert!(right < left);
        assert!(solve(5, &p, right - 1e-7, 0).readings.len() == 9);
        let turn = solve(5, &p, right + 1e-7, 0);
        assert_eq!(turn.readings.len(), 10);
        assert!((turn.readings[9].1 - 40. * 5. / 6.).abs() < 1e-9);
        assert!((solve(5, &p, left, 0).readings[10].1 - 50.).abs() < 1e-9);
        assert!((acoustic_position(&p, 0.05) - 3.4).abs() < 1e-12);
    }
    #[test]
    fn beats() {
        let a = obs(6, &[], 0.);
        let b = obs(6, &[], 0.5);
        assert!((a[0] - b[0]).abs() < 1e-9 && obs(6, &[], 0.25)[0] < 1e-9);
        assert!(obs(6, &[(0, 0.), (1, PI)], 0.2)[0] < 1e-9);
    }
    #[test]
    fn group() {
        let a = obs(7, &[], 1.);
        let b = obs(7, &[(2, 1.)], 1.);
        assert!((0.48..=0.52).contains(&(a[0] / a[1])) && (b[0] - b[1]).abs() < 1e-9);
    }
    #[test]
    fn array() {
        let mut p = spec(8).defaults();
        assert!(obs(8, &[], 0.)[0].abs() < PI / 180.);
        for q in -90..=90 {
            let th = (q as f64).to_radians();
            p[0] = PI * 0.5;
            let l = beam(th, &p);
            p[0] = -p[0];
            assert!((l - beam(-th, &p)).abs() < 1e-9);
        }
        p[1] = 1.;
        p[0] = 0.;
        assert!((beam(PI * 0.5, &p) - beam(0., &p)).abs() < 1e-9);
    }
}

pub fn spec(n: u8) -> Spec {
    let phase = || param("相位", "rad", 0., TAU, 0., PI / 12.);
    let toggle = |s| param(s, "1", 0., 1., 0., 1.);
    let probe = |x| param("探针位置比", "1", 0., 1., x, 1. / 60.);
    match n {
        1 => Spec::new(
            vec![
                phase(),
                param("左源", "m", -0.3, -0.06, -0.12, 0.02),
                param("右源", "m", 0.06, 0.3, 0.12, 0.02),
                param("探针横坐标", "m", -0.3, 0.3, 0., 0.005),
                param("探针纵坐标", "m", 0.1, 0.5, 0.3, 0.02),
                param("波面分层", "1", 0., 2., 0., 1.),
            ],
            8.,
            "只转相位，怎样让探针持续静止？",
            "线性圆波，源心六厘米内屏蔽",
        ),
        2 => Spec::new(
            vec![toggle("自由端"), probe(0.5)],
            2.,
            "用反射符号和往返时差辨边界与波速",
            "无耗散细绳，波速一米每秒",
        ),
        3 => Spec::new(
            vec![
                param("张力", "N", 1., 9., 1., 0.5),
                param("模态", "1", 1., 5., 3., 1.),
                probe(0.5),
                param("弦长", "m", 0.8, 2., 1., 0.1),
            ],
            5.,
            "用三个峰的间距反算波速，再改弦长",
            "理想弦，线密度一千克每米",
        ),
        4 => Spec::new(
            vec![
                toggle("封左端"),
                probe(0.),
                param("管长", "m", 0.5, 2., 1., 0.1),
            ],
            0.1,
            "根据最低两峰判断管型",
            "平面波，无端修正，声速340米每秒",
        ),
        5 => Spec::new(
            vec![
                param("源速度", "m/s", -102., 102., 68., 17.),
                param("源频率", "Hz", 20., 80., 40., 5.),
                toggle("第三次发射后折返"),
                param("左探头距离", "m", 22., 30., 28., 1.),
                param("右探头距离", "m", 22., 30., 28., 1.),
            ],
            0.2,
            "用两侧到达时差推断运动方向",
            "无反射，静止介质，声速340米每秒",
        ),
        6 => Spec::new(
            vec![
                param("频差", "Hz", 0., 5., 2., 0.5),
                phase(),
                param("基频", "Hz", 8., 18., 10., 1.),
            ],
            5.,
            "从五秒包络反推频差",
            "等幅线性叠加，包络不入频谱",
        ),
        7 => Spec::new(
            vec![
                param("中心波长", "m", 0.5, 2., 1., 0.1),
                param("相对谱宽", "1", 0.01, 0.02, 0.02, 0.001),
                toggle("无色散"),
            ],
            6.,
            "追踪波峰和包络，哪个先到？",
            "窄带线性深水波，忽略表面张力",
        ),
        8 => Spec::new(
            vec![
                param("相邻相移", "rad", -PI, PI, 0., PI / 12.),
                param("间距波长比", "1", 0.25, 1.5, 0.5, 0.05),
                param("停用阵元", "1", 0., 8., 0., 1.),
                param("探针角", "rad", -PI / 2., PI / 2., 0., PI / 36.),
            ],
            5.,
            "什么间距会出现第二个强峰？",
            "等幅八元远场，无互耦与反射",
        ),
        _ => unreachable!(),
    }
}

pub(super) fn path(f: &mut Frame, n: usize, color: u32, at: impl Fn(f64) -> Point) {
    let mut a = at(0.);
    for j in 1..=n {
        let b = at(j as f64 / n as f64);
        f.line(a, b, color);
        a = b;
    }
}

/// Piecewise-uniform trajectory. At the third pulse the source turns;
/// propagation of all previously emitted wavefronts remains unchanged.
pub fn acoustic_position(p: &[f64], time: f64) -> f64 {
    p[0] * if p[2] == 0. {
        time
    } else {
        time - 2. * (time - 2. / p[1]).max(0.)
    }
}
pub fn arrival(p: &[f64], j: f64, side: f64) -> f64 {
    let time = j / p[1];
    let distance = p[if side < 0. { 3 } else { 4 }];
    time + (distance - side * acoustic_position(p, time)) / 340.
}
pub(super) fn forecast(p: &[f64], time: f64, key: &str) -> bool {
    let side = if key.starts_with('右') {
        1.
    } else if key.starts_with('左') {
        -1.
    } else {
        return false;
    };
    time < arrival(p, if key.ends_with("首达") { 0. } else { 1. }, side)
}
pub fn solve(n: u8, p: &[f64], t: f64, _seed: u64) -> Frame {
    let mut f = Frame::default();
    let k = p[0];
    let x = p[1];
    match n {
        1 => {
            let w = sources(p[3], p[4], p).unwrap();
            let bounds = amplitude(&w, t);
            let y = level(&w, t);
            for j in [2, 0, 1] {
                let (lo, hi) = bounds[j];
                f.read(["左振幅", "右振幅", "两周期振幅"][j], (hi - lo) / 2., "mm");
            }
            f.read("瞬时合成", y[2], "mm");
            f.read("瞬时左", y[0], "mm");
            f.read("瞬时右", y[1], "mm");
            f.read("合成最小", bounds[2].0, "mm");
            f.read("合成最大", bounds[2].1, "mm");
            let layer = p[5] as usize;
            for i in 0..=28 {
                let z = i as f64 * 0.02;
                let mut last = [None; 3];
                for j in -15..=15 {
                    let x = j as f64 * 0.025;
                    let Some(v) = sources(x, z, p) else {
                        last = [None; 3];
                        continue;
                    };
                    let disp = level(&v, t);
                    let (a, b) = v[0];
                    let (c, d) = v[1];
                    let env = (a * a + c * c + 2. * a * c * (b - d).cos()).max(0.).sqrt();
                    for h in 0..3 {
                        if if layer == 1 { h == 2 } else { h != 2 } {
                            continue;
                        }
                        let y = if layer == 2 { env } else { disp[h] };
                        let u = [2.2 * x, 0.07 * y + [0.23, -0.22, 0.][h], 1.6 * z - 0.43];
                        if let Some(prev) = last[h] {
                            f.line(prev, u, [BLUE, PINK, MINT][h]);
                        }
                        last[h] = Some(u);
                    }
                }
            }
            for j in 1..=2 {
                let at = [2.2 * p[j], 0., -0.43];
                f.ball(at, 0.05, if j == 1 { BLUE } else { PINK });
                f.handle(at, j);
            }
            let pin = [2.2 * p[3], y[2] * 0.07, 1.6 * p[4] - 0.43];
            f.line(pin, [pin[0], 0.39, pin[2]], WHITE);
            f.handle(pin, 3);
            let ring = [2.2 * p[2], 0.36, -0.43];
            f.handle(ring, 0);
            path(&mut f, 24, WHITE, |u| {
                [
                    ring[0] + 0.14 * (u * TAU).cos(),
                    ring[1] + 0.14 * (u * TAU).sin(),
                    ring[2],
                ]
            });
            let mut a = ring;
            for (j, (amp, phase)) in w.into_iter().enumerate() {
                let (s, c) = (phase - TAU * 3.6 * t).sin_cos();
                let b = [a[0] + amp * 0.052 * c, a[1] + amp * 0.052 * s, a[2]];
                f.line(a, b, [BLUE, PINK][j]);
                a = b;
            }
            for j in 0..3 {
                path(&mut f, 128, [BLUE, PINK, MINT][j], |u| {
                    [
                        1.5 * u - 0.75,
                        -0.44 + 0.042 * level(&w, t - (1. - u) * 2. / 3.6)[j],
                        0.52,
                    ]
                });
            }
            f.note = [
                "合成面，单帧过零不证明节点",
                "上蓝左源，下红右源，底部两周期",
                "模型振幅图，与水位共用高度刻度",
            ][layer];
        }
        2 => {
            let wave = |u: f64| (-((u - t) / 0.09).powi(2)).exp();
            let pair = |u: f64| [wave(u), (2. * k - 1.) * wave(2. - u)];
            let [a, b] = pair(x);
            f.read("入射", a, "mm");
            f.read("反射", b, "mm");
            f.read("端位移", 2. * k * wave(1.), "mm");
            f.read(
                "端斜率",
                -4. * (1. - k) * (1. - t) * wave(1.) / 0.09f64.powi(2),
                "mm/m",
            );
            f.read("往返差", 2. * (1. - x), "s");
            for i in 0..3 {
                path(&mut f, 100, [BLUE, PINK, MINT][i], |u| {
                    let [l, r] = pair(u);
                    [
                        1.6 * u - 0.8,
                        0.22 * [l, r, l + r][i],
                        -0.4 + i as f64 * 0.4,
                    ]
                });
            }
            let clamp = [0.8, 0.44 * k * wave(1.), 0.4];
            f.line([0.8, -0.4, 0.4], [0.8, 0.5, 0.4], WHITE);
            f.ball(clamp, 0.04, GOLD);
            f.handle(clamp, 0);
            f.handle([1.6 * x - 0.8, 0.22 * (a + b), 0.4], 1);
            f.note = "蓝入射，红反射，前方合成";
        }
        3 => {
            let v = k.sqrt();
            let l = p[3];
            let base = v / (2. * l);
            let wt = TAU * base * x * t;
            let amp = |u: f64| (PI * x * u).sin();
            let h = |u: f64| 0.32 * amp(u) * wt.cos();
            f.read("基频", base, "Hz");
            f.read("包络", amp(p[2]).abs(), "mm");
            f.read("波速", v, "m/s");
            f.read("探针", h(p[2]) / 0.32, "mm");
            for i in 0..3 {
                f.read(["一阶", "二阶", "三阶"][i], base * (i + 1) as f64, "Hz");
            }
            let a = l * 0.45;
            for s in [-1., 1.] {
                path(&mut f, 100, BLUE, |u| {
                    [(2. * u - 1.) * a, 0.32 * s * amp(u), 0.]
                });
                path(&mut f, 100, GOLD, |u| {
                    [
                        (2. * u - 1.) * a,
                        0.16 * (PI * x * u + s * wt).sin(),
                        s * 0.34,
                    ]
                });
            }
            path(&mut f, 100, MINT, |u| [(2. * u - 1.) * a, h(u), 0.]);
            let q = (2. * p[2] - 1.) * a;
            let r = 0.025 + 0.32 * amp(p[2]).abs();
            path(&mut f, 24, WHITE, |u| {
                [q, r * (u * TAU).sin(), r * (u * TAU).cos()]
            });
            f.handle([q, h(p[2]), 0.], 2);
            f.handle([-a, 0., 0.], 0);
            f.handle([a, 0., 0.], 3);
            for i in 0..=x as i32 {
                f.ball([(2. * i as f64 / x - 1.) * a, 0., 0.], 0.025, PINK);
            }
        }
        4 => {
            let freq = 340. / ((2. + 2. * k) * p[2]);
            let wt = TAU * freq * t;
            let phi = |u: f64| PI * (u / (1. + k) + (1. - k) * 0.5);
            f.read("基频", freq, "Hz");
            f.read("次峰", freq * (2. + k), "Hz");
            f.read("声压", phi(x).cos() * wt.cos(), "Pa");
            f.read(
                "位移",
                -phi(x).sin() * wt.cos() * 1e6 / (1.2 * 340. * TAU * freq),
                "um",
            );
            let l = 0.43 * p[2];
            for i in 0..=18 {
                let u = i as f64 / 18.;
                let z = (2. * u - 1.) * l - 0.024 * phi(u).sin() * wt.cos();
                let pressure = phi(u).cos() * wt.cos();
                let r = 0.16 + 0.08 * pressure;
                path(&mut f, 24, if pressure < 0. { PINK } else { BLUE }, |s| {
                    [z, r * (s * TAU).sin(), r * (s * TAU).cos()]
                });
                f.ball([z, 0., 0.], 0.018, WHITE);
            }
            f.handle([-l, 0., 0.], 0);
            f.handle([(2. * x - 1.) * l, 0.22, 0.], 1);
            for j in 0..=1 {
                path(&mut f, 96, [MINT, GOLD][j], |u| {
                    [
                        1.5 * u - 0.75,
                        -0.42 + 0.12 * [phi(x).cos(), -phi(x).sin()][j] * (wt + u * TAU * 2.).cos(),
                        0.32,
                    ]
                });
            }
            f.note = "声压环与轴向位移示意，忽略端修正";
        }

        5 => {
            let arrival = |j: f64, side: f64| arrival(p, j, side);
            for s in [1., -1.] {
                f.read(
                    if s > 0. { "右探头" } else { "左探头" },
                    (arrival(1., s) - arrival(0., s)).recip(),
                    "Hz",
                );
            }
            f.read("源频", x, "Hz");
            for (j, s) in [1., -1.].into_iter().enumerate() {
                f.read(["右首达", "左首达"][j], arrival(0., s), "s");
                f.read(["右次达", "左次达"][j], arrival(1., s), "s");
                f.read(["右间距", "左间距"][j], (340. - k * s) / x, "m");
                f.ball([p[4 - j] * 0.03 * s, 0., 0.], 0.05, PINK);
            }
            if p[2] != 0. {
                for s in [1., -1.] {
                    if t >= arrival(3., s) {
                        f.read(
                            if s > 0. {
                                "折返后右探头"
                            } else {
                                "折返后左探头"
                            },
                            (arrival(3., s) - arrival(2., s)).recip(),
                            "Hz",
                        );
                    }
                }
            }
            let src = [acoustic_position(p, t) * 0.03, 0., 0.];
            f.ball(src, 0.04, GOLD);
            f.handle(src, 0);
            for j in 0..=(x * t) as i32 {
                let emission = j as f64 / x;
                let center = acoustic_position(p, emission) * 0.03;
                let r = (t - emission) * 340. * 0.03;
                for c in [0., 1.] {
                    let mut a = None;
                    for d in 0..=48 {
                        let h = d as f64 * TAU / 48.;
                        let b = [
                            center + r * h.cos(),
                            r * h.sin() * c,
                            r * h.sin() * (1. - c),
                        ];
                        if b[0].abs() > 0.98 || b[1].abs() > 0.6 || b[2].abs() > 0.55 {
                            a = None;
                            continue;
                        }
                        if let Some(prev) = a {
                            f.line(prev, b, BLUE);
                        }
                        a = Some(b);
                    }
                }
            }
            f.note = if p[2] > 0. {
                "下方首段频率 · 折返后等新波前抵达再读"
            } else {
                "到达时刻由匀速段两次波前外推"
            };
        }
        6 => {
            let wave = |u: f64| {
                let a = (TAU * p[2] * u).cos();
                let b = (TAU * (p[2] + k) * u + x).cos();
                [a, b, a + b, 2. * (PI * k * u + 0.5 * x).cos().abs()]
            };
            let s = wave(t);
            f.read("包络", s[3], "Pa");
            f.read("合成", s[2], "Pa");
            f.read("第一频率", p[2], "Hz");
            if k > 0. {
                f.read("第二频率", p[2] + k, "Hz");
            }
            for j in 0..4 {
                path(&mut f, 360, [BLUE, PINK, MINT, GOLD][j], |u| {
                    [
                        1.76 * u - 0.88,
                        0.14 * wave(5. * u)[j],
                        -0.35 + 0.17 * j as f64,
                    ]
                });
            }
            f.line(
                [1.76 * t / 5. - 0.88, -0.32, 0.15],
                [1.76 * t / 5. - 0.88, 0.32, 0.15],
                WHITE,
            );
            for j in [0, 1] {
                let hz = p[2] + k * j as f64;
                let (v, h) = (TAU * hz * t + x * j as f64).sin_cos();
                let color = [BLUE, PINK][j];
                let pos = -0.75 + hz * 0.062;
                f.line(
                    [pos, -0.55, 0.3],
                    [pos, -0.55 + 0.1 * if k == 0. { s[3] } else { 1. }, 0.3],
                    color,
                );
                f.line([0., 0.44, 0.2], [0.14 * h, 0.44 + 0.14 * v, 0.2], color);
            }
            f.handle([0., 0.44, 0.2], 1);
            f.handle([(p[2] + k) * 0.062 - 0.75, -0.4, 0.3], 0);
            f.note = "五秒声压与包络，下方仅列声压谱";
        }
        7 => {
            let kc = TAU / k;
            let wc = (9.81 * kc).sqrt();
            let omega = |q: f64| {
                if p[2] > 0.5 {
                    wc * q / kc
                } else {
                    (9.81 * q).sqrt()
                }
            };
            let dk = kc * x;
            let vg = (omega(kc + dk) - omega(kc - dk)) / (2. * dk);
            let vp = wc / kc;
            let sigma = (1. + ((vg * 0.5 * t / kc * dk * dk) * (1. - p[2])).powi(2)).sqrt() / dk;
            f.read("包络位置", vg * t, "m");
            f.read("波峰位置", vp * t, "m");
            f.read("群速", vg, "m/s");
            f.read("相速", vp, "m/s");
            f.read("二阶包络宽", sigma, "m");
            let field = |u: f64| {
                let mut a = 0.;
                let mut b = 0.;
                let mut weight = 0.;
                for j in -16..=16 {
                    let s = j as f64 / 4.;
                    let q = kc + dk * s;
                    let (sn, cs) = (q * u - omega(q) * t).sin_cos();
                    let w = (-s * s / 2.).exp();
                    a += cs * w;
                    b += sn * w;
                    weight += w;
                }
                [a / weight, a.hypot(b) / weight]
            };
            let mut prev: Option<[Point; 2]> = None;
            for i in 0..=600 {
                let u = i as f64 / 600. - 0.5;
                let [h, e] = field(u * 80.);
                let next = [[u * 1.8, 0.3 * h, 0.], [u * 1.8, 0.3 * e, 0.]];
                if let Some([a, b]) = prev {
                    f.line(a, next[0], MINT);
                    f.line(b, next[1], GOLD);
                }
                prev = Some(next);
            }
            for (v, c) in [(vg, GOLD), (vp, PINK)] {
                let b = [v * t * 1.8 / 80., -0.48, 0.45 * t / 6.];
                f.line([0., -0.48, 0.], b, c);
                f.ball([b[0], 0.34, 0.], 0.032, c);
            }
            f.handle([0., -0.48, 0.], 0);
            f.note = "时空图跟踪中心相位与包络";
        }
        8 => {
            let mut best = (0., -1.);
            for j in -360..=360 {
                let theta = j as f64 * PI / 720.;
                let r = beam(theta, p);
                if r > best.1 {
                    best = (theta, r);
                }
            }
            f.read("主峰角", best.0, "rad");
            f.read("探针幅比", beam(p[3], p), "1");
            for j in 0..8 {
                let a = [(j as f64 - 3.5) * 0.15, -0.46, 0.];
                let ph = TAU * t - k * j as f64;
                f.ball(a, 0.036, if p[2] as usize == j + 1 { WHITE } else { BLUE });
                if p[2] as usize != j + 1 {
                    f.line(a, [a[0], a[1] + 0.1 * ph.sin(), 0.1 * ph.cos()], GOLD);
                }
                if j == 0 {
                    f.handle(a, 1);
                }
                if j == 7 {
                    f.handle(a, 0);
                }
            }
            let polar = |th: f64, h: f64| {
                let r = beam(th, p) * 0.84;
                [
                    r * th.sin(),
                    -0.31 + r * th.cos() * h.cos(),
                    r * th.cos() * h.sin(),
                ]
            };
            for j in -4..=4 {
                path(&mut f, 160, if j == 0 { MINT } else { BLUE }, |u| {
                    polar((u - 0.5) * PI, j as f64 * 0.16)
                });
            }
            let b = polar(p[3], 0.);
            f.line([0., -0.31, 0.], b, PINK);
            f.handle(b, 3);
        }
        _ => unreachable!(),
    }
    f
}
