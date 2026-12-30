//! Mechanics stations 2-8. The pendulum retains its independent 240 Hz engine.
use super::*;
use std::cell::RefCell;
use std::f64::consts::{PI, TAU};
#[cfg(test)]
mod tests;
const G: f64 = 9.81;
fn xy(x: f64, y: f64) -> Point {
    [x, y, 0.]
}
pub fn spec(n: u8) -> Spec {
    let bit = |k| param(k, "1", 0., 1., 0., 1.);
    let refine = || param("加密倍数", "1", 1., 2., 1., 1.);
    match n {
        2 => Spec::new(
            vec![
                param("水平初速", "m/s", 0.5, 4., 1., 0.5),
                param("高度", "m", 0.5, 2., 1., 0.5),
                param("线阻率", "1/s", 0., 1., 0., 0.25),
            ],
            1.,
            "用上半段定位接球盘，翻倍初速会更晚落地吗",
            "匀强重力，线性阻力可调，频闪间隔零点零五秒",
        ),
        3 => Spec::new(
            vec![
                param("坡角", "rad", PI / 12., PI / 4., PI / 6., PI / 36.),
                bit("球环换芯"),
            ],
            4.,
            "由终点速度反推惯量，换芯后谁先到",
            "两米斜坡，质量各一千克，纯滚动无滑移",
        ),
        4 => Spec::new(
            vec![
                param("恢复系数", "1", 0., 1., 1., 0.1),
                param("次盘质量", "kg", 0.5, 3., 1., 0.5),
                param("偏心比", "1", 0., 0.95, 0., 0.05),
                bit("质心系"),
            ],
            2.,
            "用法向相对速度估恢复系数，动能损失多少",
            "光滑双盘，首盘一千克，忽略自旋",
        ),
        5 => Spec::new(
            vec![
                param("末惯量比", "1", 0.3, 1., 0.5, 0.1),
                param("初角速度", "rad/s", 0.5, 3., 1., 0.5),
            ],
            4.,
            "惯量减半，角速度和能量如何改变",
            "一对一千克配重，初半径一米，轻轨道无外矩",
        ),
        6 => Spec::new(
            vec![
                param("偏心率", "1", 0., 0.8, 0.5, 0.1),
                param("积分段数", "1", 6., 48., 12., 6.),
                param("轨道倾角", "rad", 0., PI / 2., 0., PI / 12.),
            ],
            TAU,
            "哪块扇区面积可疑，减半步长复核",
            "无摄动，半长轴一米，引力参数一立方米每秒平方",
        ),
        7 => Spec::new(
            vec![
                param(
                    "扰动",
                    "rad",
                    0.,
                    0.001,
                    0.01f64.to_radians(),
                    0.01f64.to_radians(),
                ),
                param("初角", "rad", 0.1, 3., 2., 0.1),
                refine(),
            ],
            20.,
            "去掉扰动再减半步长，何时分离",
            "等长一米等质量，初静止无阻尼，单次分离不足以判混沌",
        ),
        8 => Spec::new(
            vec![
                param("控制量", "1", 0.5, 35., 28., 0.5),
                refine(),
                param("截面角", "rad", 0., PI, 0., PI / 18.),
            ],
            100.,
            "小控制量时停在哪里，双翼占比随步长怎样变",
            "无量纲状态，正向穿越，轨迹不代表空气质点",
        ),
        _ => unreachable!(),
    }
}
fn projectile(f: &mut Frame, v: f64, h: f64, b: f64, t: f64) {
    let state = |u: f64| {
        let y = if b < 1e-8 { u } else { -(-b * u).exp_m1() / b };
        let fall = if b < 1e-8 { 0.5 * u * u } else { (u - y) / b };
        [v * y, h - G * fall, v * (-b * u).exp(), -G * y]
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..48 {
        let mid = 0.5 * (lo + hi);
        if state(mid)[1] > 0. {
            lo = mid
        } else {
            hi = mid
        }
    }
    let time = t.min(hi);
    let [x, y, vx, vy] = state(time);
    let at = |x: f64, y: f64| xy(-0.72 + 0.48 * x, -0.48 + 0.5 * y);
    let q = at(x, y);
    f.line(at(-0.2, 0.), at(3.3, 0.), WHITE);
    f.line(at(0., h), at(0.16 * v, h), GOLD);
    f.handle(at(0.16 * v, h), 0);
    f.handle(at(0., h), 1);
    for j in 0..=(time / 0.05).floor() as usize {
        let u = j as f64 * 0.05;
        let [a, b, _, _] = state(u);
        for (x, z, c) in [(a, 0., MINT), (0., 0.14, BLUE)] {
            let mut point = at(x, b);
            point[2] = z;
            f.ball(point, 0.012, c);
        }
        f.line(at(a, b), [at(a, 0.)[0], -0.48, -0.5 * u], GOLD);
        f.line(at(a, b), [-0.72, at(0., b)[1], -0.5 * u], BLUE);
    }
    f.ball(q, 0.04, MINT);
    f.ball([-0.72, q[1], 0.14], 0.04, BLUE);
    f.line(q, [q[0] + vx * 0.052, q[1], 0.], GOLD);
    f.line(q, [q[0], q[1] + vy * 0.032, 0.], PINK);
    f.read("已飞时间", time, "s");
    f.read("水平位移", x, "m");
    f.read("水平速度", vx, "m/s");
    f.read("竖直速度", vy, "m/s");
    f.read("高度", y.max(0.), "m");
    if t >= hi {
        f.read("落地时刻", hi, "s");
        f.read("落地时差", 0., "s");
    }
}
fn ramp(f: &mut Frame, angle: f64, swap: bool, t: f64) {
    let mut energies = vec![];
    for j in 0..3 {
        let index = if swap { 2 - j } else { j };
        let beta = [0.4, 0.5, 1.][index];
        let a = G * angle.sin() / (1. + beta);
        let travel = (4. / a).sqrt();
        let v = a * t.min(travel);
        let s = v * v / (2. * a);
        let z = j as f64 * 0.3 - 0.3;
        let at = |d: f64| {
            [
                0.66 * (d - 1.) * angle.cos() - 0.19,
                0.05 - 0.66 * (d - 1.) * angle.sin() + z * 0.24,
                z,
            ]
        };
        let q = at(s);
        let color = [BLUE, MINT, GOLD][index];
        f.handle(q, if j == 0 { 0 } else { 1 });
        f.line(at(0.), at(2.), WHITE);
        let center = [q[0] + 0.068 * angle.sin(), q[1] + 0.068 * angle.cos(), z];
        let radius = 0.068 * if index == 0 { 0.7 } else { 1. };
        for i in 0..24 {
            let pt = |k: i32| {
                let phase = k as f64 * TAU / 24. - 10. * s;
                [
                    center[0] + radius * phase.cos(),
                    center[1] + radius * phase.sin(),
                    z,
                ]
            };
            f.line(pt(i), pt(i + 1), color);
            if i % 6 == 0 {
                f.line(pt(i), center, WHITE);
            }
        }
        f.ball(center, if index == 2 { 0.012 } else { radius * 0.6 }, color);
        let ke = 0.5 * v * v;
        let x = 0.56 + j as f64 * 0.14;
        f.line(xy(x, -0.46), xy(x, -0.46 + 0.06 * ke), MINT);
        f.line(
            xy(x, -0.46 + 0.06 * ke),
            xy(x, -0.46 + 0.06 * ke * (1. + beta)),
            GOLD,
        );
        f.read(["甲速度", "乙速度", "丙速度"][j], v, "m/s");
        energies.push((ke, beta * ke, travel));
    }
    for (i, (k, r, end)) in energies.into_iter().enumerate() {
        f.read(["甲平动", "乙平动", "丙平动"][i], k, "J");
        f.read(["甲转动", "乙转动", "丙转动"][i], r, "J");
        if t >= end {
            f.read(["甲到达", "乙到达", "丙到达"][i], end, "s");
        }
    }
    f.read("接触点速度", 0., "m/s");
}
fn collision(f: &mut Frame, p: &[f64], t: f64) {
    let (e, m, h) = (p[0], p[1], p[2]);
    let nx = (1. - h * h).sqrt();
    let change = if t >= 1. {
        (1. + e) * nx * m / (1. + m)
    } else {
        0.
    };
    let frame = p[3] / (1. + m);
    let u = 1. - nx * change - frame;
    let v = nx * change / m - frame;
    let a = -h * change;
    let b = h * change / m;
    for (x, y, vx, vy, col, k) in [
        (-0.12 * nx, -0.12 * h, u, a, MINT, 0),
        (0.12 * nx, 0.12 * h, v, b, GOLD, 1),
    ] {
        let q = xy(0.55 * (x + vx * (t - 1.)), 0.55 * (y + vy * (t - 1.)));
        f.ball(q, 0.066, col);
        f.handle(q, k);
        f.line(q, xy(q[0] + 0.17 * vx, q[1] + 0.17 * vy), col);
    }
    let cm = xy(
        0.55 * (0.12 * nx * (m - 1.) / (1. + m) + (t - 1.) * (1. / (1. + m) - frame)),
        0.55 * 0.12 * h * (m - 1.) / (m + 1.),
    );
    f.handle(cm, 3);
    f.ball([cm[0], cm[1], 0.1], 0.017, WHITE);
    f.read("甲横速", u, "m/s");
    f.read("乙横速", v, "m/s");
    f.read("横动量", u + m * v, "kg m/s");
    f.read("纵动量", a + m * b, "kg m/s");
    f.read("总动能", 0.5 * (u * u + a * a + m * (v * v + b * b)), "J");
}
fn rotor(f: &mut Frame, ratio: f64, w: f64, t: f64) {
    // Linear interpolation in 1/I with cubic ease, so theta is analytic.
    let s = (t / 2.).min(1.);
    let k = 1. / ratio - 1.;
    let angle = |u: f64| {
        let h = (u / 2.).min(1.);
        w * (2. * (h + k * (h.powi(3) - 0.5 * h.powi(4))) + (u - 2.).max(0.) / ratio)
    };
    let a = angle(t);
    let scale = 1. + k * s * s * (3. - 2. * s);
    let r = scale.sqrt().recip();
    let dr = -1.5 * k * s * (1. - s) * r.powi(3);
    let point = |d: f64, a: f64| [d * 0.5 * a.cos(), 0.28 * d * a.sin(), 0.32 * d * a.sin()];
    for j in 1..=48 {
        let x = j as f64 * TAU / 48.;
        f.line(point(1., x), point(1., x - TAU / 48.), WHITE);
    }
    for j in 0..=(t * 10.).floor() as usize {
        f.ball(point(1., angle(j as f64 * 0.1)), 0.011, BLUE);
    }
    f.line(point(-1., a), point(1., a), GOLD);
    for sign in [-1., 1.] {
        let q = point(sign * r, a);
        f.ball(q, 0.05, MINT);
        f.handle(q, if sign > 0. { 0 } else { 1 });
    }
    let kinetic = w * w * scale;
    f.read("角速度", w * scale, "rad/s");
    f.read("转动能", kinetic, "J");
    f.read("角动量", 2. * r * r * w * scale, "kg m^2/s");
    f.read("径向能", dr * dr, "J");
    f.read("执行功", kinetic + dr * dr - w * w, "J");
    f.read("惯量", 2. * r * r, "kg m^2");
}
fn satellite(f: &mut Frame, e: f64, k: usize, a: f64, t: f64) {
    let b = (1. - e * e).sqrt();
    let at = |u: f64| {
        let w = super::ast::anomaly(e, u);
        [w.cos() - e, b * w.sin()]
    };
    let point = |[x, y]: [f64; 2]| [0.5 * (x + e), 0.5 * y * a.cos(), 0.5 * y * a.sin()];
    let focus = point([0., 0.]);
    f.ball(focus, 0.042, GOLD);
    f.handle(focus, 2);
    let m = ((t / TAU * 24. + 1e-10).floor() as usize).min(24);
    let mut last = None;
    for j in 0..24 {
        let mut sum = 0.;
        let step = |h: usize| at((j as f64 + h as f64 / k as f64) / 24.);
        for i in 0..k {
            let u = step(i);
            let v = step(i + 1);
            sum += 0.5 * (u[0] * v[1] - u[1] * v[0]);
            f.line(point(u), point(v), if j < m { MINT } else { WHITE });
        }
        if j < m {
            f.line(focus, point(step(0)), if j % 2 == 0 { PINK } else { BLUE });
            last = Some(sum);
        }
    }
    let a = at(t / TAU);
    let r = a[0].hypot(a[1]);
    let q = point(a);
    f.ball(q, 0.03, MINT);
    f.line(focus, q, GOLD);
    f.handle(q, 0);
    f.read("速率", (2. / r - 1.).sqrt(), "m/s");
    if let Some(area) = last {
        f.read("最近扫面", area, "m^2");
    }
    f.read("半径", r, "m");
}
type State = [f64; 4];
fn rk4(y: State, h: f64, d: impl Fn(State) -> State) -> State {
    let shifted = |z: State, a: f64| std::array::from_fn(|i| y[i] + h * z[i] * a);
    let k = d(y);
    let l = d(shifted(k, 0.5));
    let m = d(shifted(l, 0.5));
    let n = d(shifted(m, 1.));
    std::array::from_fn(|i| y[i] + h * (k[i] + 2. * l[i] + 2. * m[i] + n[i]) / 6.)
}
struct Trace {
    key: [f64; 3],
    history: Vec<[State; 2]>,
}
thread_local! {
static CHAOS:RefCell<Option<Trace>>=const{RefCell::new(None)};
}
fn chaotic(f: &mut Frame, lorenz: bool, p: &[f64], t: f64) {
    let h = if lorenz {
        1. / (240. * p[1])
    } else {
        1. / (240. * p[2])
    };
    let key = [if lorenz { -p[0] } else { p[0] }, p[1], p[2]];
    let deriv = |[a, b, u, v]: State| {
        if lorenz {
            [10. * (b - a), a * (p[0] - u) - b, a * b - 8. * u / 3., 0.]
        } else {
            let (s, c) = (a - b).sin_cos();
            let z = -G * b.sin() + s * u * u;
            let x = (-2. * G * a.sin() - s * v * v - c * z) / (2. - c * c);
            [u, v, x, z - c * x]
        }
    };
    let first = |a: f64| [0.225 * a.sin(), 0.09 - 0.225 * a.cos(), 0.];
    let at = |[a, b, c, _]: State| {
        if lorenz {
            [a * 0.023, b * 0.017, (c - 25.) * 0.018]
        } else {
            let q = first(a);
            [q[0] + 0.225 * b.sin(), q[1] - 0.225 * b.cos(), 0.]
        }
    };
    let dist = |[u, v]: [State; 2]| {
        let a = at(u);
        let b = at(v);
        if lorenz {
            (u[0] - v[0]).hypot(u[1] - v[1]).hypot(u[2] - v[2])
        } else {
            (a[0] - b[0]).hypot(a[1] - b[1]) / 0.225
        }
    };
    let n = (t / h).round() as usize;
    CHAOS.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|d| d.key != key) {
            let start = if lorenz {
                [[1., 1., 1., 0.], [1.00001, 1., 1., 0.]]
            } else {
                [[p[1], p[1], 0., 0.], [p[1], p[1] + p[0], 0., 0.]]
            };
            *cache = Some(Trace {
                key,
                history: vec![start],
            });
        }
        let rows = &mut cache.as_mut().unwrap().history;
        while rows.len() <= n {
            let last = *rows.last().unwrap();
            rows.push(last.map(|y| rk4(y, h, deriv)));
        }
        let state = rows[n];
        let current = state[0];
        let rate = n.div_ceil(400).max(1);
        for (index, color) in [(0, MINT), (1, PINK)] {
            let q = at(state[index]);
            f.ball(q, 0.03, color);
            if index == 0 {
                f.handle(q, 0);
            }
            for i in (0..n).step_by(rate) {
                let j = (i + rate).min(n);
                f.line(at(rows[i][index]), at(rows[j][index]), color);
                if !lorenz && index == 0 {
                    let plot = |k: usize| {
                        xy(
                            -0.7 + 1.4 * k as f64 * h / 20.,
                            -0.43 + 0.015 * dist(rows[k]).max(1e-6).ln(),
                        )
                    };
                    f.line(plot(i), plot(j), WHITE);
                }
            }
            if !lorenz {
                let mid = first(state[index][0]);
                f.line(xy(0., 0.09), mid, color);
                f.line(mid, q, color);
                f.ball(mid, 0.019, color);
            }
        }
        if lorenz {
            let mut positive = 0;
            let mut prev = None;
            let mut interval = None;
            let (s, c) = p[2].sin_cos();
            let section = |a: State| c * a[0] + s * a[1];
            for k in 1..=n {
                let a = rows[k - 1][0];
                let b = rows[k][0];
                positive += usize::from(b[0] > 0.);
                if section(a) <= 0. && section(b) > 0. {
                    let u = -section(a) / (section(b) - section(a));
                    let time = (k as f64 - 1. + u) * h;
                    if let Some(x) = prev {
                        interval = Some(time - x);
                    }
                    prev = Some(time);
                    let y = std::array::from_fn(|i| a[i] + u * (b[i] - a[i]));
                    f.ball(at(y), 0.014, GOLD);
                }
            }
            f.line(xy(-s * 0.46, c * 0.34), xy(s * 0.46, -c * 0.34), WHITE);
            f.read(
                "状态范数",
                current[0].hypot(current[1]).hypot(current[2]),
                "1",
            );
            if n > 0 {
                f.read("正翼占比", positive as f64 / n as f64, "1");
            }
            f.read("近邻距离", dist(state), "1");
            if let Some(x) = interval {
                f.read("正穿间隔", x, "1");
            }
        } else {
            f.read("端点距离", dist(state), "m");
            f.read("第一杆", current[0], "rad");
            f.read("第二杆", current[1], "rad");
            if let Some(k) = rows[..=n].iter().position(|x| dist(*x) > 0.1) {
                f.read("首次分离", k as f64 * h, "s");
            } else {
                f.note = "尚未分离超过杆长一成";
            }
        }
    });
}
pub fn solve(n: u8, p: &[f64], t: f64, _seed: u64) -> Frame {
    let mut f = Frame::default();
    match n {
        2 => projectile(&mut f, p[0], p[1], p[2], t),
        3 => ramp(&mut f, p[0], p[1] > 0., t),
        4 => collision(&mut f, p, t),
        5 => rotor(&mut f, p[0], p[1], t),
        6 => satellite(&mut f, p[0], p[1] as usize, p[2], t),
        7 | 8 => chaotic(&mut f, n == 8, p, t),
        _ => unreachable!(),
    }
    f
}
