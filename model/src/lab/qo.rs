//! All detector views project one trial stream. Index i names the same
//! preparation on replay regardless of which charts or detector mode are on.
use super::wav::path;
use super::*;
use std::f64::consts::{PI, TAU};

#[cfg(test)]
mod tests {
    use super::*;
    // Seed 5101 is fixed. 16384 trials per setting unless otherwise stated.
    // ±0.025 in binary rates covers > 6 worst-case standard errors.
    // CHSH ±0.1 covers > 6 σ for 4×16384 pairs. For Gaussian variance
    // estimates allow 6%; for thermal g2 allow 0.2 due to heavy tails.
    fn obs(n: u8, p: &[f64]) -> Vec<f64> {
        let f = solve(n, p, if n == 4 { 65536. } else { 16384. }, 5101);
        println!("QO-{n:02} {p:?} {:?}", f.readings);
        f.readings.iter().map(|r| r.1).collect()
    }
    #[test]
    fn hom_scan() {
        let mut worst = 0f64;
        for (alpha, depth) in [(0., 0.5), (PI / 4., 0.25), (PI / 2., 0.)] {
            let mut half = None;
            let mut prev = 0.;
            for j in -30..=30 {
                let tau = 10. * j as f64;
                let p = [tau, alpha, 0., 0.];
                let f = solve(1, &p, 4096., 5101);
                let prob = hom(tau, alpha);
                let expected = 0.5 - depth * (-tau * tau / 10000.).exp();
                // In the two-mode plane 0.38 units represent amplitude 1/2.
                // The resultant's squared norm must give P11 even for partial
                // overlap. Perfectly matched and orthogonal inputs alone
                // cannot distinguish M from sqrt(M).
                let first = f.lines[f.lines.len() - 2].0;
                let end = f.lines.last().unwrap().1;
                let p11 = ((end[0] - first[0]).hypot(end[2] - first[2]) / 0.76).powi(2);
                assert!((p11 - expected).abs() < 1e-10);
                assert!((prob.iter().sum::<f64>() - 1.).abs() < 1e-9);
                for i in [0, 2] {
                    assert!((2. * prob[i] + prob[1] - 1.).abs() < 1e-9);
                }
                assert!((prob[1] - expected).abs() < 1e-9);
                let r = |j: usize| f.readings[j].1;
                let counts = [r(0), r(1), r(2)];
                assert_eq!(counts.iter().sum::<f64>(), 4096.);
                if expected == 0. {
                    assert_eq!(r(1), 0.);
                }
                let diff = (r(1) / 4096. - expected).abs();
                worst = worst.max(diff);
                println!(
                    "QO-01 tau={tau} alpha={alpha} counts={counts:?} expected={expected} error={diff} Wilson={:?}",
                    &f.readings[4..6]
                );
                let mut raw = [0.; 3];
                for i in 0..4096 {
                    let (c, d) = photon_pair(&p, 5101, i);
                    assert_eq!(c + d, 2);
                    raw[d] += 1.;
                }
                assert_eq!(counts, raw);
                if alpha == 0. && tau > 0. && prev < 0.25 && prob[1] >= 0.25 {
                    half = Some(tau - 10. + 10. * (0.25 - prev) / (prob[1] - prev));
                }
                prev = prob[1];
            }
            if alpha == 0. {
                let w = 2. * half.unwrap();
                println!("QO-01 FWHM={w}");
                assert!((w - 166.5).abs() < 1.);
            }
        }
        println!("QO-01 max error {worst}");
        assert!(worst <= 0.05);
    }
    #[test]
    fn threshold() {
        for th in [0., 1.] {
            let f = solve(1, &[0., 0., th, 0.], 1., 5101);
            assert_eq!(f.readings[6].1 + f.readings[7].1, 2. - th);
        }
        let a = solve(1, &[30., 0., 0., 0.], 4096., 5101);
        let b = solve(1, &[30., 0., 1., 0.], 4096., 5101);
        assert_eq!(&a.readings[..6], &b.readings[..6]);
    }
    #[test]
    fn hbt() {
        for s in [0., 1., 2.] {
            let a = obs(2, &[s, 0., 0., 0.]);
            assert!((a[0] - s).abs() < 0.2);
        }
    }
    #[test]
    fn mz() {
        for phase in [0., PI] {
            let a = obs(3, &[phase, 1.]);
            assert_eq!(a[0] + a[1], 16384.);
            assert_eq!(a[0], if phase == 0. { 16384. } else { 0. });
            assert!((obs(3, &[phase, 0.])[0] / 16384. - 0.5).abs() < 0.025);
        }
    }
    #[test]
    fn chsh() {
        let p = spec(4).defaults();
        let a = obs(4, &p);
        let mut s = 0.;
        for j in 0..4 {
            let mut k = [0; 4];
            for i in 0..16384 {
                let (group, l, r) = joint(&p, 5101, j + 4 * i);
                assert_eq!(group, j);
                k[2 * l + r] += 1;
            }
            let [pp, pm, mp, mm] = k.map(f64::from);
            assert!(
                ((pp + pm) / 16384. - 0.5).abs() < 0.025
                    && ((pp + mp) / 16384. - 0.5).abs() < 0.025
            );
            let e = (pp + mm - pm - mp) / 16384.;
            s += if j == 3 { -e } else { e };
        }
        assert_eq!(s, a[0]);
        assert!((s - 8_f64.sqrt()).abs() < 0.1);
        assert!(obs(4, &[0., PI / 4., PI / 8., -PI / 8., 1.])[0].abs() < 0.1);
    }
    #[test]
    fn bell() {
        for state in 0..6 {
            let a = obs(5, &[state as f64, 1., 0.]);
            assert!(a[..4].iter().all(|&v| v == 1.));
            let b = obs(5, &[state as f64, 0., 0.]);
            assert_eq!(b[4], 0.);
        }
        let c = obs(5, &[0., 1., 1.]);
        assert_eq!(&c[..4], &[0., 0., 1., 1.]);
    }
    #[test]
    fn homodyne() {
        for eta in [1., 0.5] {
            let a = obs(6, &[0., 0.5, eta]);
            let b = obs(6, &[PI / 2., 0.5, eta]);
            for r in [&a, &b] {
                assert!((r[0] / r[1] - 1.).abs() < 0.06);
            }
            if eta == 1. {
                assert!((a[1] * b[1] - 1.).abs() < 1e-9);
            } else {
                assert!(a[1] * b[1] > 1.);
            }
        }
    }
    #[test]
    fn cavity() {
        for x in [0., 0.5] {
            let a = obs(7, &[PI / 2., x]);
            assert_eq!(a[0] + a[1], 16384.);
            assert_eq!(a[0], if x == 0. { 16384. } else { 0. });
        }
    }
    #[test]
    fn tomography() {
        let a = obs(8, &[1., 0.]);
        let b = obs(8, &[0., 0.]);
        assert_eq!(a[0], 1.);
        assert!(b[0].abs() < 0.05);
        assert!(a[3] <= 1. + 1e-9 && b[3] <= 1. + 1e-9);
    }
}

pub fn spec(n: u8) -> Spec {
    let toggle = |s| param(s, "1", 0., 1., 0., 1.);
    let angle = |s, x| param(s, "rad", -PI / 2., PI / 2., x, PI / 24.);
    let (args, q, l) = match n {
        1 => (
            vec![
                param("时延", "fs", -300., 300., 0., 10.),
                param("偏振夹角", "rad", 0., PI / 2., 0., PI / 12.),
                toggle("阈值读出"),
                toggle("隐藏失配"),
            ],
            "零点偏浅，先扫时延还是校准偏振？",
            "平衡分束，无损耗，单次不判失配",
        ),
        2 => (
            vec![
                param("源序号", "1", 0., 2., 0., 1.),
                param("脉冲错位", "1", 0., 4., 0., 1.),
                param("暗计数率", "1", 0., 0.2, 0., 0.05),
                toggle("饱和"),
            ],
            "从单计数和符合辨别光源",
            "均值一，独立脉冲，平衡分束",
        ),
        3 => (
            vec![
                param("相移", "rad", 0., TAU, 0., PI / 12.),
                param("末级分束器", "1", 0., 1., 1., 1.),
            ],
            "相移半周后哪个端口变亮？",
            "理想无损，不从出口反推路径",
        ),
        4 => (
            vec![
                angle("甲一", 0.),
                angle("甲二", PI / 4.),
                angle("乙一", PI / 8.),
                angle("乙二", -PI / 8.),
                toggle("独立混态"),
            ],
            "只看单侧能猜到对面角度吗？",
            "每组等量，模拟不构成无漏洞实验",
        ),
        5 => (
            vec![
                param("输入轴序", "1", 0., 5., 0., 1.),
                toggle("发送两位"),
                toggle("交换前两行"),
            ],
            "用六个轴向输入定位校正表错误",
            "按贝尔结果分组，未发送时无可用副本",
        ),
        6 => (
            vec![
                angle("本振相位", 0.),
                param("压缩量", "1", 0., 1., 0.5, 0.1),
                param("效率", "1", 0., 1., 1., 0.1),
            ],
            "转过直角后，方差乘积怎样变化？",
            "相空间，正交分量分批测量",
        ),
        7 => (
            vec![
                param("作用时间", "s", 0., TAU, PI / 2., PI / 12.),
                param("腔长位置比", "1", 0., 1., 0.5, 0.05),
            ],
            "从第一极小反推耦合，移到节点复核",
            "无损共振单模腔，半波腔长为一",
        ),
        8 => (
            vec![
                param("对角态权重", "1", 0., 1., 1., 0.1),
                param("选基", "1", 0., 2., 0., 1.),
            ],
            "如何区分对角纯态与完全混态？",
            "抽象态空间，球外估计径向投影",
        ),
        _ => unreachable!(),
    };
    Spec::new(
        args,
        if n == 1 {
            4096.
        } else if n == 4 {
            65536.
        } else {
            16384.
        },
        q,
        l,
    )
    .trials(5101)
}
fn hom(tau: f64, alpha: f64) -> [f64; 3] {
    let overlap = (-(tau / 100.).powi(2)).exp() * alpha.cos().powi(2);
    [
        (1. + overlap) / 4.,
        (1. - overlap) / 2.,
        (1. + overlap) / 4.,
    ]
}
// Separate random substreams by grid position and angle, never by readout.
fn setting(p: &[f64], seed: u64) -> (u64, [f64; 3]) {
    let (tau, alpha) = if p[3] < 0.5 {
        (p[0], p[1])
    } else if seed % 2 == 1 {
        (p[0] + 60., p[1])
    } else {
        (p[0], PI / 4.)
    };
    let stream = ((p[0] + 300.).round() as u64) * 1000000 + (p[1] * 100000.).round() as u64;
    (seed.wrapping_add(stream * 4096), hom(tau, alpha))
}
pub fn photon_pair(p: &[f64], seed: u64, i: u64) -> (usize, usize) {
    let (key, q) = setting(p, seed);
    let u = uniform(key, i);
    if u < q[0] {
        (2, 0)
    } else if u < q[0] + q[1] {
        (1, 1)
    } else {
        (0, 2)
    }
}
/// Zero means the +1 output, one the -1 output. Consecutive blocks of four
/// trials rotate through 00,01,10,11. Both arms share the trial index.
pub fn joint(p: &[f64], seed: u64, i: usize) -> (usize, usize, usize) {
    let g = i % 4;
    let corr = (1. - p[4]) * (2. * (p[g / 2] - p[2 + g % 2])).cos();
    let a = (uniform(seed, 2 * i as u64) > 0.5) as usize;
    let b = a ^ ((uniform(seed, 2 * i as u64 + 1) > (1. + corr) * 0.5) as usize);
    (g, a, b)
}

fn sphere(f: &mut Frame, origin: Point, r: f64) {
    for j in 0..3 {
        path(f, 40, BLUE, |u| {
            let mut p = origin;
            p[j] += r * (TAU * u).cos();
            p[(j + 1) % 3] += r * (TAU * u).sin();
            p
        });
    }
}
fn wilson(f: &mut Frame, success: f64, n: f64) {
    if n == 0. {
        return;
    }
    let p = success / n;
    let z = 1.96;
    let m = 1. + z * z / n;
    let center = (p + z * z / (2. * n)) / m;
    let radius = z * (p * (1. - p) / n + z * z / (4. * n * n)).sqrt() / m;
    f.read("区间下限", center - radius, "1");
    f.read("区间上限", center + radius, "1");
}

fn splitter(f: &mut Frame, p: &[f64], count: usize, seed: u64) {
    let n = count as f64;
    let mut cells = [0; 3];
    let mut last = (0, 0);
    for i in 0..count {
        last = photon_pair(p, seed, i as u64);
        cells[last.1] += 1;
    }
    let [a, b, c] = cells.map(f64::from);
    f.read("双光子左", a, "1");
    f.read("符合数", b, "1");
    f.read("双光子右", c, "1");
    if count > 0 {
        f.read("符合率", b / n, "1");
        wilson(f, b, n);
        if p[2] > 0.5 {
            f.read("末次左点击", last.0.min(1) as f64, "1");
            f.read("末次右点击", last.1.min(1) as f64, "1");
            f.read("左点击率", (a + b) / n, "1");
            f.read("右点击率", (c + b) / n, "1");
        } else {
            f.read("末次左光子", last.0 as f64, "1");
            f.read("末次右光子", last.1 as f64, "1");
            f.read("左均光子", (2. * a + b) / n, "1");
            f.read("右均光子", (2. * c + b) / n, "1");
        }
    }
    f.read("制备", n, "1");
    f.read("镜移", p[0] * 0.149896229, "um");
    for j in 0..3 {
        let x = j as f64 * 0.18 - 0.18;
        f.line(
            [x, -0.54, 0.36],
            [x, -0.54 + 0.32 * cells[j] as f64 / n.max(1.), 0.36],
            [BLUE, MINT, PINK][j],
        );
    }
    f.line([-0.09, -0.09, 0.], [0.09, 0.09, 0.], WHITE);
    for (j, s) in [-1., 1.].into_iter().enumerate() {
        let color = [BLUE, PINK][j];
        let input = [0.68 * s, -0.36, 0.];
        let output = [0.68 * s, 0.36, 0.];
        f.line(input, [0.; 3], color);
        f.line([0.; 3], output, WHITE);
        f.ball(input, 0.04, color);
        f.ball(output, 0.05, MINT);
        f.handle(input, j);
        let photons = if j == 0 { last.0 } else { last.1 };
        for i in 0..photons.min(if p[2] > 0.5 { 1 } else { 2 }) {
            f.ball([output[0], 0.45, 0.1 * i as f64], 0.025, WHITE);
        }
    }
    if p[3] < 0.5 {
        f.read("理论符合", hom(p[0], p[1])[1], "1");
        path(f, 60, GOLD, |u| {
            [
                1.6 * u - 0.8,
                -0.18 + 0.56 * hom(600. * u - 300., p[1])[1],
                -0.48,
            ]
        });
        if count > 0 {
            f.ball([0.8 * p[0] / 300., -0.18 + 0.56 * b / n, -0.48], 0.03, MINT);
        }
        for j in 0..2 {
            path(f, 64, [BLUE, PINK][j], |u| {
                [
                    1.6 * u - 0.8,
                    -0.55 + 0.14 * (-((u * 1000. - 500. - p[0] * j as f64) / 100.).powi(2)).exp(),
                    -0.32 + j as f64 * 0.09,
                ]
            });
        }
        // The two coincidence alternatives are |u,v> and |v,u>. Their
        // projection is <u|v><v|u> = M, not the single-mode overlap sqrt(M).
        let overlap = 1. - 2. * hom(p[0], p[1])[1];
        f.line([-0.2, 0.46, 0.], [0.18, 0.46, 0.], BLUE);
        f.line(
            [0.18, 0.46, 0.],
            [
                0.18 - 0.38 * overlap,
                0.46,
                0.38 * (1. - overlap * overlap).sqrt(),
            ],
            PINK,
        );
        f.note = "金色理论，振幅示意分离不同末态";
    } else {
        f.note = "未知失配，请扫时延并独立校准偏振";
    }
}

// Mean-one thermal mode is geometric. A coherent state split 50:50 yields
// independent Poisson(1/2) counts. Use a single joint sample per pulse.
pub fn hbt(p: &[f64], seed: u64, j: usize) -> (usize, usize) {
    let key = seed.wrapping_add((j as u64) << 20);
    let u = uniform(key, 0);
    let poisson = |u: f64| {
        let mut prob = (-0.5f64).exp();
        let mut total = prob;
        let mut k = 0;
        while total < u && k < 40 {
            k += 1;
            prob *= 0.5 / k as f64;
            total += prob;
        }
        k
    };
    let (mut c, mut d) = match p[0] as u8 {
        0 => {
            if u < 0.5 {
                (1, 0)
            } else {
                (0, 1)
            }
        }
        1 => (poisson(u), poisson(uniform(key, 1))),
        _ => {
            let n = -u.log2().ceil() as usize;
            let a = (1..=n).filter(|&i| uniform(key, i as u64) < 0.5).count();
            (a, n - a)
        }
    };
    c += (uniform(key, 100) < p[2]) as usize;
    d += (uniform(key, 101) < p[2]) as usize;
    if p[3] > 0.5 {
        (c.min(1), d.min(1))
    } else {
        (c, d)
    }
}

/// Bell latch for a particular preparation. All four outcomes are equiprobable.
pub fn bell_latch(seed: u64, i: u64) -> usize {
    (4. * uniform(seed, i)) as usize
}

/// Simulated balanced photocurrents. Both are derived from one quadrature;
/// no independently sampled conjugate quadrature is available at this tick.
pub fn currents(seed: u64, angle: f64, variance: f64, i: u64) -> [f64; 2] {
    let stream = seed.wrapping_add(((angle + PI) * 1e8) as u64 * 65536);
    let v = (-2. * variance * uniform(stream, 2 * i).ln()).sqrt()
        * (TAU * uniform(stream, 2 * i + 1)).cos();
    [100. + 0.5 * v, 100. - 0.5 * v]
}

pub fn solve(n: u8, p: &[f64], t: f64, seed: u64) -> Frame {
    let mut f = Frame::default();
    let a = p[0];
    let b = p[1];
    let count = t as usize;
    match n {
        1 => splitter(&mut f, p, count, seed),
        2 => {
            let lag = b as usize;
            let splitter = [0., 0.34, -0.24];
            f.line([-0.8, 0.44, 0.], splitter, GOLD);
            f.ball([-0.8, 0.44, 0.], 0.045, [WHITE, GOLD, PINK][a as usize]);
            f.line([-0.06, 0.26, -0.24], [0.06, 0.42, -0.24], WHITE);
            for (side, color) in [(-1., BLUE), (1., PINK)] {
                let port = [0.55 * side, 0.11, 0.];
                f.line(splitter, port, color);
                f.ball(port, 0.041, color);
            }
            if count > 0 {
                let (x, y) = hbt(p, seed, count - 1);
                for (side, m) in [(-1., x), (1., y)] {
                    for k in 0..m.min(8) {
                        f.ball([0.55 * side, 0.11, 0.08 + 0.045 * k as f64], 0.018, MINT);
                    }
                }
            }
            let (mut c, mut d, mut both) = (0., 0., 0.);
            let mut samples = [0.; 5];
            for i in 0..count {
                let (x, y) = hbt(p, seed, i);
                samples[i % 5] = y as f64;
                if i < lag {
                    continue;
                }
                let y = samples[(i - lag) % 5];
                c += x as f64;
                d += y;
                both += x as f64 * y;
                if i + 64 >= count {
                    let u = (i % 64) as f64 * 0.027 - 0.85;
                    for (k, v) in [x as f64, y].into_iter().enumerate() {
                        let z = k as f64 * 0.65 - 0.3;
                        f.line(
                            [u, -0.35, z],
                            [u, -0.35 + v.min(8.) * 0.1, z],
                            [BLUE, PINK][k],
                        );
                    }
                }
            }
            let size = t - lag as f64;
            if c * d > 0. {
                f.read("二阶关联", both * size / (c * d), "1");
            }
            f.read("配对数", size.max(0.), "1");
            f.read("左计数", c, "1");
            f.read("右计数", d, "1");
            f.read("乘积和", both, "1");
            f.read("总脉冲", t, "1");
            let dark = p[2];
            let ideal = if lag > 0 { 1. } else { a };
            let mean = 0.5 + dark;
            let expected = if p[3] > 0.5 {
                let (zero, empty) =
                    [(0.5, 0.), ((-0.5f64).exp(), (-1f64).exp()), (2. / 3., 0.5)][a as usize];
                let none = zero * (1. - dark);
                if lag > 0 {
                    1.
                } else {
                    (1. - 2. * none + empty * (1. - dark).powi(2)) / (1. - none).powi(2)
                }
            } else {
                (ideal * 0.25 + dark + dark * dark) / (mean * mean)
            };
            f.read("模型关联", expected, "1");
            f.handle([-0.8, 0.44, 0.], 0);
            f.handle([0.8, 0.44, 0.], 1);
            f.note = [
                "单光子，两列显示最近六十四脉冲",
                "相干光，泊松计数",
                "单模热光，几何分布",
            ][a as usize];
        }
        3 => {
            let prob = (1. + b * a.cos()) / 2.;
            let mut c = 0.;
            for i in 0..count {
                let left = uniform(seed, i as u64) < prob;
                c += left as i32 as f64;
                if i + 64 >= count {
                    f.ball(
                        [
                            (i - count.saturating_sub(64)) as f64 * 0.024 - 0.75,
                            if left { 0.5 } else { -0.5 },
                            0.32,
                        ],
                        0.011,
                        MINT,
                    );
                }
            }
            f.read("左口", c, "1");
            f.read("右口", t - c, "1");
            f.read("理论左率", prob, "1");
            wilson(&mut f, c, t);
            for s in [1., -1.] {
                let m = [0., 0.32 * s, 0.];
                f.line([-0.68, 0., 0.], m, GOLD);
                f.line(m, [0.68, 0., 0.], GOLD);
                if b == 1. {
                    f.line([0., 0., 0.], [0.22, 0., 0.], BLUE);
                    f.line(
                        [0.22, 0., 0.],
                        [0.22 + s * 0.22 * a.cos(), 0.22 * a.sin(), 0.],
                        PINK,
                    );
                }
            }
            if b == 1. {
                f.line([0.56, -0.12, 0.], [0.8, 0.12, 0.], WHITE);
            }
            f.handle([0., 0.32, 0.], 0);
            f.handle([0.68, 0., 0.], 1);
        }
        4 => {
            let mut cells = [[0; 4]; 4];
            for i in 0..count {
                let (g, l, r) = joint(p, seed, i);
                cells[g][l * 2 + r] += 1;
            }
            let mut e = [0.; 4];
            let mut variance = 0.;
            for j in 0..4 {
                let [a, b, c, d] = cells[j].map(f64::from);
                let k = a + b + c + d;
                if k > 0. {
                    e[j] = (a + d - b - c) / k;
                    variance += (1. - e[j] * e[j]) / k;
                }
            }
            if count >= 4 {
                f.read("联合量", e[0] + e[1] + e[2] - e[3], "1");
                f.read("标准误估计", variance.sqrt(), "1");
            }
            f.read("总试次", t, "1");
            for j in 0..4 {
                let x = 0.42 * j as f64 - 0.71;
                let y = 0.34;
                let k = cells[j].iter().sum::<i32>().max(1) as f64;
                for i in 0..4 {
                    let q = cells[j][i] as f64;
                    let u = x + i as f64 * 0.084;
                    f.line(
                        [u, -0.42, 0.],
                        [u, -0.42 + q / k * 0.65, 0.],
                        if i == 0 || i == 3 { MINT } else { PINK },
                    );
                    f.read(
                        [
                            [
                                "甲一乙一正正",
                                "甲一乙一正负",
                                "甲一乙一负正",
                                "甲一乙一负负",
                            ],
                            [
                                "甲一乙二正正",
                                "甲一乙二正负",
                                "甲一乙二负正",
                                "甲一乙二负负",
                            ],
                            [
                                "甲二乙一正正",
                                "甲二乙一正负",
                                "甲二乙一负正",
                                "甲二乙一负负",
                            ],
                            [
                                "甲二乙二正正",
                                "甲二乙二正负",
                                "甲二乙二负正",
                                "甲二乙二负负",
                            ],
                        ][j][i],
                        q,
                        "1",
                    );
                }
                let u = [x + 0.17 * p[j].sin(), y + 0.17 * p[j].cos(), 0.];
                f.line([x, y, 0.], u, GOLD);
                f.handle(u, j);
            }
            f.note = "依次正正，正负，负正，负负";
        }
        5 => {
            let mut cells = [0; 4];
            for i in 0..count {
                cells[bell_latch(seed, i as u64)] += 1;
            }
            let axis = a as usize / 2;
            // Inputs ±Z, ±X, ±Y. Bell outcomes index I,X,Z,XZ. A Pauli
            // conjugation flips the sign of the two orthogonal Bloch components.
            let mut mean = 0.;
            let mut length = 0f64;
            for j in 0..4 {
                let correction = if b < 0.5 {
                    0
                } else if p[2] > 0.5 && j < 2 {
                    1 - j
                } else {
                    j
                };
                let residual = j ^ correction;
                let sign = if residual == 0 || [2, 1, 3][axis] == residual {
                    1.
                } else {
                    -1.
                };
                let x = -0.76 + j as f64 * 0.5;
                let o = [x, 0., 0.];
                sphere(&mut f, o, 0.188);
                let mut v = o;
                v[[1, 0, 2][axis]] += 0.188 * sign * (1. - 2. * (a % 2.));
                f.line(o, v, GOLD);
                let h = cells[j] as f64 / t.max(1.);
                f.line([x, -0.47, 0.], [x, -0.47 + 0.6 * h, 0.], MINT);
                f.read(
                    ["保真零", "保真一", "保真二", "保真三"][j],
                    (sign + 1.) * 0.5,
                    "1",
                );
                mean += sign * h;
                length += 0.25 * sign;
            }
            f.read("模型合态长度", length.abs(), "1");
            if count > 0 {
                f.read("样本向量长度", mean.abs(), "1");
            }
            f.handle([-0.76, 0., 0.], 0);
            f.handle([0.74, 0., 0.], 1);
            f.note = "正负纵轴，正负横轴，正负深度轴";
        }
        6 => {
            let rx = (1. - p[2]) + p[2] * (-2. * b).exp();
            let ry = (1. - p[2]) + p[2] * (2. * b).exp();
            let variance = rx * a.cos().powi(2) + ry * a.sin().powi(2);
            let mut s = 0.;
            let mut sq = 0.;
            let mut bins = [0; 80];
            for i in 0..count as u64 {
                let [left, right] = currents(seed, a, variance, i);
                let diff = left - right;
                s += diff;
                sq += diff * diff;
                bins[(diff * 5. + 40.).clamp(0., 79.) as usize] += 1;
            }
            if count > 1 {
                f.read("差分方差", (sq - s * s / t) / (t - 1.), "1");
            }
            f.read("模型方差", variance, "1");
            for (x, y, c) in [(rx.sqrt(), ry.sqrt(), GOLD), (1., 1., WHITE)] {
                path(&mut f, 80, c, |u| {
                    [
                        -0.42 + 0.2 * x * (TAU * u).cos(),
                        0.2 * y * (TAU * u).sin(),
                        0.,
                    ]
                });
            }
            let q = [-0.42 + 0.31 * a.cos(), 0.31 * a.sin(), 0.];
            f.line([-0.42, 0., 0.], q, PINK);
            f.handle(q, 0);
            for (i, m) in bins.into_iter().enumerate() {
                let x = 0.12 + i as f64 * 0.01;
                f.line(
                    [x, -0.43, 0.],
                    [x, -0.43 + 4. * (m as f64 / t.max(1.)).min(0.25), 0.],
                    MINT,
                );
            }
            f.note = "金色噪声椭圆，白色真空基准，右侧差分";
        }
        7 => {
            let g = (PI * b).sin();
            let pe = (a * g).cos().powi(2);
            let k = (0..count).filter(|i| uniform(seed, *i as u64) < pe).count() as f64;
            f.read("激发数", k, "1");
            f.read("光子数", t - k, "1");
            f.read("激发概率", pe, "1");
            f.read("平均光子", 1. - pe, "1");
            wilson(&mut f, k, t);
            path(&mut f, 96, BLUE, |u| {
                [1.6 * u - 0.8, 0.22 + 0.21 * (PI * u).sin(), -0.25]
            });
            for j in 0..2 {
                path(&mut f, 128, [GOLD, PINK][j], |u| {
                    [
                        1.6 * u - 0.8,
                        -0.46 + 0.45 * (u * TAU * g + j as f64 * PI / 2.).cos().powi(2),
                        0.,
                    ]
                });
            }
            let atom = [b * 1.6 - 0.8, 0.22 + 0.21 * g, -0.25];
            f.ball(atom, 0.045, WHITE);
            f.handle(atom, 1);
            let pt = [1.6 * a / TAU - 0.8, -0.46 + 0.45 * k / t.max(1.), 0.];
            if count > 0 {
                f.ball(pt, 0.032, MINT);
            }
            f.handle(pt, 0);
            f.note = "曲线是模型，青点是测量频率";
        }
        8 => {
            let mut plus = [0; 3];
            let mut seen = [0; 3];
            let mut raw = [0.; 3];
            for i in 0..count {
                let j = i % 3;
                let prob = 0.5 + if j == 0 { 0.5 * a } else { 0. };
                seen[j] += 1;
                plus[j] += (uniform(seed, i as u64) < prob) as usize;
            }
            for j in 0..3 {
                if seen[j] > 0 {
                    raw[j] = 2. * plus[j] as f64 / seen[j] as f64 - 1.;
                    f.read(["对角差", "圆偏振差", "水平差"][j], raw[j], "1");
                }
            }
            let len = raw.iter().map(|v| v * v).sum::<f64>().sqrt();
            let fit = raw.map(|v| v / len.max(1.));
            if count >= 3 {
                f.read("拟合长度", len.min(1.), "1");
                f.read("原始长度", len, "1");
            }
            let j = b as usize;
            f.read("选基正向", plus[j] as f64, "1");
            f.read("基样本量", seen[j] as f64, "1");
            wilson(&mut f, plus[j] as f64, seen[j] as f64);
            sphere(&mut f, [0.; 3], 0.3);
            for i in 0..3 {
                let mut u = [0.; 3];
                u[i] = 0.48;
                f.line([0.; 3], u, if i == j { GOLD } else { WHITE });
                f.handle(u, 1);
            }
            if count >= 3 {
                f.line([0.; 3], raw.map(|v| v * 0.3), PINK);
                f.ball(fit.map(|v| v * 0.3), 0.026, MINT);
            }
            f.handle([0.; 3], 0);
            f.note = "粉色原始向量，青色物理约束估计";
        }
        _ => unreachable!(),
    }
    f
}
