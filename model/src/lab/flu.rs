//! Incompressible teaching models and the sampled DFG 2D-2 wake.
use super::*;
use std::f64::consts::PI;
#[cfg(test)]
mod tests;
const G: f64 = 9.81;
pub fn spec(n: u8) -> Spec {
    let m = minmax;
    let u = |name, d| param(name, "m/s", 0.05, 0.2, d, 0.05);
    let mu = || param("黏度", "Pa s", 0.1, 0.5, 0.1, 0.1);
    match n {
        1 => Spec::new(
            vec![
                param("探针深度", "m", 0., 1., 0.5, 0.1),
                param("密度", "kg/m^3", 800., 1200., 1000., 100.),
                param("容器", "1", 0., 2., 0., 1.),
            ],
            4.,
            "同深换容器，压差能反推密度吗",
            "静液同外压，不计毛细",
        ),
        2 => Spec::new(
            vec![
                param("密度比", "1", 0.1, 1., 0.5, 0.1),
                param("下压", "m", 0., 0.8, 0., 0.1),
            ],
            4.,
            "调到中性浮力，再下压会怎样",
            "刚性密封筒高一米，截面零点一平方米",
        ),
        3 => Spec::new(
            vec![
                param("面积比", "1", 0.3, 1., 0.5, 0.1),
                param("入口流速", "m/s", 0.5, 2., 1., 0.5),
                param("损失系数", "1", 0., 0.5, 0., 0.1),
                param("流量环", "m", -1., 1., 0., 0.1),
            ],
            4.,
            "用速度估计面积比，静压能复核吗",
            "一维定常水流，等高，入口截面零点零一平方米",
        ),
        4 => Spec::new(
            vec![
                param("管半径", "m", 0.001, 0.004, 0.001, 0.001),
                param("黏度", "Pa s", 0.01, 0.1, 0.01, 0.01),
            ],
            10.,
            "翻倍管径，流量增加多少",
            "充分发展层流，管长一米，压差一千帕",
        ),
        5 => Spec::new(
            vec![
                param("板距", "m", 0.005, 0.02, 0.01, 0.005),
                u("上板速度", 0.1),
                mu(),
                m("切片比", 0.5),
            ],
            5.,
            "板距减半，剪切应力如何改变",
            "稳态无滑移，无压差，忽略边缘",
        ),
        6 => Spec::new(
            vec![
                param("半径", "m", 0.0001, 0.0003, 0.0001, 0.0001),
                mu(),
                param("上门量程比", "1", 0.05, 0.4, 0.2, 0.05),
                param("下门量程比", "1", 0.55, 0.9, 0.7, 0.05),
            ],
            0.02,
            "加倍半径，用终速辨别阻力规律",
            "斯托克斯准稳态，无壁面与历史力",
        ),
        7 => Spec::new(
            vec![
                param("角速度", "rad/s", 1., 5., 3., 1.),
                param("切线半径", "m", 0., 0.25, 0.2, 0.025),
                param("共转", "1", 0., 1., 0., 1.),
            ],
            6.,
            "由径向斜率估重力，再换转速复核",
            "整体共转，无启动过程，桶底全覆盖",
        ),
        8 => Spec::new(
            vec![
                param("探针横轴", "m", 0.3, 1.7, 0.5, 0.1),
                param("探针高度", "m", 0.05, 0.35, 0.2, 0.05),
                param("涡流轨迹", "1", 0., 3., 0., 1.),
            ],
            5.,
            "相邻升力谷值，涡量同相吗",
            "二维切片 DFG Re100 步距0.02m 0.01s",
        ),
        _ => unreachable!(),
    }
}
fn minmax(name: Text, d: f64) -> Param {
    param(name, "1", 0., 1., d, 0.1)
}

/// Displacement and velocity for a sphere released from rest. Keep the two
/// gates in the calibrated measuring range at every radius and viscosity.
fn stokes(t: f64, tau: f64, terminal: f64) -> (f64, f64) {
    let v = terminal * (1. - (-t / tau).exp());
    (t * terminal - v * tau, v)
}

pub fn stokes_gates(p: &[f64]) -> [(f64, f64, f64); 2] {
    let (radius, mu) = (p[0], p[1]);
    let tau = 2. * radius * radius * 2000. / (9. * mu);
    let terminal = G * tau * 0.5;
    [p[2], p[3]].map(|fraction| {
        let x = fraction * terminal * 0.02;
        let (mut lo, mut hi) = (0., 0.02);
        for _ in 0..36 {
            let mid = (lo + hi) * 0.5;
            if stokes(mid, tau, terminal).0 < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (x, hi, stokes(hi, tau, terminal).1)
    })
}
/// Cross-section in units of inlet area. Continuity gives dT/dx=A(x)/u0.
/// Integrate the linear taper exactly, then invert that monotone transit
/// function. This keeps both ends of a 50 ms dye slug on one material path
/// instead of snapping them independently to a 2 cm display grid.
pub fn area_ratio(x: f64, throat: f64) -> f64 {
    throat + (1. - throat) * ((x.abs() - 0.15) / 0.55).clamp(0., 1.)
}
pub fn dye_interval(throat: f64, inlet: f64, age: f64) -> Option<[f64; 2]> {
    let primitive = |d: f64| {
        let ramp = (d - 0.15).clamp(0., 0.55);
        throat * d + (1. - throat) * (ramp * ramp / 1.1 + (d - 0.70).max(0.))
    };
    let mid = primitive(1.);
    if age < 0. || (age - 0.05) * inlet > 2. * mid {
        return None;
    }
    Some([age - 0.05, age].map(|elapsed| {
        let goal = (elapsed * inlet - mid).clamp(-mid, mid);
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..32 {
            let u = (lo + hi) * 0.5;
            if primitive(u) < goal.abs() {
                lo = u;
            } else {
                hi = u;
            }
        }
        goal.signum() * (lo + hi) * 0.5
    }))
}
#[test]
fn venturi_equal_injection_time() {
    let extent = |t| {
        let [a, b] = dye_interval(0.5, 1., t).unwrap();
        b - a
    };
    assert!((extent(0.15) - 0.05).abs() < 1e-8);
    assert!((extent(0.81) - 0.10).abs() < 1e-8);
    assert!(dye_interval(0.5, 1., 1.7).is_none());
}
pub fn solve(n: u8, p: &[f64], t: f64, _seed: u64) -> Frame {
    let mut f = Frame::default();
    let (a, b) = (p[0], p[1]);
    let q = |x: f64, y: f64| [x, y, 0.];
    match n {
        1 => {
            let pressure = b * G * a;
            for j in 0..3 {
                let x = -0.72 + j as f64 * 0.62;
                let wall = |s: f64, h: f64| {
                    q(
                        x + s * [0.085, 0.22, 0.13][j]
                            + if j == 2 { 0.1 * (h * 6.).sin() } else { 0. },
                        0.5 - h,
                    )
                };
                for s in [-1., 1.] {
                    for k in 1..=20 {
                        let h = k as f64 / 20.;
                        let w = wall(s, h);
                        f.line(wall(s, h - 0.05), w, WHITE);
                        if k % 4 == 0 {
                            let slope = if j == 2 { 0.6 * (h * 6.).cos() } else { 0. };
                            let d = s * b * h * 0.0001 / slope.hypot(1.);
                            f.line(w, q(w[0] + d, w[1] + slope * d), PINK);
                        }
                    }
                }
                for h in [0., a, 1.] {
                    f.line(wall(-1., h), wall(1., h), if h == a { MINT } else { BLUE });
                }
                let probe = q((wall(-1., a)[0] + wall(1., a)[0]) / 2., 0.5 - a);
                if j == p[2] as usize {
                    f.handle(probe, 0);
                    f.ball(probe, 0.038, GOLD);
                }
            }
            f.read("表压", pressure, "Pa");
            f.read("压强梯度", b * G, "Pa/m");
        }
        2 => {
            let d = (a + b).min(1.);
            let y = 0.12 - 0.52 * (a + b);
            let obj = q(-0.25, y + 0.52);
            f.handle(obj, 0);
            f.handle(q(-0.25, y), 1);
            f.line(q(-0.85, 0.12), q(0.27, 0.12), BLUE);
            for x in [-0.47, -0.03] {
                f.line(q(x, y), q(x, y + 0.52), WHITE);
            }
            for h in [y, y + 0.52] {
                f.line(q(-0.47, h), q(-0.03, h), WHITE);
            }
            for j in 1..=10 {
                let h = y + 0.52 * (j as f64 - 0.5) / 10.;
                if j as f64 <= 10. * a + 0.01 {
                    f.line(q(-0.4, h), q(-0.1, h), GOLD);
                }
                if j as f64 <= 10. * d + 0.01 {
                    f.line(q(0.42, h - y - 0.4), q(0.68, h - y - 0.4), BLUE);
                }
            }
            f.line(q(-0.55, y + 0.25), q(-0.55, y + 0.25 + 0.25 * d), MINT);
            f.line(q(0.05, y + 0.25), q(0.05, y + 0.25 - 0.25 * a), PINK);
            f.read("浸没比", d, "1");
            f.read("浮力", 100. * G * d, "N");
            f.read("重力", 100. * G * a, "N");
            f.read("下压力", 100. * G * (d - a), "N");
            f.read("排量", 0.1 * d, "m^3");
        }
        3 => {
            let area = |x: f64| area_ratio(x, a);
            let pos = p[3];
            let v = b / area(pos);
            let loss = 500. * p[2] * (b / a).powi(2) * ((pos + 0.7) / 0.7).clamp(0., 1.);
            f.handle(q(0., 0.34 * a.sqrt()), 0);
            f.handle(q(0.85 * pos, 0.), 3);

            for i in 0..100 {
                let x = i as f64 * 0.02 - 1.;
                let r = 0.34 * area(x).sqrt();

                for s in [-1., 1.] {
                    f.line(
                        q(0.85 * x, s * r),
                        q(0.85 * (x + 0.02), s * 0.34 * area(x + 0.02).sqrt()),
                        WHITE,
                    );
                }

                f.ball(q(0.85 * x, 0.54 - 0.12 * area(x)), 0.008, GOLD);
            }
            for n in 0..=(t / 0.18).floor() as i32 {
                if let Some([trailing, leading]) = dye_interval(a, b, t - n as f64 * 0.18) {
                    for x in [trailing, leading] {
                        let radius = 0.34 * area(x).sqrt();
                        f.line(q(0.85 * x, -radius), q(0.85 * x, radius), MINT);
                    }
                }
            }
            f.line(q(pos * 0.85, -0.34), q(pos * 0.85, 0.34), PINK);
            f.read("流速", v, "m/s");
            f.read("静压降", 500. * (v * v - b * b) + loss, "Pa");
            f.read("总压损失", loss, "Pa");
            f.read("流量", 0.01 * b, "m^3/s");
            f.read("动压", 500. * v * v, "Pa");
        }
        4 | 5 => {
            let tube = n == 4;
            let max = if tube { 1000. * a * a / (4. * b) } else { b };
            let h = if tube { 100. * a } else { 20. * a };
            f.handle(q(-0.75, h), 0);
            f.handle(q(0.65, h), 1);
            for s in [-1., 1.] {
                f.line(q(-0.85, s * h), q(0.85, s * h), WHITE);
            }
            for i in 0..=24 {
                let y = i as f64 / 12. - 1.;
                let v = if tube {
                    max * (1. - y * y)
                } else {
                    max * (y + 1.) * 0.5
                };
                // A dye sheet leaves the outlet. Wrapping it would inject
                // material again and make the profile jump backwards.
                if v * t <= 1. {
                    let x = -0.84 + 1.68 * v * t;
                    f.ball(q(x, y * h), 0.015, MINT);
                }
                f.line([-0.8, y * h, 0.18], [-0.8 + v * 2., y * h, 0.18], BLUE);
            }
            if tube {
                let avg = max / 2.;
                f.read("流量", avg * PI * a * a, "m^3/s");
                f.read("中心速度", max, "m/s");
                f.read("平均速度", avg, "m/s");
                f.read("雷诺数", 2000. * a * avg / b, "1");
            } else {
                let y = h * (2. * p[3] - 1.);
                f.line(q(-0.8, y), q(0.8, y), PINK);
                f.handle(q(0., y), 3);
                f.read("切向速度", b * p[3], "m/s");
                f.read("剪应力", p[2] * b / a, "Pa");
            }
        }
        6 => {
            let tau = 2. * a * a * 2000. / (9. * b);
            let vinf = G * tau * 0.5;
            let (x, v) = stokes(t, tau, vinf);
            let y = 0.45 - 0.85 * x / (0.02 * vinf);
            f.ball(q(-0.35, y), 350. * a, BLUE);
            f.handle(q(-0.35, y), 0);
            for s in [-1., 1.] {
                f.line(q(-0.35 + s * 0.2, -0.5), q(-0.35 + s * 0.2, 0.55), WHITE);
                let i = if s < 0. { 0 } else { 1 };
                let h = 0.45 - 0.85 * p.get(2 + i).copied().unwrap_or([0.2, 0.7][i]);
                f.line(q(-0.56, h), q(-0.14, h), GOLD);
                f.handle(q(-0.56, h), 2 + i);
            }
            f.line(q(-0.35, y), q(-0.35, y - 0.3 * (1. - v / vinf)), PINK);
            for i in 0..=48 {
                let z = i as f64 / 48.;
                f.ball(
                    q(0.05 + 0.76 * z, -0.4 + 0.8 * (1. - (-t * z / tau).exp())),
                    0.009,
                    MINT,
                );
            }
            f.read("球速", v, "m/s");
            f.read("雷诺数", 2000. * a * vinf / b, "1");
            f.read("下落距离", x, "m");
            f.read("预测终速", vinf, "m/s");
            f.note = if f.readings[1].1 >= 0.01 {
                "超出低雷诺数验收范围，减小微球或增黏"
            } else {
                "球径示意放大，测程随终速标定"
            };
        }
        7 => {
            let height = |x: f64| a * a * x * x / (2. * G);
            let angle = if p[2] == 0. { t * a } else { 0. };
            let at = |r: f64, phi: f64| {
                [
                    r * 2.4 * phi.cos(),
                    height(r) * 8. - 0.3,
                    r * 2. * phi.sin(),
                ]
            };
            for i in 0..=6 {
                let r = 0.25 * i as f64 / 6.;
                for j in 0..48 {
                    let u = j as f64 * PI / 24.;
                    f.line(at(r, u), at(r, u + PI / 24.), BLUE);
                }
            }
            f.line(at(-0.25, angle), at(0.25, angle), WHITE);
            let probe = at(b, angle);
            f.handle(probe, 1);
            f.handle(at(0.25, angle), 0);
            f.ball(probe, 0.035, MINT);
            for j in 0..=24 {
                let x = j as f64 * 0.25 / 24.;
                f.ball([0.66 + 3. * x * x, height(x) * 8. - 0.3, 0.], 0.011, GOLD);
            }
            f.read("相对高度", height(b), "m");
            f.read("斜率", a * a / (2. * G), "1/m");
        }
        8 => wake::slice(&mut f, p, t),
        _ => unreachable!(),
    }
    f
}
mod wake;
