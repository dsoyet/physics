//! Scalar Fraunhofer optics, thin lenses, plane interfaces and coherent 4f.
use super::wav::path;
use super::*;
use std::f64::consts::{PI, TAU};

#[cfg(test)]
mod tests {
    use super::*;
    fn obs(n: u8, p: &[f64]) -> Vec<f64> {
        let f = solve(n, p, 0., 0);
        println!("OPT-{n:02} {p:?} {:?}", f.readings);
        f.readings.iter().map(|r| r.1).collect()
    }
    #[test]
    fn missing_order() {
        let mut p = spec(1).defaults();
        for sin in [-0.012f64, 0.012] {
            p[3] = 2000. * sin / (1. - sin * sin).sqrt();
            p[0] = 40.;
            assert!(obs(1, &p)[0] > 0.01);
            p[0] = 50.;
            let r = obs(1, &p);
            assert!(r[0] < 1e-8 && r[1] > 0.);
            p[5] = 1.;
            assert!(obs(1, &p)[0] < 1e-8);
            p[5] = 0.;
        }
    }
    #[test]
    fn lens() {
        let a = obs(2, &[0.4, 0.2, 0.4]);
        assert!((a[0] - 0.4).abs() < 1e-9 && (a[1] + 1.).abs() < 1e-9 && a[2] == 1.);
        assert!(obs(2, &[0.1, 0.2, 0.4])[0] < 0.);
        assert_eq!(obs(2, &[0.2, 0.2, 0.4]).len(), 1);
    }
    #[test]
    fn tir() {
        let a = obs(3, &[PI / 3., 1.5, 0.1]);
        assert_eq!((a[0], a[1]), (1., 0.));
        assert!(a[2] > 0.);
        assert!(obs(3, &[0.1, 1.5, 0.1])[0] < 1.);
    }
    #[test]
    fn malus() {
        for (theta, y) in [(0., 0.), (PI / 4., 0.25), (PI / 2., 0.)] {
            assert!((obs(4, &[theta, 1.])[0] - y).abs() < 1e-9);
        }
        assert_eq!(obs(4, &[PI / 4., 0.])[0], 0.);
    }
    #[test]
    fn mirror() {
        for d in [-300., 300.] {
            let a = obs(5, &[d, 600., 0.]);
            assert_eq!(a[0], 1.);
            assert_eq!(a[1], 1.);
        }
        assert!(obs(5, &[150., 600., 0.])[0] < 1e-9);
    }
    #[test]
    fn film() {
        for d in [0., 200., 400.] {
            assert!(obs(6, &[d, 1.5, 600.])[0] < 1e-9);
        }
        assert!(obs(6, &[100., 1.5, 600.])[0] > 0.1);
    }
    #[test]
    fn grating() {
        let mut widths = vec![];
        for count in [4., 8.] {
            let a = obs(7, &[count, 2400., PI / 6.]);
            assert!((a[0] - 1.).abs() < 1e-9 && (a[1] - 1.).abs() < 1e-9);
            widths.push(a[2]);
        }
        assert!(widths[0] > widths[1]);
    }
    #[test]
    fn spatial_filter() {
        assert_eq!(obs(8, &[0., 4., 0.])[0], obs(8, &[0., 4., 0.125])[0]);
        for x in [0., 0.03, 0.125] {
            let a = obs(8, &[1., 4., x]);
            assert!((a[0] - a[1]).abs() < 1e-9);
        }
    }
}

pub fn spec(n: u8) -> Spec {
    let lambda = || param("波长", "nm", 400., 700., 600., 10.);
    let theta = |s| param(s, "rad", 0., PI / 2., PI / 4., PI / 36.);
    let p = match n {
        1 => (
            vec![
                param("缝宽", "um", 20., 80., 40., 5.),
                param("缝距", "um", 90., 240., 150., 10.),
                lambda(),
                param("屏坐标", "mm", -40., 40., 24., 0.2),
                param("相位", "rad", 0., TAU, 0., PI / 12.),
                param("遮一缝", "1", 0., 1., 0., 1.),
            ],
            "改变缝宽，哪一级最先消失？",
            "双缝远场，屏距两米，慢放电场",
        ),
        2 => (
            vec![
                param("物距", "m", 0.05, 0.8, 0.4, 0.025),
                param("焦距", "m", 0.1, 0.3, 0.2, 0.025),
                param("屏距", "m", 0.05, 0.8, 0.4, 0.025),
            ],
            "用两组共轭距离估计焦距",
            "近轴薄透镜，虚像仅作反向延长",
        ),
        3 => (
            vec![
                theta("入射角"),
                param("玻璃折射率", "1", 1.1, 1.8, 1.5, 0.05),
                param("深度波长比", "1", 0., 2., 0.1, 0.1),
            ],
            "从全反射起点估算介质折射率比",
            "无吸收半空间，横电偏振",
        ),
        4 => (
            vec![theta("中片转角"), param("插入中片", "1", 0., 1., 1., 1.)],
            "中片转到哪里最亮？",
            "正交首尾，以首片后光强为一",
        ),
        5 => (
            vec![
                param("镜移", "nm", -1500., 1500., 0., 25.),
                lambda(),
                param("倾斜条纹数", "1", 0., 8., 3., 1.),
            ],
            "单点信号能判断镜移方向吗？",
            "空气中近正入射，镜移示意放大",
        ),
        6 => (
            vec![
                param("膜厚", "nm", 0., 1000., 100., 10.),
                param("折射率", "1", 1.1, 2., 1.5, 0.1),
                lambda(),
            ],
            "用相邻反射极小间距反推折射率",
            "空气夹膜，正入射，多束反射",
        ),
        7 => (
            vec![
                param("缝数", "1", 2., 24., 8., 1.),
                param("光栅周期", "nm", 1300., 3000., 2400., 100.),
                theta("观察角"),
            ],
            "一级谱能拆开重叠级次吗？",
            "理想窄缝，忽略闪耀和仪器展宽",
        ),
        8 => (
            vec![
                param("边带透过", "1", 0., 1., 1., 1.),
                param("每米条纹数", "1", 1., 12., 4., 1.),
                param("探针", "m", 0., 1., 0., 0.025),
            ],
            "怎样让条纹只剩均匀背景？",
            "相干照明，每米128点，有限孔径",
        ),
        _ => unreachable!(),
    };
    Spec::new(p.0, 6., p.1, p.2)
}

// Shared OPT-01/QM-01 coordinates. Probe x in mm, aperture dimensions
// in micrometres. The camera integrates before exposure compensation.
pub fn slit(a: f64, d: f64, lambda: f64, x: f64, phase: f64, visibility: f64) -> [f64; 3] {
    let s = x / x.hypot(2000.);
    let u = PI * a * s * 1000. / lambda;
    let envelope = if u == 0. { 1. } else { (u.sin() / u).powi(2) };
    let delta = TAU * d * s * 1000. / lambda + phase;
    [
        envelope * (1. + visibility * delta.cos()) * 0.5,
        envelope,
        delta,
    ]
}
pub(super) fn pixel(x: f64, irr: impl Fn(f64) -> f64) -> f64 {
    // Four-panel composite Simpson average over a 0.2 mm pixel.
    (irr(x - 0.1) + irr(x + 0.1) + 4. * (irr(x - 0.05) + irr(x + 0.05)) + 2. * irr(x)) / 12.
}

pub fn reflection(a: f64, b: f64) -> f64 {
    let q = b * a.sin();
    let z = b * a.cos();
    let r = (1. - q * q).max(0.).sqrt();
    if q >= 1. {
        1.
    } else {
        ((z - r) / (z + r)).powi(2)
    }
}
pub fn grating_power(theta: f64, l: f64, period: f64, slits: f64) -> f64 {
    let d = TAU * period * theta.sin() / l / 2.;
    if d.sin().abs() < 1e-10 {
        1.
    } else {
        ((slits * d).sin() / (slits * d.sin())).powi(2)
    }
}
fn arrow(f: &mut Frame, a: Point, r: f64, theta: f64, c: u32) -> Point {
    let b = [a[0] + r * theta.cos(), a[1] + r * theta.sin(), a[2]];
    f.line(a, b, c);
    f.ball(b, 0.012, c);
    b
}
pub fn solve(n: u8, p: &[f64], t: f64, _seed: u64) -> Frame {
    let mut f = Frame::default();
    let (a, b) = (p[0], p[1]);
    let w = t * TAU;
    match n {
        1 => {
            let x = p[3];
            let phi = p[4];
            let field = |u: f64| {
                let mut s = slit(a, b, p[2], u, phi, 1.);
                if p[5] > 0.5 {
                    s[0] = s[1] / 4.;
                }
                s
            };
            let [irr, env, phase] = field(x);
            f.read("点强", irr, "1");
            f.read("像素均强", pixel(x, |u| field(u)[0]), "1");
            f.read("包络", env, "1");
            f.read("相位差", phase, "rad");
            f.read("屏角", (x / 2000.).atan(), "rad");
            f.read("像素左界", x - 0.1, "mm");
            f.read("像素右界", x + 0.1, "mm");
            let center = 0.0013 * b;
            let half = 0.0013 * a;
            for s in [-1., 1.] {
                let u = s * center;
                f.line([u - s * half, -0.19, 0.], [0., -0.19, 0.], WHITE);
                f.line([u + s * half, -0.19, 0.], [s * 0.65, -0.19, 0.], WHITE);
                let pin = [u, -0.19, 0.];
                f.handle(pin, if s < 0. { 0 } else { 1 });
                if p[5] > 0.5 && s > 0. {
                    f.ball(pin, 0.04, PINK);
                    continue;
                }
                path(&mut f, 96, if s < 0. { BLUE } else { PINK }, |v| {
                    [
                        u * (1. - v) + x * 0.021 * v,
                        -0.19 + 0.055 * (TAU * 6. * v - w + if s < 0. { 0. } else { phase }).cos(),
                        0.46 * v,
                    ]
                });
            }
            for j in 0..2 {
                path(&mut f, 400, [MINT, GOLD][j], |v| {
                    [1.68 * v - 0.84, 0.06 + field(80. * v - 40.)[j] * 0.48, 0.46]
                });
            }
            let h = [x * 0.021, 0.06 + irr * 0.48, 0.46];
            f.line([h[0], -0.19, 0.46], h, WHITE);
            f.handle(h, 3);
            let o = [0., 0.32, -0.44];
            let y = arrow(&mut f, o, 0.12 * env.sqrt(), w, BLUE);
            if p[5] < 0.5 {
                arrow(&mut f, y, 0.12 * env.sqrt(), w + phase, PINK);
            }
            f.handle(o, 4);
            f.note = if p[5] > 0.5 {
                "遮右缝 · 青色为单缝强度，金色为归一包络"
            } else {
                "金色单缝包络，青色双缝平均强度"
            };
        }
        2 => {
            let screen = p[2];
            let slope = 1. / a - 1. / b;
            let infinity = slope.abs() < 1e-10;
            if !infinity {
                let image = -1. / slope;
                f.read("像距", image, "m");
                f.read("放大率", -image / a, "1");
                if image.abs() < 0.94 && (image / a).abs() < 3.8 {
                    f.line([image, 0., 0.], [image, -0.14 * image / a, 0.], PINK);
                }
            }
            f.read(
                "清晰实像",
                if (1. + slope * screen).abs() < 1e-8 {
                    1.
                } else {
                    0.
                },
                "1",
            );
            f.line([-0.94, 0., 0.], [0.94, 0., 0.], WHITE);
            let obj = [-a, 0.14, 0.];
            f.line([-a, 0., 0.], obj, MINT);
            f.handle(obj, 0);
            f.line([screen, -0.5, 0.], [screen, 0.5, 0.], BLUE);
            f.handle([screen, 0.5, 0.], 2);
            for d in [-b, b] {
                f.ball([d, 0., 0.], 0.022, GOLD);
            }
            f.handle([-b, 0., 0.], 1);
            path(&mut f, 48, BLUE, |u| {
                [0., 0.33 * (u * TAU).cos(), 0.33 * (u * TAU).sin()]
            });
            for i in 0..12 {
                let theta = TAU * i as f64 / 12.;
                let h = 0.18 * theta.cos();
                let z = 0.18 * theta.sin();
                let y = h * slope - 0.14 / a;
                let r = |u: f64| [u, h + y * u, z * (1. + slope * u)];
                let end = screen
                    .min(0.4 / (y.abs() + 0.01))
                    .min(0.34 / (z * slope).abs());
                f.line(obj, r(0.), GOLD);
                f.line(r(0.), r(end), GOLD);
                f.ball(r(t.fract() * end), 0.01, WHITE);
                if slope > 1e-10 {
                    let start = 0.9_f64.min(1. / slope).min(0.38 / (y.abs() + 0.01));
                    for j in 0..10 {
                        let d = -j as f64 * start * 0.1;
                        f.line(r(d), r(d - 0.05 * start), PINK);
                    }
                }
            }
            f.note = if infinity {
                "平行出射，像在无穷远"
            } else if slope > 0. {
                "虚像，粉色为反向延长线"
            } else {
                "移动屏寻找清晰实像"
            };
        }
        3 => {
            let q = b * a.sin();
            let z = b * a.cos();
            let beta = (q * q - 1.).max(0.).sqrt();
            let r = (1. - q * q).max(0.).sqrt();
            let refl = reflection(a, b);
            let amp = 2. * z / (z + r).hypot(beta);
            let h = |y: f64| amp * (-TAU * beta * y).exp();
            f.read("反射率", refl, "1");
            f.read("法向透射率", 1. - refl, "1");
            f.read("相对场幅", h(p[2]), "1");
            f.read("临界角", (1. / b).asin(), "rad");
            if beta > 0. {
                f.read("衰减深度波长比", 1. / (TAU * beta), "1");
            }
            let incoming = [-0.58 * a.sin(), -0.58 * a.cos(), 0.];
            f.line([-0.92, 0., 0.], [0.92, 0., 0.], WHITE);
            f.line(incoming, [0.; 3], GOLD);
            f.handle(incoming, 0);
            f.line([0.; 3], [-incoming[0], incoming[1], 0.], GOLD);
            for j in 0..16 {
                let y = j as f64 / 8.;
                path(&mut f, 96, BLUE, |u| {
                    [
                        1.6 * u - 0.8,
                        y * 0.29,
                        0.15 * h(y) * (TAU * (3. * q * u + r * y) - w - beta.atan2(z + r)).cos(),
                    ]
                });
            }
            f.handle([0., p[2] * 0.29, 0.], 2);
            f.note = if q > 1. {
                "空气侧倏逝场，平均法向能流为零"
            } else {
                "空气侧有透射波"
            };
        }
        4 => {
            let mid = b > 0.5;
            let r = if mid { a.cos() * a.sin() } else { 0. };
            f.read("末强", r * r, "1");
            f.read("中强", if mid { a.cos().powi(2) } else { 1. }, "1");
            f.read("初强", 1., "1");
            for j in 0..3 {
                if j == 1 && !mid {
                    continue;
                }
                let th = [0., a, PI / 2.][j];
                let x = j as f64 * 0.6 - 0.6;
                path(&mut f, 36, BLUE, |u| {
                    [x, 0.3 * (u * TAU).cos(), 0.3 * (u * TAU).sin()]
                });
                f.line(
                    [x, -0.3 * th.cos(), -0.3 * th.sin()],
                    [x, 0.3 * th.cos(), 0.3 * th.sin()],
                    WHITE,
                );
                if j == 1 {
                    f.handle([x, 0.3 * th.cos(), 0.3 * th.sin()], 0);
                }
            }
            for j in 0..68 {
                let x = j as f64 * 0.022 - 0.6;
                let (th, h) = if x >= 0.6 {
                    (PI / 2., r)
                } else if mid && x >= 0. {
                    (a, a.cos())
                } else {
                    (0., 1.)
                };
                let v = 0.24 * h * (x * 26. - w).sin();
                f.line([x, 0., 0.], [x, v * th.cos(), v * th.sin()], MINT);
            }
            f.handle([0., -0.34, 0.], 1);
            path(&mut f, 100, GOLD, |u| {
                [1.6 * u - 0.8, -0.53 + 0.16 * (u * PI).sin().powi(2), 0.2]
            });
            f.note = "光强是电场振幅的平方";
        }
        5 => {
            let phi = 2. * TAU * a / b;
            let signal = |d: f64| (1. + d.cos()) / 2.;
            f.read("中心强度", signal(phi), "1");
            f.read("周期数", 2. * a.abs() / b, "1");
            f.read("相位", phi, "rad");
            let mirror = [0.56 + a / 5000., 0., 0.];
            f.line([-0.9, 0., 0.], mirror, GOLD);
            f.line([0., -0.49, 0.], [0., 0.49, 0.], BLUE);
            f.line([-0.13, -0.13, 0.], [0.13, 0.13, 0.], WHITE);
            f.line([mirror[0], -0.13, 0.], [mirror[0], 0.13, 0.], MINT);
            f.handle(mirror, 0);
            let y = arrow(&mut f, [-0.56, 0.32, 0.], 0.12, w, GOLD);
            arrow(&mut f, y, 0.12, w + phi, BLUE);
            for i in 0..81 {
                let u = i as f64 / 80. - 0.5;
                let x = 1.65 * u;
                f.line(
                    [x, -0.54, 0.32],
                    [x, -0.54 + 0.16 * signal(phi + u * TAU * p[2]), 0.32],
                    MINT,
                );
            }
            f.note = "往返程加倍，单点无法辨别方向";
        }
        6 => {
            let airy = |d: f64, lambda: f64| {
                let r = ((1. - b) / (1. + b)).powi(2);
                let v = 4. * r * (TAU * b * d / lambda).sin().powi(2);
                v / ((1. - r).powi(2) + v)
            };
            f.read("反射率", airy(a, p[2]), "1");
            f.read("往返光程", 2. * a * b, "nm");
            f.read("上界面相变", PI, "rad");
            path(&mut f, 160, BLUE, |s| {
                [1.6 * s - 0.8, -0.5 + 0.6 * airy(1000. * s, p[2]), 0.33]
            });
            path(&mut f, 160, GOLD, |s| {
                [1.6 * s - 0.8, 0.08 + 0.6 * airy(a, 400. + 300. * s), -0.32]
            });
            f.line([-0.8, 0., 0.], [0.8, 0., 0.], WHITE);
            f.line([-0.8, 0., 0.], [0.8, -0.24, 0.], WHITE);
            let x = a / 625. - 0.8;
            f.handle([x, -a * 0.00024, 0.], 0);
            let y = arrow(&mut f, [0., 0.32, 0.], 0.12, w + PI, PINK);
            arrow(&mut f, y, 0.12, w + 2. * TAU * b * a / p[2], BLUE);
            f.note = "蓝厚度，金光谱，箭头仅示意前两束";
        }
        7 => {
            let theta = p[2];
            let freq = |u: f64, l: f64| TAU * b * u.sin() / l;
            let intensity = |u: f64, l: f64| grating_power(u, l, b, a);
            for (l, name, c, z) in [
                (600., "六百纳米", PINK, -0.3),
                (400., "四百纳米", BLUE, 0.3),
            ] {
                f.read(name, intensity(theta, l), "1");
                path(&mut f, 600, c, |u| {
                    let th = u * PI / 2.;
                    let r = 0.72 + 0.18 * intensity(th, l);
                    [r * th.sin(), r * th.cos() - 0.42, z]
                });
                let mut prev = [-0.53, 0., z];
                for i in 0..a as usize {
                    prev = arrow(&mut f, prev, 0.36 / a, w + i as f64 * freq(theta, l), c);
                }
            }
            f.read("六百纳米半宽正弦", 600. / (b * a), "1");
            f.handle([-0.53, 0., 0.], 0);
            let q = [0.72 * theta.sin(), 0.72 * theta.cos() - 0.42, 0.];
            f.line([0., -0.42, 0.], q, MINT);
            f.handle(q, 2);
            f.note = "红二级与蓝三级可重合";
        }
        8 => {
            let image = |x: f64| {
                let re = 0.5 + 0.5 * a * (TAU * b * x).cos();
                re.powi(2)
            };
            let source = |x: f64| (0.5 + 0.5 * (TAU * b * x).cos()).powi(2);
            f.read("像面强度", image(p[2]), "1");
            f.read("物面强度", source(p[2]), "1");
            f.read("边带频率", b, "1/m");
            for j in 0..129 {
                let x = j as f64 / 128.;
                let u = (x - 0.5) * 0.56;
                for (s, v, c) in [(-0.64, source(x), BLUE), (0.64, image(-x), MINT)] {
                    f.line([s + u, -0.32, 0.], [s + u, -0.32 + v * 0.6, 0.], c);
                }
            }
            for i in [-1., 0., 1.] {
                let center = [i * b * 0.02, 0., 0.];
                let h = if i == 0. { 0.5 } else { 0.25 * a };
                f.ball(center, 0.025 + 0.06 * h, if h > 0. { GOLD } else { PINK });
                arrow(&mut f, center, 0.25 * h, w + TAU * b * p[2] * i, WHITE);
            }
            f.handle([b * 0.02, 0., 0.], 0);
            f.handle([0.64 + (p[2] - 0.5) * 0.56, -0.32, 0.], 2);
            f.note = "物面，正负频率与直流，像面";
        }
        _ => unreachable!(),
    }
    f
}
