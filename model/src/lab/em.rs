//! SI unless scaled on instrument. Open circuits, ideal elements and vacuum fields.
use super::*;
use std::f64::consts::{PI, TAU};
#[cfg(test)]
mod tests;
const EPS: f64 = 8.8541878128e-12;
const C: f64 = 299792458.;
const MU: f64 = 1. / (EPS * C * C);
fn xy(x: f64, y: f64) -> Point {
    [x, y, 0.]
}
pub fn spec(n: u8) -> Spec {
    let switch = |k| param(k, "1", 0., 1., 0., 1.);
    let sign = |k| param(k, "1", -1., 1., 1., 2.);
    match n {
        1 => Spec::new(
            vec![
                param("速度", "m/s", 0., 0.2, 0.1, 0.05),
                sign("磁极"),
                sign("表笔"),
                param("磁体起点", "m", -0.2, 0.2, -0.2, 0.025),
                param("探针半径", "m", 0., 0.04, 0.02, 0.005),
            ],
            4.,
            "磁通最大时电压多少，停稳和通过有何差异",
            "开路同轴平滑场，百匝等通量，正向朝右",
        ),
        2 => Spec::new(
            vec![
                param("负电荷横轴", "m", 0.1, 0.7, 0.6, 0.05),
                switch("改立方体"),
            ],
            5.,
            "面元都有电场时，总通量也可为零吗",
            "真空正负各一纳库仑，外法向为正",
        ),
        3 => Spec::new(
            vec![
                param("直弧等势", "1", 0., 2., 0., 1.),
                param("源离心距", "m", 0.2, 0.4, 0.3, 0.05),
            ],
            4.,
            "两条路径谁做功多，沿等势面呢",
            "静电源正负各一纳库仑，试探电荷一纳库仑",
        ),
        4 => Spec::new(
            vec![
                param("横向速度", "m/s", 0.5, 2., 1., 0.5),
                sign("电荷符号"),
                param("磁场", "T", 0.5, 2., 1., 0.5),
            ],
            4.,
            "能从半径和旋向判断荷质比吗",
            "非相对论，质量一千克，电量六库仑，轴速一米每秒",
        ),
        5 => Spec::new(
            vec![
                param("电阻", "ohm", 500., 2000., 1000., 500.),
                param("电容", "F", 0.0005, 0.002, 0.001, 0.0005),
            ],
            6.,
            "同一积分环跨入板间，为何环量不变",
            "五伏阶跃充电，完整截面，无边缘场",
        ),
        6 => Spec::new(
            vec![
                param("频率", "Hz", 10., 100., 50., 5.),
                param("电阻", "ohm", 5., 40., 10., 5.),
                param("电容", "F", 0.00005, 0.0002, 0.0001, 0.000025),
                param("电感", "H", 0.05, 0.2, 1. / (PI * PI), 0.01),
            ],
            0.05,
            "换电容复核谐振能否反推电感",
            "十伏有效值，理想串联稳态解析相量",
        ),
        7 => Spec::new(
            vec![
                param("转频", "Hz", 0.5, 2., 1., 0.5),
                param("负载", "ohm", 1., 5., 1., 1.),
                switch("开路"),
            ],
            3.,
            "开路最难转的位置在哪里",
            "单位匝面积磁场积一韦伯，无自感摩擦",
        ),
        8 => Spec::new(
            vec![
                param("电场幅值", "V/m", 1., 3., 1., 1.),
                param("探距", "m", 0.1, 0.45, 0.25, 0.05),
                param("偏振", "rad", 0., PI, 0., PI / 8.),
                switch("全反射"),
            ],
            4. / C,
            "从峰时差与幅值比分别测速，驻波也成立吗",
            "真空波长一米，正向朝右，三矢量独立倍率",
        ),
        _ => unreachable!(),
    }
}
pub fn emf(x: f64, v: f64, s: f64) -> (f64, f64) {
    let k = x * x + 0.0025;
    let phi = s * 0.0001 * (0.0025 / k).powf(1.5);
    (300. * v * x * phi / k, phi)
}
/// Independent halves of the voltage integral, accumulated only through the
/// current cursor. Midpoints avoid the velocity discontinuity at the end stop.
pub fn coil_areas(p: &[f64], t: f64) -> [f64; 2] {
    let v = p[0];
    if v == 0. {
        return [0.; 2];
    }
    let end = t.min((0.2 - p[3]) / v);
    let mid = (-p[3] / v).clamp(0., end);
    [(0., mid), (mid, end)].map(|(begin, stop)| {
        let dt = (stop - begin) / 128.;
        let sum = (0..128)
            .map(|i| {
                let x = p[3] + v * (begin + dt * (i as f64 + 0.5));
                emf(x, v, p[1]).0
            })
            .sum::<f64>();
        p[2] * dt * sum
    })
}
fn field(x: f64, r: f64, s: f64) -> f64 {
    let k = x * x + 0.0009;
    s * 0.0001 * 0.05_f64.powi(3) * (k - r * r * 0.5) / (PI * 0.0016 * (r * r + k).powf(2.5))
}
fn coil(f: &mut Frame, p: &[f64], t: f64) {
    let [v, s, probe, x0, r] = [p[0], p[1], p[2], p[3], p[4]];
    let x = (x0 + t * v).min(0.2);
    let (voltage, flux) = emf(x, if x0 + t * v > 0.2 { 0. } else { v }, s);
    let pos = [x * 4., 0.16, 0.];
    f.handle(pos, 0);
    f.handle([pos[0] + 0.072 * s, 0.16, 0.], 1);
    f.line([-0.93, 0.16, 0.], [0.93, 0.16, 0.], WHITE);
    for a in [-1., 1.] {
        for j in -2..=2 {
            let y = 0.16 + j as f64 * 0.017;
            f.line(
                [pos[0], y, 0.],
                [pos[0] + a * 0.09, y, 0.],
                if a * s > 0. { PINK } else { BLUE },
            );
        }
    }
    let mut area = 0.;
    for j in 0..64 {
        let rad = 0.04 * (j as f64 + 0.5) / 64.;
        area += field(x, rad, s) * TAU * rad * 0.04 / 64.;
    }
    for j in 0..48 {
        let theta = TAU * j as f64 / 48.;
        let point = |a: f64, d: f64| [0., 0.16 + 7. * d * a.cos(), 7. * d * a.sin()];
        for off in [-0.025, 0., 0.025] {
            let shifted = |a: f64| {
                let mut q = point(a, 0.04);
                q[0] = off;
                q
            };
            f.line(shifted(theta), shifted(theta + TAU / 48.), GOLD);
        }
        if j % 4 == 0 {
            for k in 1..=6 {
                let rad = 0.04 * k as f64 / 6.;
                let mut a = point(theta, rad);
                let origin = a;
                let b = field(x, rad, s);
                a[0] = 2. * b;
                f.line(origin, a, if b >= 0. { MINT } else { PINK });
            }
        }
    }
    f.line([0., 0.51, 0.], [0.2, 0.51, 0.], WHITE);
    f.handle([0., 0.16 + 7. * r, 0.], 4);
    f.ball([0., 0.16 + 7. * r, 0.], 0.017, WHITE);
    for i in 0..100 {
        let chart = |k: i32| {
            let w = k as f64 / 100.;
            let (e, h) = emf(
                (x0 + w * 4. * v).min(0.2),
                if x0 + w * 4. * v > 0.2 { 0. } else { v },
                s,
            );
            let z = 1.6 * w - 0.8;
            [xy(z, -0.37 + 5. * probe * e), xy(z, -0.37 + 1600. * h)]
        };
        let a = chart(i);
        let b = chart(i + 1);
        f.line(a[0], b[0], MINT);
        f.line(a[1], b[1], GOLD);
    }
    f.line(xy(0.4 * t - 0.8, -0.57), xy(0.4 * t - 0.8, -0.15), WHITE);
    f.read("开路电压", voltage * probe, "V");
    f.read("单匝磁通", flux, "Wb");
    f.read("位置", x, "m");
    f.read("法向磁场", field(x, r, s), "T");
    f.read("面元积分", area, "Wb");
    f.read("毫伏表", voltage * probe * 1000., "mV");
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn norm(a: Point) -> f64 {
    dot(a, a).sqrt()
}
fn solid(a: Point, b: Point, c: Point) -> f64 {
    let cross = [
        b[1] * c[2] - b[2] * c[1],
        b[2] * c[0] - b[0] * c[2],
        b[0] * c[1] - b[1] * c[0],
    ];
    let (x, y, z) = (norm(a), norm(b), norm(c));
    2. * dot(a, cross).atan2(x * y * z + dot(a, b) * z + dot(b, c) * x + dot(a, c) * y)
}
fn gaussian(f: &mut Frame, x: f64, cube: f64, t: f64) {
    gaussian_grid(f,x,cube,t,if (x-0.4).abs()<0.09{12}else{8});
}
/// Compare two meshes with the analytic enclosed charge at the *same*
/// placement. The solid-angle formula integrates each triangle exactly;
/// residuals at machine precision need not decrease monotonically.
pub fn gauss_residuals(x:f64,cube:f64)->Option<[f64;2]>{
    if (x-0.4).abs()<1e-8{return None;}
    Some([8,12].map(|n|{
        let mut f=Frame::default();
        gaussian_grid(&mut f,x,cube,0.,n);
        (f.readings[0].1-if x>0.4{1e-9/EPS}else{0.}).abs()
    }))
}
fn gaussian_grid(f:&mut Frame,x:f64,cube:f64,t:f64,n:i32) {
    let positive = xy(-0.15, 0.);
    let negative = xy(x, 0.);
    f.ball(positive, 0.045, PINK);
    f.ball(negative, 0.045, BLUE);
    f.handle(negative, 0);
    f.handle(xy(0., 0.4), 1);
    if (x - 0.4).abs() < 1e-8 {
        f.note = "奇点落在面上，暂停积分";
        f.read("负电荷位置", x, "m");
        return;
    }
    let mut total = 0.;
    let mut local = 0.;

    for axis in 0..3 {
        for sign in [-1., 1.] {
            let project = |i: i32, j: i32| {
                let mut a = [
                    sign,
                    sign * (2. * i as f64 / n as f64 - 1.),
                    2. * j as f64 / n as f64 - 1.,
                ];
                a.rotate_right(axis);
                let r = norm(a);
                a.map(|v| 0.4 * v * (cube + (1. - cube) / r))
            };
            for i in 0..n {
                for j in 0..n {
                    let a = project(i, j);
                    let b = project(i + 1, j);
                    let c = project(i + 1, j + 1);
                    let d = project(i, j + 1);
                    let angle = |q: Point| {
                        solid(sub(a, q), sub(b, q), sub(c, q))
                            + solid(sub(a, q), sub(c, q), sub(d, q))
                    };
                    let flux = (angle(positive) - angle(negative)) * 1e-9 / (4. * PI * EPS);
                    let color = if flux >= 0. { MINT } else { PINK };
                    total += flux;
                    f.line(a, b, color);
                    let mid: Point = std::array::from_fn(|k| (a[k] + c[k]) * 0.5);
                    let mut end = mid;
                    if cube == 1. {
                        end[axis] += 0.065 * sign
                    } else {
                        end = mid.map(|v| v * 1.16);
                    }
                    if i % 2 == 0 && j % 2 == 0 {
                        f.line(mid, end, color);
                    }
                    if axis == 2
                        && sign > 0.
                        && i == (n / 2)
                        && j == (t * n as f64 / 5.).floor().min(n as f64 - 1.) as i32
                    {
                        f.ball(mid, 0.02, GOLD);
                        f.line(mid, end, WHITE);
                        local = flux;
                    }
                }
            }
        }
    }
    f.read("总通量", total, "V m");
    f.read("面元贡献", local, "V m");
    f.read("包围电量", if x > 0.4 { 1. } else { 0. }, "nC");
}
fn dipole_path(path: f64, u: f64) -> Point {
    if path == 2. {
        xy(0., u - 0.5)
    } else {
        xy(1.4 * u - 0.7, 0.16 + path * 0.36 * (PI * u).sin())
    }
}
pub fn dipole(q: Point, s: f64) -> (f64, Point) {
    let mut v = 0.;
    let mut e = [0.; 3];
    for sign in [-1., 1.] {
        let a = sub(q, xy(-sign * s, 0.));
        let r = norm(a);
        let coeff = sign * 1e-9 / (4. * PI * EPS * r);
        v += coeff;
        for k in 0..3 {
            e[k] += coeff * a[k] / (r * r);
        }
    }
    (v, e)
}
pub fn probe_path(path: f64, s: f64, u: f64) -> (Point, f64) {
    let q = dipole_path(path, u);
    let tangent = if path == 2. {
        xy(0., 1.)
    } else {
        xy(1.4, path * 0.36 * PI * (PI * u).cos())
    };
    (q, dot(dipole(q, s).1, tangent) / norm(tangent))
}
fn electro(f: &mut Frame, path: f64, s: f64, t: f64) {
    let at = |u| dipole_path(path, u);
    let pot = |q| dipole(q, s);
    let mut work = 0.;
    let mut tang = 0.;
    for j in 1..=1024 {
        let u = (j - 1) as f64 * t / 4096.;
        let h = t / 4096.;
        let d = sub(at(u + h), at(u));
        let dw = dot(pot(at(u + h * 0.5)).1, d);
        work += dw;
        if norm(d) > 0. {
            tang = dw / norm(d);
        }
        if j % 8 == 0 {
            f.line(at(u - 7. * h), at(u + h), MINT);
        }
    }
    for j in 0..=32 {
        for k in 0..=18 {
            let q = xy((j as f64 - 16.) * 0.05, (k as f64 - 9.) * 0.05);
            if q[1] == 0. {
                continue;
            }
            let v = pot(q).0;
            let z = 0.4 * (v * 0.02).tanh();
            f.line(
                [q[0], q[1], z],
                [q[0] + 0.025, q[1], z],
                if v > 0. { PINK } else { BLUE },
            );
        }
    }
    let pos = at(t / 4.);
    f.handle(pos, 0);
    f.ball(pos, 0.032, GOLD);
    for a in [-1., 1.] {
        f.ball(xy(a * s, 0.), 0.045, if a < 0. { PINK } else { BLUE });
    }
    f.read("场功", work, "nJ");
    f.read("电势", pot(pos).0, "V");
    f.read("端点预测", pot(at(0.)).0 - pot(pos).0, "nJ");
    f.read("切向场", tang, "V/m");
}
pub fn solve(n: u8, p: &[f64], t: f64, _seed: u64) -> Frame {
    let mut f = Frame::default();
    let (a, b) = (p[0], p[1]);
    match n {
        1 => coil(&mut f, p, t),
        2 => gaussian(&mut f, a, b, t),
        3 => electro(&mut f, a, b, t),
        4 => {
            let w = 6. * b * p[2];
            let radius = a / w.abs();
            let at = |h: f64| {
                [
                    -0.85 + 0.42 * h,
                    0.7 * radius * (w * h).cos(),
                    -0.7 * radius * (w * h).sin(),
                ]
            };
            for i in 0..160 {
                let u = i as f64 * t / 160.;
                f.line(at(u), at(u + t / 160.), BLUE);
            }
            let q = at(t);
            f.handle(q, 0);
            f.ball(q, 0.035, MINT);
            f.line(q, [q[0], 0., 0.], PINK);
            f.line([-0.85, 0., 0.], [0.85, 0., 0.], WHITE);
            f.line(
                q,
                [
                    q[0] + 0.12,
                    q[1] - 0.12 * radius * w * (w * t).sin(),
                    q[2] - 0.12 * radius * w * (w * t).cos(),
                ],
                GOLD,
            );
            f.read("回旋半径", radius, "m");
            f.read("周期", TAU / w.abs(), "s");
            f.read("角速度", -w, "rad/s");
            f.read("动能", 0.5 * (a * a + 1.), "J");
            f.read("螺距", TAU / w.abs(), "m");
        }
        5 => {
            let v = 5. * (1. - (-t / (a * b)).exp());
            let i = (5. - v) / a;
            for sign in [-1., 1.] {
                f.line(xy(sign * 0.16, 0.), xy(sign * 0.85, 0.), WHITE);
                for k in -5..=5 {
                    let y = k as f64 * 0.065;
                    f.line([sign * 0.16, y, -0.24], [sign * 0.16, y, 0.24], BLUE);
                }
            }
            for k in -3..=3 {
                let y = k as f64 * 0.08;
                f.line(xy(-0.14, y), xy(-0.14 + 0.055 * v, y), GOLD);
            }
            for j in 0..48 {
                let point = |k: i32, x: f64| {
                    [
                        x,
                        0.36 * (k as f64 * TAU / 48.).sin(),
                        0.36 * (k as f64 * TAU / 48.).cos(),
                    ]
                };
                let q = point(j, -0.5);
                f.line(q, point(j + 1, -0.5), MINT);
                if j % 4 == 0 {
                    f.line(q, xy(0., 0.), PINK);
                    f.line(q, xy(-0.5, 0.), BLUE);
                }
            }
            f.handle(xy(-0.5, 0.), 0);
            f.handle(xy(0.16, 0.2), 1);
            f.read("板压", v, "V");
            f.read("导线电流", i, "A");
            f.read("位移电流", b * 5. / (a * b) * (-t / (a * b)).exp(), "A");
            f.read("环量", MU * i, "T m");
        }
        6 => {
            let w = TAU * a;
            let l = p[3];
            let c = p[2];
            let current = |w: f64| 10. / b.hypot(w * l - 1. / (w * c));
            let i = current(w);
            let vl = w * l * i;
            let vc = i / (w * c);
            let angle = w * t;
            let rot = |x: f64, y: f64| {
                let d = 0.45 / (i * b + vl + vc);
                [
                    -0.48 + d * (angle.cos() * x - angle.sin() * y),
                    d * (angle.sin() * x + angle.cos() * y),
                    0.,
                ]
            };
            let q = rot(i * b, 0.);
            let r = rot(i * b, vl);
            f.line(rot(0., 0.), q, MINT);
            f.line(q, r, GOLD);
            f.line(r, rot(i * b, vl - vc), PINK);
            let at = |freq: f64| xy(0.08 + 0.008 * freq, -0.35 + 0.4 * current(TAU * freq));
            for j in 1..100 {
                f.line(at(j as f64), at(j as f64 + 1.), BLUE);
            }
            f.handle(at(a), 0);
            f.handle(q, 1);
            f.ball(at(a), 0.03, WHITE);
            f.read("有效电流", i, "A");
            f.read("电感电压", vl, "V");
            f.read("电容电压", vc, "V");
            f.read("磁场能", l * (i * angle.cos()).powi(2), "J");
            f.read("电场能", c * (vc * angle.sin()).powi(2), "J");
        }
        7 => {
            let w = TAU * a;
            let theta = w * t;
            let e = w * theta.sin();
            let i = e * (1. - p[2]) / b;
            let torque = -i * theta.sin();
            for s in [-1., 1.] {
                let at = |z: f64, h: f64| [0.4 * z * theta.cos(), 0.26 * h, 0.4 * z * theta.sin()];
                f.line(at(s, -1.), at(s, 1.), MINT);
                f.line(at(-1., s), at(1., s), GOLD);
                let q = at(s, 0.);
                f.line(q, [q[0] + 0.02 * s * i, 0., q[2]], PINK);
                f.line(xy(0.62 * s, -0.42), xy(0.62 * s, 0.42), BLUE);
            }
            f.handle([0.4 * theta.cos(), 0., 0.4 * theta.sin()], 0);
            f.read("电动势", e, "V");
            f.read("反扭矩", torque, "N m");
            f.read("负载电流", i, "A");
            f.read("机械输入", -w * torque, "W");
            f.read("焦耳热功率", i * i * b, "W");
        }
        8 => {
            let pol = p[2];
            let back = p[3];
            let fields = |x: f64| {
                let l = a * (TAU * (x - C * t)).cos();
                let r = back * a * (TAU * (x + C * t)).cos();
                (l + r, (l - r) / C)
            };
            for j in 0..=48 {
                let x = j as f64 / 24. - 1.;
                let q = xy(0.8 * x, 0.);
                let (e, h) = fields(x);
                f.line(q, [q[0], 0.08 * e * pol.cos(), 0.08 * e * pol.sin()], BLUE);
                f.line(
                    q,
                    [q[0], -0.08 * h * C * pol.sin(), 0.08 * h * C * pol.cos()],
                    GOLD,
                );
                f.line(q, [q[0] + 0.015 * e * h * C, 0., 0.], MINT);
            }
            for x in [0., b] {
                f.line([0.8 * x, -0.46, 0.], [0.8 * x, 0.46, 0.], WHITE);
            }
            f.handle(xy(0.8 * b, 0.), 1);
            f.handle(xy(0., 0.), 0);
            let (e, h) = fields(b);
            f.read(
                "平均能流",
                a * a * (1. - back * back) / (2. * C * MU),
                "W/m^2",
            );
            if back == 0. {
                f.read("峰时差", b / C, "s");
                f.read("电场幅值", a, "V/m");
                f.read("磁场幅值", a / C, "T");
            } else {
                f.note = "驻波禁用单向测速";
            }
            f.read("瞬时能流", e * h / MU, "W/m^2");
        }
        _ => unreachable!(),
    }
    f
}
