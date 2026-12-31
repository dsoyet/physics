//! 理想晶体和紧束缚模型。归一化链的晶格常数 a=1 m，弹簧 K=1 N/m，轻原子 m=1 kg。
//! 拓扑模型跃迁与能量单位 eV。所有角度输入为 rad。
use super::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[cfg(test)]
mod tests {
    use super::*;
    fn val(f: &Frame, key: &str) -> f64 {
        f.readings.iter().find(|a| a.0 == key).unwrap().1
    }
    fn eq(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }
    #[test]
    fn mat_01() {
        let f = solve(1, &spec(1).defaults(), 0., 0);
        eq(val(&f, "掠射角"), 30.);
        eq(val(&f, "散射角"), 60.);
        eq(val(&f, "倒矢") * 0.2e-9, TAU);
        assert!(
            !solve(1, &[2e-10, 5e-10, 0.], 0., 0)
                .readings
                .iter()
                .any(|r| r.0 == "掠射角")
        );
    }
    #[test]
    fn mat_02() {
        for (a, b, c) in [(1., 0., 4.), (0., 1., 1.), (0.5, 0.25, 2.25)] {
            let f = solve(2, &[a, 1.], 0., 0);
            eq(val(&f, "100强度"), b);
            eq(val(&f, "110强度"), c)
        }
    }
    #[test]
    fn mat_03() {
        let center = solve(3, &[0., 10.], 0., 0);
        let edge = solve(3, &[PI, 10.], 2., 0);
        eq(val(&center, "角频率"), 0.);
        eq(val(&edge, "角频率"), 2.);
        eq(val(&edge, "群速"), 0.);
        let packet = solve(3, &[FRAC_PI_2, 10.], 4., 0);
        eq(val(&packet, "包络中心") - 10., 8f64.sqrt());
    }
    #[test]
    fn mat_04() {
        for t in [0., 0.2, 1.] {
            let f = solve(4, &[3., 0., 1.], t, 0);
            eq(val(&f, "轻位移") + 3. * val(&f, "重位移"), 0.);
        }
        let g = solve(4, &[1., PI, 1.], 0., 0);
        eq(val(&g, "光学支"), val(&g, "声学支"));
    }
    #[test]
    fn mat_05() {
        for n in [16., 32.] {
            let f = solve(5, &[0.25, n, 0., 0.05, 1.], 0., 0);
            eq(val(&f, "态数"), n);
            eq(val(&f, "带宽"), 1.);
            eq(val(&f, "归一积分"), 1.)
        }
    }
    #[test]
    fn mat_06() {
        let diff = |n, s| {
            let at = |b| val(&solve(6, &[b, n, s, 0.00003], 0., 0), "电压");
            (at(1.) - at(-1.)) / 2.
        };
        let a = diff(1e22, 0.);
        assert!(a < 0.);
        eq(diff(1e22, 1.) / a, -1.);
        eq(diff(2e22, 0.) / a, 0.5);
    }
    #[test]
    fn mat_07() {
        let f = solve(7, &[1.8, 1., 11.], 2., 0);
        eq(val(&f, "绕数"), 1.);
        assert!(val(&f, "边界权重") > 0.6);
        assert!(val(&f, "选态能量").abs() < 0.005);
        eq(val(&solve(7, &[0.5, 1., 11.], 2., 0), "绕数"), 0.);
        assert!(
            !solve(7, &[1., 1., 11.], 2., 0)
                .readings
                .iter()
                .any(|r| r.0 == "绕数")
        );
    }
    #[test]
    fn mat_08() {
        for n in [12., 24.] {
            let run = |phi, mass| solve(8, &[phi, mass, n, PI, 7.], 0., 0);
            let f = run(FRAC_PI_2, 0.);
            let g = run(-FRAC_PI_2, 0.);
            eq(val(&f, "陈数").abs(), 1.);
            eq(val(&f, "陈数"), -val(&g, "陈数"));
            eq(val(&f, "最小隙"), 0.6 * 3f64.sqrt());
            let closed = run(0., 0.);
            assert!(!closed.readings.iter().any(|r| r.0 == "陈数"));
            eq(val(&closed, "最小隙"), 0.);
            eq(val(&run(FRAC_PI_2, 0.8), "陈数"), 0.);
            assert!(val(&f, "边界权重") > 0.75 && val(&f, "选态能量").abs() < 0.05);
        }
        // Independently check eigenpairs of the open strip by applying the original matrix.
        let h = ribbon(2.1, 0.3, 0.4);
        for (e, v) in modes(h.clone()) {
            for (row, x) in h.iter().zip(&v) {
                eq(row.iter().zip(&v).map(|(a, b)| a * b).sum(), x * e);
            }
        }
    }
}
pub fn spec(n: u8) -> Spec {
    match n {
        1 => Spec::new(
            vec![
                param("面距", "m", 1e-10, 4e-10, 2e-10, 2e-11),
                param("波长", "m", 1e-10, 6e-10, 2e-10, 2e-11),
                param("转角", "rad", 0., FRAC_PI_2, PI / 6., PI / 60.),
            ],
            6.,
            "由波长和峰位反推面距",
            "单次弹性散射，波矢取2π/波长",
        ),
        2 => Spec::new(
            vec![
                param("中心散射因子", "1", 0., 2., 1., 0.25),
                param("第二指数", "1", 0., 1., 1., 1.),
            ],
            6.,
            "按消光条件预测另一峰",
            "理想周期，忽略多重散射",
        ),
        3 => Spec::new(
            vec![
                param("波矢", "rad/m", 0., PI, FRAC_PI_2, PI / 16.),
                param("探针格点", "1", 0., 47., 10., 1.),
            ],
            18.,
            "如何让包络移动更慢",
            "窄带一阶近似，区中心取右导数",
        ),
        4 => Spec::new(
            vec![
                param("重质量", "kg", 1., 5., 3., 0.5),
                param("波矢", "rad/m", 0., PI, 0., PI / 16.),
                param("光学支", "1", 0., 1., 1., 1.),
            ],
            10.,
            "用振幅估质量比并到区边复核",
            "一维纵振，零模为整体平移",
        ),
        5 => Spec::new(
            vec![
                param("跃迁", "eV", 0., 1., 0.5, 0.1),
                param("格点", "1", 8., 40., 16., 2.),
                param("窗中心", "eV", -2., 2., 0., 0.1),
                param("半窗宽", "eV", 0.05, 0.5, 0.2, 0.05),
                param("波数序号", "1", 0., 7., 1., 1.),
            ],
            6.,
            "量出带宽后加倍格点复测",
            "无自旋环，矩形窗，零点为在位能",
        ),
        6 => Spec::new(
            vec![
                param("磁场", "T", -1., 1., 0.5, 0.1),
                param("浓度", "1/m^3", 1e22, 5e22, 1e22, 0.5e22),
                param("空穴", "1", 0., 1., 0., 1.),
                param("零点偏置", "V", -0.0001, 0.0001, 0.00003, 0.00001),
            ],
            4.,
            "正负磁场差分能消去什么",
            "单载流子，电流1mA，厚1mm",
        ),
        7 => Spec::new(
            vec![
                param("胞间跃迁", "eV", 0.2, 2., 1.8, 0.1),
                param("剪开", "1", 0., 1., 1., 1.),
                param("态序号", "1", 0., 23., 11., 1.),
            ],
            6.,
            "剪断胞间键后会有端态吗",
            "12胞，胞内1eV，有限链有劈裂",
        ),
        8 => Spec::new(
            vec![
                param("相位", "rad", -FRAC_PI_2, FRAC_PI_2, FRAC_PI_2, PI / 12.),
                param("交错势", "eV", -0.8, 0.8, 0., 0.1),
                param("网格边长", "1", 12., 24., 12., 6.),
                param("条带波矢ka", "rad", 0., TAU, PI, PI / 12.),
                param("态序号", "1", 0., 15., 7., 1.),
            ],
            6.,
            "翻转相位再加密网格，何时闭隙",
            "下带，通量按k1至k2，条带宽8胞",
        ),
        _ => unreachable!(),
    }
}
fn curve(f: &mut Frame, n: usize, color: u32, pt: impl Fn(f64) -> Point) {
    let mut a = pt(0.);
    for i in 1..=n {
        let b = pt(i as f64 / n as f64);
        f.line(a, b, color);
        a = b;
    }
}
fn lattice(f: &mut Frame, n: u8, p: &[f64], t: f64) {
    if n == 1 {
        let (d, l, angle) = (p[0], p[1], p[2]);
        let (s, c) = angle.sin_cos();
        let rot = |x: f64, y: f64, z: f64| [-0.53 + c * x - s * y, s * x + c * y, z];
        let r = TAU / d;
        f.read("倒矢", r, "1/m");
        f.read("入射波矢", TAU / l, "1/m");
        if l <= 2. * d {
            let theta = (l / (2. * d)).asin().to_degrees();
            f.read("掠射角", theta, "deg");
            f.read("散射角", 2. * theta, "deg");
        } else {
            f.note = "波长过长，无一级峰";
        }
        let pitch = d * 4e8;
        for i in -1..=1 {
            let y = i as f64 * pitch;
            for j in -1..=1 {
                let z = j as f64 * pitch;
                f.line(rot(-0.2, y, z), rot(0.2, y, z), BLUE);
                for k in -1..=1 {
                    f.ball(rot(k as f64 * pitch, y, z), 0.017, MINT);
                }
            }
        }
        f.handle(rot(0., pitch, pitch), 0);
        f.handle(rot(0.2, 0., 0.), 2);
        let radius = 0.24e-10 / l;
        let center = 0.36;
        for y in [0., FRAC_PI_2, PI / 4.] {
            curve(f, 44, BLUE, |u| {
                let (b, a) = (u * TAU).sin_cos();
                [
                    center + radius * a,
                    radius * b * y.cos(),
                    radius * b * y.sin(),
                ]
            });
        }
        let origin = [center + radius, 0., 0.];
        let g = radius * l / d;
        let end = [origin[0] - g * s, g * c, 0.];
        for j in -1..=1 {
            for k in -1..=1 {
                f.ball(
                    [
                        origin[0] + g * (j as f64 * c - k as f64 * s),
                        g * (j as f64 * s + k as f64 * c),
                        0.,
                    ],
                    0.012,
                    WHITE,
                );
            }
        }
        f.line(origin, end, GOLD);
        f.handle(origin, 1);
        let mismatch = (l - 2. * d * s) / l;
        f.read("布拉格残差", mismatch, "1");
        if l <= 2. * d && mismatch.abs() >= 1e-8 {
            f.note = "本次无斑点 · 读数区掠射角和散射角为理论峰位";
        }
        let beam = [-0.53, 0., 0.];
        f.line([-0.95, 0., 0.], beam, GOLD);
        f.ball([-0.95 + 0.42 * (t % 1.), 0., 0.], 0.019, GOLD);
        if mismatch.abs() < 1e-8 {
            let screen = [
                beam[0] + 0.36 * (2. * angle).cos(),
                0.36 * (2. * angle).sin(),
                0.,
            ];
            f.line(beam, screen, MINT);
            f.ball(screen, 0.034, MINT);
            f.line([center, 0., 0.], end, MINT);
        }
    } else {
        let (a, k) = (p[0], p[1]);
        for x in [-0.21, 0.21] {
            for y in [-0.21, 0.21] {
                for z in [-0.21, 0.21] {
                    let corner = [-0.51 + x, y, z];
                    f.ball(corner, 0.035, MINT);
                    for i in 0..3 {
                        let mut b = corner;
                        b[i] -= 2. * [x, y, z][i];
                        if corner[i] > b[i] {
                            f.line(corner, b, BLUE);
                        }
                    }
                }
            }
        }
        let center = [-0.51, 0., 0.];
        f.handle(center, 0);
        if a > 0. {
            f.ball(center, 0.04 * a, GOLD);
        }
        let intensity = |j: f64| 1. + a * a + 2. * a * (PI * (1. + j)).cos();
        f.read("100强度", intensity(0.), "1");
        f.read("110强度", intensity(1.), "1");
        let phase = t * TAU / 6.;
        let u = [0.38, 0., 0.];
        let v = [u[0] + 0.15 * phase.cos(), 0.15 * phase.sin(), 0.];
        let phi = phase + (1. + k) * PI;
        let w = [v[0] + a * 0.15 * phi.cos(), v[1] + a * 0.15 * phi.sin(), 0.];
        f.line(u, v, MINT);
        f.line(v, w, GOLD);
        f.line([u[0], 0., 0.04], [w[0], w[1], 0.04], PINK);
        f.ball(w, 0.02, GOLD);
        f.handle(v, 1);
        for j in [0., 1.] {
            let x = 0.2 + j * 0.4;
            f.line(
                [x, -0.57, 0.],
                [x, -0.57 + 0.04 * intensity(j), 0.],
                if j == k { GOLD } else { BLUE },
            );
        }
    }
}
pub const PACKET_SIGMA_M: f64 = 6.;
fn wave_shape(k: f64, t: f64, x: f64) -> (f64, f64) {
    let omega = 2. * (k / 2.).sin();
    let center = 10. + (k / 2.).cos() * t;
    let env = (-(x - center).powi(2) / (2. * PACKET_SIGMA_M.powi(2))).exp();
    (env, 0.12 * env * (k * (x - 10.) - omega * t).cos())
}
pub fn lattice_probe(k: f64, t: f64, x: f64) -> f64 {
    wave_shape(k, t, x).1
}
fn chain(f: &mut Frame, n: u8, p: &[f64], t: f64) {
    if n == 3 {
        let k = p[0];
        let omega = 2. * (k / 2.).sin();
        let vg = (k / 2.).cos();
        let center = 10. + vg * t;
        let env = |x: f64| wave_shape(k, t, x).0;
        let y = |x: f64| lattice_probe(k, t, x);
        f.read("包络中心", center, "m");
        f.read("群速", vg, "m/s");
        f.read("角频率", omega, "rad/s");
        f.read("位移", y(p[1]), "m");
        let ax = |x: f64| x * 0.04 - 0.94;
        for j in 0..48 {
            let x = j as f64;
            let a = [ax(x), 0.24 + y(x), 0.];
            f.ball(a, 0.016, if x == p[1] { GOLD } else { MINT });
            if x == p[1] {
                f.handle(a, 1)
            }
        }
        curve(f, 64, GOLD, |u| {
            [ax(47. * u), 0.24 + 0.12 * env(47. * u), 0.]
        });
        f.ball([ax(center), 0.39, 0.], 0.025, GOLD);
        if k > 0. {
            let peak = 10. + omega * t / k;
            f.ball([ax(peak), 0.24 + y(peak), 0.04], 0.02, PINK);
        }
        let plot = |w: f64, y: f64| [-0.76 + 1.52 * w / PI, -0.5 + 0.21 * y, 0.];
        curve(f, 40, BLUE, |u| plot(u * PI, 2. * (u * FRAC_PI_2).sin()));
        let point = plot(k, omega);
        f.ball(point, 0.025, GOLD);
        f.handle(point, 0);
        f.line(
            plot(k - 0.28, omega - vg * 0.28),
            plot(k + 0.28, omega + vg * 0.28),
            GOLD,
        );
    } else {
        let (m, k, opt) = (p[0], p[1], p[2] > 0.5);
        let band = |q: f64, upper: bool| {
            let mid = 1. + 1. / m;
            let delta = ((1. - 1. / m).powi(2) + 4. * (q / 2.).cos().powi(2) / m).sqrt();
            (mid + if upper { delta } else { -delta }).max(0.).sqrt()
        };
        let w = band(k, opt);
        let (a, b) = if (k - PI).abs() < 1e-9 {
            if opt { (1., 0.) } else { (0., 1.) }
        } else {
            (2. * (k / 2.).cos(), 2. - w * w)
        };
        let norm = a.abs().max(b.abs());
        let shift = |j: usize| {
            0.16 * (if j % 2 == 0 { a } else { b }) / norm * (j as f64 * k / 2. - w * t).cos()
        };
        for j in 0..16 {
            let x = -0.9 + 0.12 * j as f64;
            let pos = [x + 0.12 * shift(j), 0.24, 0.];
            let color = if j % 2 == 0 { MINT } else { GOLD };
            f.ball(pos, if j % 2 == 0 { 0.023 } else { 0.034 }, color);
            f.line([x, 0.32, 0.], [x + 0.5 * shift(j), 0.32, 0.], color);
            if j == 1 {
                f.handle(pos, 0);
            }
        }
        let com = (shift(0) + m * shift(1)) / (1. + m);
        f.read("轻位移", shift(0), "m");
        f.read("重位移", shift(1), "m");
        f.read("质心位移", com, "m");
        f.read("光学支", band(k, true), "rad/s");
        f.read("声学支", band(k, false), "rad/s");
        for branch in [true, false] {
            let plot = |q: f64| [-0.8 + 1.6 * q / PI, -0.52 + 0.3 * band(q, branch), 0.];
            curve(f, 40, if branch { GOLD } else { BLUE }, |u| plot(u * PI));
            f.ball(plot(k), if branch == opt { 0.03 } else { 0.015 }, WHITE);
            f.handle(plot(k), if branch == opt { 1 } else { 2 });
        }
    }
}
fn band(f: &mut Frame, p: &[f64], t: f64) {
    let (hop, n, c, h) = (p[0], p[1] as usize, p[2], p[3]);
    let e = |k: f64| -2. * hop * k.cos();
    let mut count = 0;
    let mut dos = [0; 20];
    let mut lo = f64::MAX;
    let mut hi = f64::MIN;
    for j in 0..n {
        let q = j as f64 * TAU / n as f64;
        let en = e(q);
        hi = hi.max(en);
        lo = lo.min(en);
        dos[(((en + 2.) / 0.2) as usize).min(19)] += 1;
        let on = (en - c).abs() <= h + 1e-12;
        if on {
            count += 1
        }
        let a = [-0.51 + 0.32 * q.cos(), 0.32 * q.sin(), 0.];
        let phase = q * p[4] - TAU * t / 6.;
        f.ball(a, 0.015, BLUE);
        f.line(
            a,
            [a[0] + 0.08 * phase.cos(), a[1] + 0.08 * phase.sin(), 0.07],
            if on { MINT } else { WHITE },
        );
        let b = [0.05 + q / TAU * 0.66, en * 0.22, 0.];
        f.ball(b, 0.016, if on { MINT } else { BLUE });
        if j == p[4] as usize {
            f.handle(a, 4);
            f.handle(b, 0);
            f.line(a, b, GOLD);
        }
    }
    let mut integral = 0.;
    for (i, k) in dos.into_iter().enumerate() {
        let density = k as f64 / (n as f64 * 0.2);
        integral += density * 0.2;
        let y = (i as f64 * 0.2 - 1.9) * 0.22;
        f.line([0.76, y, 0.], [0.76 + 0.04 * density, y, 0.], PINK);
    }
    for y in [(c - h) * 0.22, (c + h) * 0.22] {
        f.line([0.04, y, 0.], [0.72, y, 0.], GOLD);
    }
    f.handle([0.38, c * 0.22, 0.], 2);
    f.read("带宽", hi - lo, "eV");
    f.read("态数", n as f64, "1");
    f.read("窗内", count as f64, "1");
    f.read("窗态密度", count as f64 / (2. * h * n as f64), "1/eV");
    f.read("柱宽", 0.2, "eV");
    f.read("归一积分", integral, "1");
}
fn hall(f: &mut Frame, p: &[f64], t: f64) {
    let (b, n, sign) = (p[0], p[1], 2. * p[2] - 1.);
    let slope = 1e-3 / (n * sign * 1.602176634e-19 * 1e-3);
    f.read("电压", slope * b + p[3], "V");
    f.read("霍尔项", slope * b, "V");
    f.read("斜率", slope, "V/T");
    f.note = "稳态扫场 · 边缘圆点面积随霍尔项绝对值变化";
    for i in 0..13 {
        let x = -0.91 + 0.072 * i as f64;
        f.line([x, -0.26, 0.], [x, 0.26, 0.], BLUE);
        for s in [-1., 1.] {
            f.ball(
                [x, 0.26 * s, 0.],
                0.011 + 0.016 * b.abs(),
                if s * b * sign >= 0. { GOLD } else { MINT },
            );
        }
        let u = ((i as f64 / 13. + sign * t / 4.).rem_euclid(1.) - 1.) * 0.91;
        f.line([u, 0., 0.05], [u + sign * 0.06, 0., 0.05], WHITE);
    }
    f.line([-0.5, 0., -0.46 * b], [-0.5, 0., 0.46 * b], GOLD);
    f.handle([-0.5, 0., 0.46 * b], 0);
    f.handle([-0.91, 0.26, 0.], 2);
    for s in [-1., 1.] {
        let pt = |x: f64| [0.51 + x * 0.39, (x * s * slope + p[3]) * 680., 0.];
        f.line(pt(-1.), pt(1.), if s > 0. { MINT } else { PINK });
        if s > 0. {
            f.ball(pt(b), 0.024, WHITE);
        }
    }
}

// Small real symmetric Hamiltonians. Cyclic Jacobi updates preserve orthogonality.
type Mode = (f64, Vec<f64>);
fn modes(mut h: Vec<Vec<f64>>) -> Vec<Mode> {
    let n = h.len();
    let mut v = vec![vec![0.; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.;
    }
    for _ in 0..48 {
        let mut done = true;
        for i in 0..n {
            for j in 0..i {
                let hij = h[i][j];
                if hij.abs() < 1e-13 {
                    continue;
                }
                done = false;
                let tau = (h[j][j] - h[i][i]) / (2. * hij);
                let u = tau.signum() / (tau.abs() + tau.hypot(1.));
                let c = 1. / u.hypot(1.);
                let s = u * c;
                h[i][i] -= u * hij;
                h[j][j] += u * hij;
                h[i][j] = 0.;
                h[j][i] = 0.;
                let rot = |a: f64, b: f64| (a * c - b * s, b * c + a * s);
                for l in 0..n {
                    (v[i][l], v[j][l]) = rot(v[i][l], v[j][l]);
                    if l == i || l == j {
                        continue;
                    }
                    (h[i][l], h[j][l]) = rot(h[i][l], h[j][l]);
                    h[l][i] = h[i][l];
                    h[l][j] = h[j][l];
                }
            }
        }
        if done {
            break;
        }
    }
    let mut spectrum: Vec<_> = v
        .into_iter()
        .enumerate()
        .map(|(i, row)| (h[i][i], row))
        .collect();
    spectrum.sort_by(|a, b| a.0.total_cmp(&b.0));
    spectrum
}
fn state(f: &mut Frame, (e, v): &Mode, n: usize) {
    let edge = v[..n]
        .iter()
        .chain(&v[v.len() - n..])
        .map(|x| x * x)
        .sum::<f64>();
    f.read("选态能量", *e, "eV");
    f.read("边界权重", edge, "1");
    for (i, x) in v.iter().enumerate() {
        let a = -0.88 + 1.76 * i as f64 / (v.len() - 1) as f64;
        f.line([a, -0.57, 0.], [a, -0.57 + 0.35 * x * x, 0.], GOLD);
    }
}
fn ssh(f: &mut Frame, p: &[f64], t: f64) {
    let hop = p[0];
    let opened = p[1] > 0.5;
    let mut h = vec![vec![0.; 24]; 24];
    let q = |i: usize| {
        let a = i as f64 * TAU / 24.;
        [-0.54 + 0.3 * a.cos(), 0.15 + 0.3 * a.sin(), 0.]
    };
    for i in 0..24 {
        f.ball(q(i), 0.016, WHITE);
        if i == 23 && opened {
            continue;
        }
        let j = (i + 1) % 24;
        let b = if i % 2 == 0 { 1. } else { hop };
        h[i][j] = b;
        h[j][i] = b;
        f.line(q(i), q(j), if i % 2 == 0 { MINT } else { GOLD });
    }
    f.handle(q(23), 1);
    f.handle(q(1), 0);
    let spectrum = modes(h);
    for (i, (e, _)) in spectrum.iter().enumerate() {
        let a = [0.77, 0.14 + e * 0.13, 0.];
        f.line(
            a,
            [0.88, a[1], 0.],
            if i == p[2] as usize { GOLD } else { BLUE },
        );
    }
    f.handle([0.82, 0.14, 0.], 2);
    let path = |u: f64| {
        [
            0.21 + 0.14 * hop * (u * TAU).cos(),
            0.14 + 0.14 * hop * (u * TAU).sin(),
            0.,
        ]
    };
    curve(f, 64, MINT, path);
    f.line([0.07, 0.14, 0.], path(t / 6.), WHITE);
    f.ball([0.07, 0.14, 0.], 0.016, PINK);
    let gap = 2. * (hop - 1.).abs();
    f.read("体隙", gap, "eV");
    if gap > 1e-10 {
        let mut total = 0.;
        for i in 0..128 {
            let ang = |n: usize| {
                let k = n as f64 * TAU / 128.;
                (hop * k.sin()).atan2(1. + hop * k.cos())
            };
            let da = ang(i + 1) - ang(i);
            total += da.sin().atan2(da.cos());
        }
        f.read("绕数", total / TAU, "1");
    } else {
        f.note = "体隙闭合，绕数未定义";
    }
    state(f, &spectrum[p[2] as usize], 2);
}

// k1, k2 are reciprocal phase coordinates. Gauge B by exp(-i k1/2),
// Fourier transform along k2-k1/2, leave the transverse bonds open.
fn ribbon(k: f64, phi: f64, m: f64) -> Vec<Vec<f64>> {
    let mut h = vec![vec![0.; 16]; 16];
    let (s, c) = (k / 2.).sin_cos();
    for i in 0..16 {
        let sub = if i % 2 == 0 { 1. } else { -1. };
        h[i][i] = 0.2 * k.cos() * phi.cos() + sub * (m - 0.2 * k.sin() * phi.sin());
        if i + 1 < 16 {
            let b = if i % 2 == 0 { 2. * c } else { 1. };
            h[i][i + 1] = b;
            h[i + 1][i] = b;
        }
        if i + 2 < 16 {
            let b = 0.2 * (phi.cos() * c + sub * phi.sin() * s);
            h[i][i + 2] = b;
            h[i + 2][i] = b;
        }
    }
    h
}
fn sphere(a: Point, b: Point, c: Point) -> f64 {
    let dot = |x: Point, y: Point| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let cross = [
        b[1] * c[2] - b[2] * c[1],
        b[2] * c[0] - b[0] * c[2],
        b[0] * c[1] - b[1] * c[0],
    ];
    dot(a, cross).atan2(1. + dot(a, b) + dot(b, c) + dot(c, a))
}
struct Strip {
    phi: f64,
    m: f64,
    bands: Vec<Vec<Mode>>,
}
thread_local! {static STRIP:std::cell::RefCell<Option<Strip>>=const{std::cell::RefCell::new(None)};}
fn haldane(f: &mut Frame, p: &[f64], t: f64) {
    let (phi, m, n) = (p[0], p[1], p[2] as usize);
    let mut gap = f64::MAX;
    let mut grid = vec![];
    for j in 0..n {
        for i in 0..n {
            let x = TAU * i as f64 / n as f64;
            let y = TAU * j as f64 / n as f64;
            let d = [
                1. + x.cos() + y.cos(),
                x.sin() + y.sin(),
                m - 0.2 * phi.sin() * (x.sin() - y.sin() + (y - x).sin()),
            ];
            let norm = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            gap = gap.min(2. * norm);
            grid.push(d.map(|a| a / norm.max(1e-14)));
        }
    }
    let closed = (m.abs() - 0.3 * 3f64.sqrt() * phi.sin().abs()).abs() < 1e-10;
    let mut total = 0.;
    let mut sum = 0.;
    let selected = (t / 6. * (n * n - 1) as f64).round() as usize;
    for j in 0..n {
        for i in 0..n {
            let pt = |x: usize, y: usize| grid[y % n * n + x % n];
            let (a, b, c, d) = (pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1));
            // Lower-band projectors (1 - d.sigma)/2. Berry connection i<u|du>.
            let flux = sphere(a, b, c) + sphere(a, c, d);
            let x = -0.88 + i as f64 * 0.83 / n as f64;
            let z = -0.44 + j as f64 * 0.88 / n as f64;
            let y = 0.1 + flux.clamp(-0.35, 0.35);
            if !closed {
                f.line([x, 0.1, z], [x, y, z], if flux >= 0. { MINT } else { PINK });
                total += flux;
                if j * n + i <= selected {
                    sum += flux;
                }
                if j * n + i == selected {
                    f.ball([x, y, z], 0.023, WHITE);
                    f.read("面元通量", flux, "rad");
                }
            } else if j % 2 == 0 && i % 2 == 0 {
                f.ball([x, 0.1, z], 0.008, BLUE);
            }
        }
    }
    f.read("最小隙", gap, "eV");
    if closed {
        f.note = "谷点闭隙，陈数未定义";
    } else {
        f.read("陈数", total / TAU, "1");
        f.read("累计", sum / TAU, "1");
    }
    f.handle([-0.45, 0.1, 0.], 0);
    STRIP.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|s| s.phi != phi || s.m != m) {
            *cache = Some(Strip {
                phi,
                m,
                bands: (0..=24)
                    .map(|i| modes(ribbon(i as f64 * PI / 12., phi, m)))
                    .collect(),
            });
        }
        let bands = &cache.as_ref().unwrap().bands;
        let coord = |i: usize, e: f64| [0.08 + 0.035 * i as f64, 0.16 + 0.107 * e, 0.];
        for i in 1..=24 {
            for j in 0..16 {
                let (e, v) = &bands[i][j];
                let weight = v[0].powi(2) + v[1].powi(2) + v[14].powi(2) + v[15].powi(2);
                f.line(
                    coord(i - 1, bands[i - 1][j].0),
                    coord(i, *e),
                    if weight > 0.6 { GOLD } else { BLUE },
                );
            }
        }
        let i = (p[3] * 12. / PI).round() as usize;
        let mode = &bands[i][p[4] as usize];
        f.ball(coord(i, mode.0), 0.021, MINT);
        f.handle(coord(i, mode.0), 3);
        state(f, mode, 2);
    });
}
pub fn solve(n: u8, p: &[f64], t: f64, _seed: u64) -> Frame {
    let mut f = Frame::default();
    match n {
        1 | 2 => lattice(&mut f, n, p, t),
        3 | 4 => chain(&mut f, n, p, t),
        5 => band(&mut f, p, t),
        6 => hall(&mut f, p, t),
        7 => ssh(&mut f, p, t),
        8 => haldane(&mut f, p, t),
        _ => unreachable!(),
    }
    f
}
