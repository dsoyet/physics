//! Length, time and momentum for QM-02..05 use m=ℏ=1 (choose a
//! reference length l, time ml²/ℏ and momentum ℏ/l).
use super::wav::path;
use super::*;
use std::f64::consts::{PI, TAU};

#[cfg(test)]
mod tests {
    use super::*;
    fn vals(n: u8, p: &[f64], t: f64) -> Vec<f64> {
        let f = solve(n, p, t, 4101);
        println!("QM-{n:02} {p:?} {t} {:?}", f.readings);
        f.readings.iter().map(|r| r.1).collect()
    }
    #[test]
    fn prefix() {
        let mut p = spec(1).defaults();
        for (alpha, v) in [(0., 1.), (PI / 3., 0.5), (PI / 2., 0.)] {
            p[0] = alpha;
            let a = vals(1, &p, 16384.);
            assert!((a[1] - v).abs() < 0.001);
            let (bin, _) = bins(&p, 4101, 16384);
            // independent midpoint quadrature with 24 subpixels and complex
            // polarization vectors projected onto two orthogonal components
            let mut weights = [0.; 400];
            for (j, y) in weights.iter_mut().enumerate() {
                for k in 0..24 {
                    let x = (j as f64 + (k as f64 + 0.5) / 24. - 200.) * 0.0002;
                    let u = PI * (x / 2.).atan().sin() / 600.;
                    let phase = u * 300000.;
                    let amp = (40000. * u).sin() / (40000. * u);
                    *y += amp.powi(2)
                        * ((1. + v * phase.cos()).powi(2)
                            + (v * phase.sin()).powi(2)
                            + alpha.sin().powi(2));
                }
            }
            let total = weights.iter().sum::<f64>();
            let mut e = 0.;
            let mut worst = (0., 0);
            for i in 0..400 {
                e += bin[i] as f64 / 16384. - weights[i] / total;
                if e.abs() > worst.0 {
                    worst = (e.abs(), i);
                }
            }
            println!("QM-01 CDF max {worst:?}");
            assert!(worst.0 <= 0.016);
            let mut hist = [0; 400];
            let c = cdf(&p);
            for j in 0..16384 {
                hist[sample(&c, 4101, j)] += 1;
                if [1, 64, 1024, 16384].contains(&(j + 1)) {
                    assert_eq!(hist, bins(&p, 4101, j as usize + 1).0);
                }
            }
        }
    }
    #[test]
    fn gaussian() {
        for x in [0.5, 1.] {
            let r = vals(2, &[x, 1., 0.], 2.);
            assert!((r[0].powi(2) - x * x - 1. / (x * x)).abs() < 1e-9 && r[1] * x == 0.5);
        }
    }
    #[test]
    fn well() {
        let a = vals(3, &[1., 0.5, 0., 0.], 0.);
        assert!((vals(3, &[2., 0.5, 0., 0.], 0.)[0] / a[0] - 4.).abs() < 1e-9);
        assert_eq!(vals(3, &[1., 0.5, 0., 1.], 1.)[1], 0.5);
    }
    #[test]
    fn barrier() {
        // Gaussian σk=0.1, centers ±20 about barrier after scattering.
        // ±80 integration radius covers >8 initial standard deviations.
        // Allow 0.2% for finite Gaussian cutoff and packet tails.
        let a = vals(4, &[1., 1.], 40.);
        let b = vals(4, &[2., 1.], 40.);
        for r in [&a, &b] {
            assert!((r[0] + r[1] + r[2] - 1.).abs() < 0.002 && r[0] > r[3]);
        }
        assert!(a[0] > b[0]);
    }
    #[test]
    fn oscillator() {
        let a = vals(5, &[2., 1., 0.], 0.);
        let b = vals(5, &[2., 1., 0.], PI);
        assert_eq!(a[0], -b[0]);
        assert_eq!(a[1], b[1]);
        assert_eq!(a[2], 0.);
    }
    #[test]
    fn orbital() {
        for q in [0., 0.5] {
            assert_eq!(vals(6, &[1., 2., q, 0.], 1.)[0], 0.);
            assert_eq!(vals(6, &[2., 1., q, 0.], 1.)[0], 0.);
        }
        assert!(vals(6, &[0., 1., 0., 0.], 1.)[1] > vals(6, &[0., 0., 0., 0.], 1.)[1]);
    }
    #[test]
    fn spin() {
        // n=16384, five standard errors at least for both ratios
        let a = vals(7, &[PI / 2., 1.], 16384.);
        assert!((a[0] - 0.5).abs() < 0.03 && (a[1] - 0.25).abs() < 0.02);
    }
    #[test]
    fn berry() {
        for d in [0., 1.] {
            let r = vals(8, &[PI / 3., d, 0.], 1.);
            assert!((r[1] + (1. - 2. * d) * PI / 2.).abs() < 1e-9);
        }
        assert_eq!(vals(8, &[PI / 3., 1., 1.], 1.).len(), 1);
    }
}

pub fn spec(n: u8) -> Spec {
    let angle = || param("夹角", "rad", 0., PI, PI / 2., PI / 12.);
    let toggle = |s| param(s, "1", 0., 1., 0., 1.);
    let probe = || param("探针", "1", -3., 3., 0., 0.1);
    match n {
        1 => Spec::new(
            vec![
                param("标记角", "rad", 0., PI / 2., 0., PI / 12.),
                param("相位", "rad", 0., TAU, 0., PI / 12.),
                param("像素", "1", 0., 399., 200., 1.),
                toggle("显示理论"),
                param("缝宽", "um", 20., 80., 40., 5.),
                param("缝距", "um", 90., 240., 150., 10.),
                param("波长", "nm", 400., 700., 600., 10.),
            ],
            16384.,
            "正交标记后，哪些暗带还存在？",
            "纯标记，单个落点不能确定路径",
        )
        .trials(4101),
        2 => Spec::new(
            vec![
                param("初宽", "1", 0.5, 1.5, 1., 0.1),
                param("平均动量", "1", -1., 1., 0.5, 0.1),
                probe(),
            ],
            4.,
            "从方差对时间平方的斜率比较展宽",
            "最小不确定高斯，自然单位",
        ),
        3 => Spec::new(
            vec![
                param("阱宽", "1", 1., 3., 1., 0.25),
                param("基态权重", "1", 0., 1., 0.5, 0.1),
                param("相位", "rad", 0., TAU, 0., PI / 12.),
                toggle("混合态"),
            ],
            4.,
            "用左半阱振荡周期反推能级差",
            "静止无限势阱，改宽重制备",
        ),
        4 => Spec::new(
            vec![
                param("垒宽", "1", 0.5, 3., 1., 0.25),
                param("垒高", "1", 0.75, 2., 1., 0.05),
            ],
            40.,
            "高能谱尾能解释全部透射吗？",
            "自然单位，有限带宽入射，无吸收",
        ),
        5 => Spec::new(
            vec![
                param("初始偏移", "1", 0.5, 2., 1., 0.25),
                param("角频率", "1", 1., 2., 1., 0.25),
                probe(),
            ],
            TAU,
            "两种态中哪一个中心在振动？",
            "理想谐振子，相空间并非轨迹",
        ),
        6 => Spec::new(
            vec![
                param("轨道序号", "1", 0., 2., 1., 1.),
                param("壳半径", "a0", 0., 8., 2., 0.25),
                param("显示阈值", "1", 0., 1., 0.1, 0.1),
                param("剖面高度", "a0", -4., 4., 0., 0.5),
            ],
            8.,
            "中心密度最高，径向概率也最高吗？",
            "固定核，零相位不着色，壳层尺度为玻尔半径",
        ),
        7 => Spec::new(
            vec![angle(), param("中间筛正", "1", 0., 1., 1., 1.)],
            16384.,
            "末级条件概率和联合概率的分母相同吗？",
            "首级已筛正，箭头表示抽象自旋态",
        )
        .trials(4101),
        8 => Spec::new(
            vec![
                param("余纬", "rad", 0., PI, PI / 3., PI / 12.),
                toggle("反向"),
                toggle("非绝热"),
            ],
            1.,
            "反转路径，条纹怎样偏移？",
            "同能参考臂抵消动力学相位",
        ),
        _ => unreachable!(),
    }
}

fn light(p: &[f64], x: f64, phase: f64) -> f64 {
    opt::slit(p[4], p[5], p[6], x, phase, p[0].cos())[0]
}
/// Response of the selected finite-width pixel. This scan is a prediction,
/// independent of the stored random detection counts and point visibility.
pub fn phase_signal(p: &[f64], angle: f64, phase: f64) -> f64 {
    opt::pixel((p[2] - 199.5) * 0.2, |x| {
        opt::slit(p[4], p[5], p[6], x, phase, angle.cos())[0]
    })
}
fn cdf(p: &[f64]) -> [f64; 400] {
    let mut v = 0.;
    let mut a = std::array::from_fn(|j| {
        v += opt::pixel((j as f64 - 199.5) * 0.2, |x| light(p, x, p[1]));
        v
    });
    for x in &mut a {
        *x /= v;
    }
    a
}
fn sample(c: &[f64; 400], seed: u64, j: u64) -> usize {
    let u = uniform(seed, j);
    c.partition_point(|&x| x < u)
}
fn bins(p: &[f64], seed: u64, n: usize) -> ([usize; 400], [f64; 400]) {
    let c = cdf(p);
    let mut count = [0; 400];
    for j in 0..n {
        count[sample(&c, seed, j as u64)] += 1;
    }
    (count, c)
}

// Complex amplitudes of a Gaussian incident packet in the eigenbasis of
// the static square barrier. Match ψ and ψ' at x=0,d via transfer matrix.
type Z = (f64, f64);
fn mul((a, b): Z, (c, d): Z) -> Z {
    (a * c - b * d, a * d + b * c)
}
fn cis(x: f64) -> Z {
    (x.cos(), x.sin())
}
fn packet(f: &mut Frame, d: f64, v: f64, t: f64) {
    let mut psi = [(0., 0.); 801];
    let mut tail = 0.;
    for j in 0..81 {
        let k = 0.5 + j as f64 * 0.0125;
        let q = k * k - 2. * v;
        let root = q.abs().sqrt();
        let transfer = |x: f64| {
            if root < 1e-9 {
                (1., x)
            } else if q > 0. {
                ((root * x).cos(), (root * x).sin() / root)
            } else {
                ((root * x).cosh(), (root * x).sinh() / root)
            }
        };
        let (a, s) = transfer(d);
        let b = (k * k + q) * s / (2. * k);
        let norm = a * a + b * b;
        let trans = (a / norm, b / norm);
        let refl = mul(trans, (0., -v * s / k));
        let amp = (-(k - 1.).powi(2) / 0.04).exp() / (TAU * 0.01).powf(0.25);
        if q >= 0. {
            tail += amp * amp * 0.0125;
        }
        let c = mul(
            cis(20. * k - 0.5 * k * k * t),
            (amp * 0.0125 / TAU.sqrt(), 0.),
        );
        for (i, z) in psi.iter_mut().enumerate() {
            let x = i as f64 * 0.2 - 80.;
            let eigen = if x < 0. {
                let (r, i) = cis(x * k);
                let (u, v) = mul(refl, (r, -i));
                (r + u, i + v)
            } else if x <= d {
                let (a, s) = transfer(d - x);
                mul(trans, (a, -k * s))
            } else {
                mul(trans, cis(k * (x - d)))
            };
            let y = mul(eigen, c);
            z.0 += y.0;
            z.1 += y.1;
        }
    }
    let mut b = [0.; 3];
    for (i, (x, y)) in psi.into_iter().enumerate() {
        let pos = i as f64 * 0.2 - 80.;
        let h = x * x + y * y;
        b[if pos < 0. {
            1
        } else if pos > d {
            0
        } else {
            2
        }] += 0.2 * h;
        if pos.abs() < 44. {
            let a = pos / 46.;
            f.line([a, -0.3, 0.], [a, -0.3 + h * 5., 0.], MINT);
        }
    }
    f.read("右侧概率", b[0], "1");
    f.read("左侧概率", b[1], "1");
    f.read("垒内概率", b[2], "1");
    f.read("高能尾", tail, "1");
    for q in [0., d] {
        f.line([q / 46., -0.3, 0.], [q / 46., 0.28 * v, 0.], GOLD);
    }
    f.handle([d / 46., 0.28 * v, 0.], 0);
    f.note = "垒宽与高度示意，区域概率含干涉项";
}

pub fn orbital_amplitude(orbital: usize, r: f64, z: f64) -> f64 {
    match orbital {
        0 => (-r).exp() / PI.sqrt(),
        1 => (2. - r) * (-r / 2.).exp() / (32. * PI).sqrt(),
        _ => z * (-r / 2.).exp() / (32. * PI).sqrt(),
    }
}
pub fn solve(n: u8, p: &[f64], t: f64, seed: u64) -> Frame {
    let mut f = Frame::default();
    let (a, b) = (p[0], p[1]);
    let count = t as usize;
    match n {
        1 => {
            let (bins, c) = bins(p, seed, count);
            let pix = p[2] as usize;
            let x = (pix as f64 - 199.5) * 0.2;
            let max = light(p, 0., 0.);
            let min = light(p, 0., PI);
            f.read("有效制备", t, "1");
            f.read("理论可见度", (max - min) / (max + min), "1");
            f.read("路径区分度", a.sin(), "1");
            f.read("像素次数", bins[pix] as f64, "1");
            f.read("左界", x - 0.1, "mm");
            f.read("右界", x + 0.1, "mm");
            let peak = bins.iter().max().copied().unwrap().max(1) as f64;
            for j in 0..400 {
                let u = (j as f64 - 199.5) * 0.0045;
                if bins[j] > 0 {
                    f.line(
                        [u, -0.46, 0.22],
                        [u, -0.46 + 0.75 * bins[j] as f64 / peak, 0.22],
                        MINT,
                    );
                }
                if p[3] > 0.5 {
                    let h = c[j] - if j > 0 { c[j - 1] } else { 0. };
                    f.line([u, -0.46, -0.04], [u, -0.46 + 0.7 * h / 0.025, -0.04], GOLD);
                }
            }
            if count > 0 {
                let last = sample(&c, seed, count as u64 - 1);
                f.read("末次像素", last as f64, "1");
                f.ball([(last as f64 - 199.5) * 0.0045, 0.34, 0.22], 0.03, WHITE);
            }
            f.handle([x * 0.0225, -0.46, 0.22], 2);
            if p[3] > 0.5 {
                path(&mut f, 96, GOLD, |u| {
                    [1.5 * u - 0.75, 0.4 + 0.18 * light(p, 0., u * TAU), -0.21]
                });
            }
            let ring = [0., 0.4, -0.21];
            f.handle(ring, 0);
            f.line(ring, [0.19 * a.cos(), 0.4 + 0.19 * a.sin(), -0.21], PINK);
            f.note = "柱按峰值归一，亮点为最后一次事件";
        }
        2 => {
            let dp = 0.5 / a;
            let dx = a.hypot(dp * t);
            f.read("位置宽度", dx, "1");
            f.read("动量宽度", dp, "1");
            f.read("中心", b * t, "1");
            f.read(
                "相位梯度",
                b + t * dp * dp * (p[2] - b * t) / (dx * dx),
                "1",
            );
            for (s, m, z, l, c) in [(dx, b * t, 0.28, 18., MINT), (dp, b, -0.28, 6., GOLD)] {
                path(&mut f, 192, c, |u| {
                    [
                        1.8 * u - 0.9,
                        -0.22 + 0.17 * (-0.5 * ((2. * l * (u - 0.5) - m) / s).powi(2)).exp() / s,
                        z,
                    ]
                });
            }
            f.handle([(a + b * t) / 20., -0.22, 0.28], 0);
            f.handle([b * 0.15, -0.22, -0.28], 1);
            f.note = "前方位置，后方动量，独立制备分布";
        }
        3 => {
            let de = 1.5 * (PI / a).powi(2);
            let phase = de * t - p[2];
            let cross = 2. * (b * (1. - b)).sqrt() * phase.cos() * (1. - p[3]);
            f.read("拍频周期", TAU / de, "1");
            f.read("左半概率", 0.5 + 4. * cross / (3. * PI), "1");
            f.read("能级差", de, "1");
            let r = 0.3 * a;
            path(&mut f, 120, MINT, |u| {
                let s = (PI * u).sin();
                let h = (TAU * u).sin();
                [
                    r * (2. * u - 1.),
                    -0.38 + 0.42 * (b * s * s + (1. - b) * h * h + cross * s * h),
                    0.,
                ]
            });
            for j in [-r, r] {
                f.line([j, -0.38, 0.], [j, 0.46, 0.], WHITE);
            }
            f.handle([r, 0.3, 0.], 0);
            f.handle([-r, b * 0.45, -0.3], 1);
            if p[3] < 0.5 {
                f.line(
                    [0., 0.42, -0.3],
                    [0.14 * phase.cos(), 0.42 + 0.14 * phase.sin(), -0.3],
                    GOLD,
                );
            }
            f.note = "两能级能隙决定相干拍频";
        }
        4 => packet(&mut f, a, b, t),
        5 => {
            let center = a * (b * t).cos();
            let mot = -b * a * (b * t).sin();
            let g = |x: f64| (b / PI).sqrt() * (-b * x * x).exp();
            f.read("中心", center, "1");
            f.read("宽度", (0.5 / b).sqrt(), "1");
            f.read("激发态密度", 2. * b * p[2] * p[2] * g(p[2]), "1");
            for z in [-0.3, 0.3] {
                path(&mut f, 144, if z < 0. { BLUE } else { MINT }, |u| {
                    let x = 9. * (u - 0.5);
                    [
                        u * 1.8 - 0.9,
                        -0.42
                            + if z < 0. {
                                2. * b * x * x * g(x)
                            } else {
                                g(x - center)
                            },
                        z,
                    ]
                });
            }
            path(&mut f, 80, GOLD, |u| {
                [
                    a * 0.18 * (TAU * u).cos(),
                    0.34 + 0.06 * b * a * (TAU * u).sin(),
                    0.,
                ]
            });
            f.ball([0.18 * center, 0.34 + 0.06 * mot, 0.], 0.03, PINK);
            f.handle([0.18 * a, 0.34, 0.], 0);
            f.note = "金色位置动量相图，蓝色第一激发态";
        }
        6 => {
            let orbital = a as usize;
            let psi = |r: f64, z: f64| orbital_amplitude(orbital, r, z);
            let radial = |r: f64| 4. * PI * r * r * psi(r, r / 3f64.sqrt()).powi(2);
            f.read("赤道密度", psi(b, 0.).powi(2), "1/a0^3");
            f.read("径向密度", radial(b), "1/a0");
            f.read(
                "薄壳概率",
                (0..32)
                    .map(|j| radial(b + 0.25 * (j as f64 + 0.5) / 32.) / 128.)
                    .sum(),
                "1",
            );
            for i in -18..=18 {
                for j in -14..=14 {
                    let x = i as f64 * 0.36;
                    let z = j as f64 * 0.36;
                    let h = psi(x.hypot(z).hypot(p[3]), z);
                    if h.abs() > p[2] * 0.07 && h != 0. {
                        let v = [0.074 * x - 0.38, 0.074 * z, 0.074 * p[3]];
                        f.line(
                            v,
                            [v[0], v[1], v[2] + 0.018 + 0.11 * h.abs().sqrt()],
                            if h > 0. { BLUE } else { PINK },
                        );
                    }
                }
            }
            let radius = [0.058 * b, 0.058 * b, 0.058 * b];
            for axis in 0..3 {
                path(&mut f, 48, WHITE, |u| {
                    let mut q = [0.; 3];
                    q[axis] = radius[axis] * (TAU * u).cos();
                    q[(axis + 1) % 3] = radius[axis] * (TAU * u).sin();
                    q[0] -= 0.38;
                    q
                });
            }
            f.handle([-0.38 + 0.058 * b, 0., 0.], 1);
            f.handle([-0.38, 0., 0.], 0);
            let mut hist = [0; 80];
            let mut cumulative = [0.; 160];
            let mut total = 0.;
            for (j, v) in cumulative.iter_mut().enumerate() {
                total += radial(j as f64 * 0.125 + 0.0625);
                *v = total;
            }
            let samples = (t * 1024.) as u64;
            for j in 0..samples {
                let idx = cumulative.partition_point(|&v| v < total * uniform(seed, j));
                hist[idx / 2] += 1;
            }
            for (j, k) in hist.into_iter().enumerate() {
                let x = 0.18 + 0.01 * j as f64;
                f.line(
                    [x, -0.36, 0.],
                    [x, -0.36 + (k as f64 / 8192.) * 6., 0.],
                    MINT,
                );
            }
            f.read("径向样本", samples as f64, "1");
            f.note = ["1s，采样半径上限20", "2s，球形节点", "2p，赤道面节点"][orbital];
        }
        7 => {
            let pass = (0.5 * a).cos().powi(2);
            let selected = if b >= 0.5 { pass } else { 1. - pass };
            let mut mid = 0;
            let mut out = 0;
            for j in 0..count as u64 {
                let kept = uniform(seed, j * 2) < selected;
                let positive = kept && uniform(seed, j * 2 + 1) < selected;
                mid += kept as usize;
                out += positive as usize;
                if j + 100 >= count as u64 {
                    f.ball(
                        [
                            if !kept { 0. } else { 0.65 },
                            if positive { 0.32 } else { -0.32 },
                            0.008 * (j % 100) as f64 - 0.4,
                        ],
                        0.013,
                        if positive { MINT } else { PINK },
                    );
                }
            }
            if mid > 0 {
                f.read("末级条件", out as f64 / mid as f64, "1");
            }
            if count > 0 {
                f.read("联合频率", out as f64 / t, "1");
            }
            f.read("初数", t, "1");
            f.read("中数", mid as f64, "1");
            f.read("末数", out as f64, "1");
            f.read("理论中率", selected, "1");
            f.line([-0.85, 0., 0.], [0.66, 0., 0.], WHITE);
            let z = [-0.44 + 0.3 * a.sin(), 0.3 * a.cos(), 0.];
            f.line([-0.44, 0., 0.], z, GOLD);
            f.handle(z, 0);
        }
        8 => {
            let sign = 1. - 2. * b;
            let omega = TAU * (1. - a.cos()) * sign;
            let phase = -omega / 2.;
            let point = |u: f64| {
                [
                    0.44 * a.sin() * (u * TAU * sign).cos() - 0.4,
                    0.44 * a.cos(),
                    0.44 * a.sin() * (u * TAU * sign).sin(),
                ]
            };
            path(&mut f, 80, MINT, |u| point(t * u));
            f.handle(point(t), 0);
            f.line([-0.4, 0., 0.], point(t), WHITE);
            f.read("回路立体角", omega, "sr");
            if p[2] < 0.5 {
                f.read("闭合几何相位", phase, "rad");
                f.read("末态投影", 1., "1");
                path(&mut f, 96, GOLD, |u| {
                    [0.2 + 0.65 * u, 0.34 * (u * TAU * 3. + phase).cos(), 0.]
                });
                f.note = "金线是回路闭合后的预测";
            } else {
                f.note = "可能跃迁，绝热预测停用";
            }
        }
        _ => unreachable!(),
    }
    f
}
