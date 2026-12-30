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
                param("接球盘位置", "m", 0., 2.6, 0.5, 0.05),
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
            "拖起点调坡，右拖剖面换芯。哪道最先触发光门？",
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
    let flight = |initial: f64, u: f64| {
        let y = if b < 1e-8 { u } else { -(-b * u).exp_m1() / b };
        let fall = if b < 1e-8 { 0.5 * u * u } else { (u - y) / b };
        [initial * y, h - G * fall, initial * (-b * u).exp(), -G * y]
    };
    // Both gates sample their own ball. Linear drag decouples x and y, so a
    // change in horizontal speed alone cannot alter the vertical crossing.
    let landing = |initial| {
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..48 {
            let mid = 0.5 * (lo + hi);
            if flight(initial, mid)[1] > 0. {
                lo = mid
            } else {
                hi = mid
            }
        }
        hi
    };
    let hi = landing(v);
    let free = landing(0.);
    let state = |u| flight(v, u);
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
    f.ball(
        [-0.72, at(0., flight(0., t.min(free))[1])[1], 0.14],
        0.04,
        BLUE,
    );
    f.line(q, [q[0] + vx * 0.052, q[1], 0.], GOLD);
    f.line(q, [q[0], q[1] + vy * 0.032, 0.], PINK);
    f.read("已飞时间", time, "s");
    f.read("水平位移", x, "m");
    f.read("水平速度", vx, "m/s");
    f.read("竖直速度", vy, "m/s");
    f.read("高度", y.max(0.), "m");
    if t >= hi {
        f.read("落地时刻", hi, "s");
        if t >= free {
            f.read("落地时差", hi - free, "s");
        }
    }
}
/// Positive travel is downhill. At the gate the pose and meter latch independently:
/// the stationary exhibit keeps the crossing sample, but has no further rotation.
pub const RADIUS: f64 = 0.18;
pub const LENGTH: f64 = 2.;
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Rolling {
    pub core: usize,
    pub inertia_ratio: f64,
    pub distance: f64,
    pub angle: f64,
    pub speed: f64,
    pub omega: f64,
    pub meter_speed: f64,
    pub arrival: Option<f64>,
    pub translation: f64,
    pub rotation: f64,
}
impl Rolling {
    pub fn contact_speed(self) -> f64 {
        self.speed - RADIUS * self.omega
    }
    fn at(angle: f64, core: usize, t: f64) -> Self {
        let inertia_ratio = [0.4, 0.5, 1.][core];
        // mgh = mv²/2 + I(v/R)²/2, I = k m R². All three masses are 1 kg.
        let a = G * angle.sin() / (1. + inertia_ratio);
        let gate = (2. * LENGTH / a).sqrt();
        let meter_speed = a * t.min(gate);
        let arrival = (t >= gate).then_some(gate);
        let (speed, distance) = if arrival.is_some() {
            (0., LENGTH)
        } else {
            (meter_speed, 0.5 * meter_speed * t)
        };
        let translation = 0.5 * meter_speed.powi(2);
        Self {
            core,
            inertia_ratio,
            distance,
            angle: distance / RADIUS,
            speed,
            omega: speed / RADIUS,
            meter_speed,
            arrival,
            translation,
            rotation: inertia_ratio * translation,
        }
    }
}

// Older snapshots end at the single nominal contact channel. Keep them intact
// and validate every measured field. Never backfill the new encoder samples.
pub(super) fn legacy_gate(old: &Capture, expected: &Capture) -> bool {
    let Some((last, prefix)) = old.readings.split_last() else {
        return false;
    };
    old.seq == expected.seq
        && old.tick == expected.tick
        && last.0 == "接触点速度"
        && last.1 == 0.
        && last.2 == "m/s"
        && expected.readings.get(..prefix.len()) == Some(prefix)
        && expected
            .readings
            .get(prefix.len())
            .is_some_and(|(key, v, _)| key == "接触点速度" && v.abs() < 1e-12)
}

fn ramp(f: &mut Frame, angle: f64, swap: bool, t: f64) {
    let lanes: [Rolling; 3] =
        std::array::from_fn(|j| Rolling::at(angle, if swap { 2 - j } else { j }, t));
    f.rolling = Some(lanes);
    for (j, wheel) in lanes.iter().enumerate() {
        // The classroom's 2D observer gets a plan view and an encoder pointer.
        // Full geometry on the bench uses the same wheel at the same tick.
        let y = 0.32 - j as f64 * 0.32;
        let x = -0.75 + 1.5 * wheel.distance / LENGTH;
        f.line(xy(-0.75, y), xy(0.75, y), WHITE);
        f.ball(xy(x, y), 0.07, [BLUE, MINT, GOLD][wheel.core]);
        f.line(
            [x, y, 0.07],
            [
                x + 0.07 * wheel.angle.sin(),
                y + 0.07 * wheel.angle.cos(),
                0.07,
            ],
            WHITE,
        );
        f.read(["甲速度", "乙速度", "丙速度"][j], wheel.meter_speed, "m/s");
    }
    for (j, wheel) in lanes.iter().enumerate() {
        f.read(["甲平动", "乙平动", "丙平动"][j], wheel.translation, "J");
        f.read(["甲转动", "乙转动", "丙转动"][j], wheel.rotation, "J");
        if let Some(time) = wheel.arrival {
            f.read(["甲到达", "乙到达", "丙到达"][j], time, "s");
        }
    }
    f.read("接触点速度", lanes[0].contact_speed(), "m/s");
    for (j, wheel) in lanes.iter().enumerate() {
        f.read(["甲行程", "乙行程", "丙行程"][j], wheel.distance, "m");
        f.read(["甲转角", "乙转角", "丙转角"][j], wheel.angle, "rad");
        f.read(
            ["甲角速度", "乙角速度", "丙角速度"][j],
            wheel.omega,
            "rad/s",
        );
        f.read(
            ["甲接触", "乙接触", "丙接触"][j],
            wheel.contact_speed(),
            "m/s",
        );
        if wheel.arrival.is_some() {
            f.read(
                ["甲反推惯量比", "乙反推惯量比", "丙反推惯量比"][j],
                2. * G * LENGTH * angle.sin() / wheel.meter_speed.powi(2) - 1.,
                "1",
            );
        }
    }
    f.note = if lanes.iter().any(|w| w.arrival.is_some()) {
        "模拟光门 · 到站定格，速度和动能保留触发瞬时值。看转角验证是否停转"
    } else {
        "每格 0.1 m，半径 0.18 m · 红点指示接触，青色平动与金色轮缘速度相消"
    };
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

fn lorenz_rate([x, y, z, _]: State, rho: f64) -> State {
    [10. * (y - x), x * (rho - z) - y, x * y - 8. * z / 3., 0.]
}
fn lorenz_point([x, y, z, _]: State) -> Point {
    [x * 0.023, y * 0.017, (z - 25.) * 0.018]
}

/// Four prepared neighbours for the optional ensemble layer. The two measured
/// trajectories retain their original initial conditions and sample history.
/// Cache one trajectory head only. Seeking backwards deterministically restarts.
pub fn neighbors(p: &[f64], tick: u64) -> [Point; 4] {
    struct Cloud {
        key: [f64; 2],
        step: usize,
        states: [State; 4],
    }
    thread_local! {
        static CLOUD: RefCell<Option<Cloud>>=const{RefCell::new(None)};
    }
    let key = [p[0], p[1]];
    let h = 1. / (240. * p[1]);
    let n = (tick as f64 / 12. / h).round() as usize;
    CLOUD.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|a| a.key != key || a.step > n) {
            *cache = Some(Cloud {
                key,
                step: 0,
                states: [
                    [0.99999, 1., 1., 0.],
                    [1., 1.00001, 1., 0.],
                    [1., 0.99999, 1., 0.],
                    [1., 1., 1.00001, 0.],
                ],
            });
        }
        let run = cache.as_mut().unwrap();
        while run.step < n {
            run.states = run.states.map(|x| rk4(x, h, |y| lorenz_rate(y, p[0])));
            run.step += 1;
        }
        run.states.map(lorenz_point)
    })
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
            lorenz_rate([a, b, u, v], p[0])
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
            lorenz_point([a, b, c, 0.])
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
        for (index, color) in [(0, MINT), (1, PINK)] {
            let q = at(state[index]);
            f.ball(q, 0.03, color);
            if index == 0 {
                f.handle(q, 0);
            }
            // Integrate and count the complete prefix. Limit only the visual
            // tails so late-time samples cannot shortcut across the attractor.
            let first_step = if lorenz {
                n.saturating_sub(([6., 2.][index] / h) as usize)
            } else {
                0
            };
            let rate = (n - first_step).div_ceil(400).max(1);
            for i in (first_step..n).step_by(rate) {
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
        2 => {
            projectile(&mut f, p[0], p[1], p[2], t);
            f.handle(
                xy(-0.72 + 0.48 * p.get(3).copied().unwrap_or(0.5), -0.48),
                3,
            );
        }
        3 => ramp(&mut f, p[0], p[1] > 0., t),
        4 => collision(&mut f, p, t),
        5 => rotor(&mut f, p[0], p[1], t),
        6 => satellite(&mut f, p[0], p[1] as usize, p[2], t),
        7 | 8 => chaotic(&mut f, n == 8, p, t),
        _ => unreachable!(),
    }
    f
}
