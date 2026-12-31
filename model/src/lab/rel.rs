//! c=1 in the intermediate charts (light-ns, light-years or metres on both axes).
use super::*;
use std::f64::consts::{FRAC_PI_4, PI, TAU};
const YEAR: f64 = 31557600.;
const C: f64 = 299792458.;
#[cfg(test)]
mod tests {
    use super::*;
    fn eq(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }
    fn r(f: &Frame, key: &str) -> f64 {
        f.readings.iter().find(|v| v.0 == key).unwrap().1
    }
    #[test]
    fn rel_01() {
        let s = spec(1);
        let f = solve(1, &s.defaults(), 2.5e-9, 0);
        for (k, x) in [
            ("站台反射", 2.5),
            ("反射位置", 1.5),
            ("回返位置", 3.),
            ("站台往返", 5.),
            ("车载钟", 2.),
            ("车厢左闪", 1.5),
            ("车厢右闪", -1.5),
            ("接收左", 3.),
            ("接收右", 1.),
        ] {
            eq(r(&f, k), x);
        }
        for (t, x, y) in [(0., 0., 0.), (2.5, 1.5, 2.), (5., 3., 0.)] {
            let a = solve(1, &s.defaults(), t * 1e-9, 0);
            eq(r(&a, "光横坐标"), x);
            eq(r(&a, "光高度"), y);
        }
        let b = solve(1, &[-0.6, 1., 1., 1.], 0., 0);
        eq(r(&b, "车厢左闪"), -1.5);
        eq(r(&b, "站台往返"), 5.);
        let c = solve(1, &[0.6, -1., 0., 1.], 0., 0);
        eq(r(&c, "接收左"), 1.);
        eq(r(&c, "接收右"), 3.);
        eq(r(&c, "车厢右闪"), -1.5);
        for b in [-0.6, 0.6] {
            for t in [0., 1., 3., 5., 10.] {
                for car in [0., 1.] {
                    let f = solve(1, &[b, -1., car, 1.], t * 1e-9, 0);
                    let plane = f
                        .lines
                        .iter()
                        .find(|(a, _, color)| *color == BLUE && a[0] > 0. && a[2] == 0.)
                        .unwrap();
                    let at = |x: f64| plane.0[1] + (plane.1[1] - plane.0[1]) * (x + 2.) / 4.;
                    // The station slice passes through the *plotted* events.
                    if car == 0. {
                        for (x, k) in [(-2., 2), (2., 5)] {
                            if t == 0. {
                                eq(at(x), f.balls[k].0[1]);
                            }
                            if t == (x + 1.).abs() {
                                eq(at(-1.), f.balls[k + 2].0[1]);
                            }
                        }
                    }
                    eq(at(b * t), chart(0., t)[1]);
                    eq(
                        (at(2.) - at(-2.)) / (chart(0., 4.)[1] - chart(0., 0.)[1]),
                        b * car,
                    );
                }
            }
        }
        assert!(!s.valid(&[1., 1., 1., 1.]));
    }
    #[test]
    fn rel_02() {
        for x in [0., 6.] {
            let f = solve(2, &[0.8, x], 0., 0);
            eq(r(&f, "同时长度"), 6.);
            for (k, a) in [("左发射", -3.), ("右发射", 3.)] {
                let t = r(&f, k);
                eq((a + 0.8 * t - x).hypot(5.) + t, 0.);
            }
        }
    }
    #[test]
    fn rel_03() {
        for (b, q) in [(0.6, 0.5), (-0.6, 2.)] {
            let f = solve(3, &[b], 9e-9, 0);
            eq(1. / r(&f, "接收间隔"), q);
            eq(r(&f, "首达位置") / r(&f, "首达时刻"), 1.);
        }
    }
    #[test]
    fn rel_04() {
        for (t, clock) in [(5., 3.), (10., 6.)] {
            let f = solve(4, &[0.8], YEAR * t, 0);
            eq(r(&f, "旅行钟"), clock);
            eq(r(&f, "地球钟"), t);
        }
    }
    #[test]
    fn rel_05() {
        let f = solve(5, &[0.0001, 1.], 0., 0);
        assert!((r(&f, "径向梯度") / r(&f, "横向梯度") + 2.).abs() < 1e-6);
        let g = solve(5, &[0.0001, 0.], 0., 0);
        eq(r(&g, "径向梯度"), 0.);
        eq(r(&g, "横向梯度"), 0.);
    }
    #[test]
    fn rel_06() {
        let a = solve(6, &[2., 4.], 0., 0);
        let b = solve(6, &[4., 2.], 0., 0);
        eq(r(&a, "频率比") * r(&b, "频率比"), 1.);
        let edge = solve(6, &[1.25, 1.25], 0., 0);
        assert!(edge.handles.iter().all(|(q, _)| q[1] - 0.129 > -0.39));
        assert!(edge.balls.iter().all(|(q, r, _)| q[1] - r > -0.39));
        assert!(!spec(6).valid(&[1., 4.]));
    }
    #[test]
    fn rel_07() {
        for u in [-1., 0.25] {
            let f = solve(7, &[u, 0.], 0., 0);
            let x = r(&f, "正像");
            let y = r(&f, "负像");
            eq(x + y, u);
            eq(x * y, -1.);
        }
        eq(r(&solve(7, &[0., 0.], 0., 0), "环半径"), 1.);
    }
    #[test]
    fn rel_08() {
        for scale in [1e18, 2e19] {
            let f = solve(8, &[0., 0., scale], 0., 0);
            eq(r(&f, "臂一") / r(&f, "臂二"), -1.);
            let b = solve(8, &[FRAC_PI_4, 0., scale], 0., 0);
            eq(r(&b, "差分") * 1e21, 0.);
            let g = solve(8, &[FRAC_PI_4, 1., scale], 0., 0);
            eq(r(&g, "差分") * 1e21, 1.);
        }
    }
}
pub fn spec(n: u8) -> Spec {
    let beta = |b| param("速度比", "1", -0.9, 0.9, b, 0.1);
    match n {
        1 => Spec::new(
            vec![
                beta(0.6),
                param("相机", "光ns", -2., 2., 1., 0.5),
                param("车厢切片", "1", 0., 1., 1., 1.),
                param("接收层", "1", 0., 1., 1., 1.),
            ],
            10e-9,
            "先收到就先闪吗？只移动相机复查",
            "惯性系，镜距2光纳秒，c为1",
        ),
        2 => Spec::new(
            vec![beta(0.8), param("相机横坐标", "m", -6., 6., 0., 1.)],
            8. / C,
            "同时盖章和同帧曝光有何不同",
            "固有长10m，针孔距杆5m",
        ),
        3 => Spec::new(
            vec![param("速度比", "1", -0.6, 0.6, 0.6, 0.1)],
            10e-9,
            "用接收间隔预报下一个波峰",
            "初距2.4光纳秒，交错前有效",
        ),
        4 => Spec::new(
            vec![param("速度大小", "1", 0.1, 0.9, 0.8, 0.1)],
            10. * YEAR,
            "折返时钟面会跳变吗",
            "地球系5年折返，忽略加速时长",
        ),
        5 => Spec::new(
            vec![
                // Five-millimetre detents keep a 2:1 change within a
                // seated drag. Retain the previous floor and imported radii.
                param("珠团半径", "m", 0.0001, 0.1, 0.05, 0.005),
                param("点质量", "1", 0., 1., 1., 1.),
            ],
            0.4,
            "缩小珠团，比较三轴加速度比",
            "弱场短时，中心距1m，GM为1",
        ),
        6 => Spec::new(
            vec![
                param("发射半径", "rs", 1.25, 6., 2., 0.25),
                param("接收半径", "rs", 1.25, 6., 4., 0.25),
            ],
            6.,
            "交换静止平台后频率比如何改变",
            "真空外部，半径以史瓦西半径为单位",
        ),
        7 => Spec::new(
            vec![
                param("离轴", "θE", -1.5, 1.5, 0.5, 0.1),
                param("方位", "rad", 0., TAU, 0., PI / 12.),
            ],
            6.,
            "用两像的和与积找回背景星",
            "点质量薄透镜，角度以爱因斯坦角为单位",
        ),
        8 => Spec::new(
            vec![
                param("臂角", "rad", 0., PI, 0., PI / 12.),
                param("叉偏振", "1", 0., 1., 0., 1.),
                param("形变放大", "1", 1e18, 5e20, 4e20, 1e18),
            ],
            0.02,
            "转动两臂，何时差分为零",
            "弱波100Hz，臂远短于波长",
        ),
        _ => unreachable!(),
    }
}
fn ring(f: &mut Frame, o: Point, r: f64, color: u32) {
    let pt = |i: f64| {
        [
            o[0] + r * (i * PI / 12.).cos(),
            o[1] + r * (i * PI / 12.).sin(),
            o[2],
        ]
    };
    for i in 0..24 {
        f.line(pt(i as f64), pt(i as f64 + 1.), color);
    }
}
fn chart(x: f64, ct: f64) -> Point {
    [0.5 + 0.16 * x, -0.22 + 0.067 * ct, 0.]
}
fn clock(f: &mut Frame, p: &[f64], tm: f64) {
    let (b, cam) = (p[0], p[1]);
    let g = 1. / (1. - b * b).sqrt();
    let time = tm.min(4. * g);
    let proper = time / g;
    let y = 2. - (proper - 2.).abs();
    for (key, v) in [
        ("站台反射", 2. * g),
        ("站台往返", 4. * g),
        ("车载钟", proper),
        ("车厢左闪", 2. * b * g),
        ("车厢右闪", -2. * b * g),
        ("接收左", 2. + cam),
        ("接收右", 2. - cam),
    ] {
        f.read(key, v, "ns");
    }
    for (key, v) in [
        ("反射位置", 2. * g * b),
        ("回返位置", 4. * g * b),
        ("光横坐标", b * time),
        ("光高度", y),
    ] {
        f.read(key, v, "光ns");
    }
    // Same emission, reflection, return in platform and comoving charts.
    let path = |x: f64, y: f64| [-0.53 + x * 0.046, 0.13 + y * 0.18, 0.];
    let mut prev = path(0., 0.);
    for i in 0..=2 {
        let a = path(2. * g * b * i as f64, 2. * (i % 2) as f64);
        if i != 0 {
            f.line(prev, a, GOLD);
        }
        ring(f, a, 0.022, WHITE);
        prev = a;
    }
    for h in [0., 2.] {
        f.line(path(b * time - 1.4, h), path(b * time + 1.4, h), MINT);
        f.line(
            [-0.89 + 0.07 * h, 0.13, -0.21],
            [-0.89 + 0.07 * h, 0.13, -0.36],
            BLUE,
        );
    }
    f.ball(path(time * b, y), 0.023, MINT);
    f.handle(path(time * b, 0.), 0);
    f.line([-0.48, -0.52, 0.], [-0.48, -0.12, 0.], WHITE);
    for i in 0..=2 {
        let ypos = -0.52 + (i % 2) as f64 * 0.4;
        ring(f, [-0.48, ypos, 0.], 0.025, BLUE);
    }
    f.ball([-0.48, -0.52 + 0.2 * y, 0.], 0.021, GOLD);
    // Both simultaneity planes contain the event (β t,t) on the train's
    // worldline. Its mirror pulse stops after one round trip, the clocks do
    // not. In train coordinates t'=γ(t-β x) is constant across the slice.
    let slope = if p[2] > 0.5 { b } else { 0. };
    let ct = tm * (1. - b * slope);
    for z in [-0.12, 0., 0.12] {
        let intersection = |x: f64| {
            let mut q = chart(x, ct + slope * x);
            q[2] = z;
            q
        };
        f.line(intersection(-2.), intersection(2.), BLUE);
    }
    f.handle(chart(0., ct), 2);
    for x in [-2., 2.] {
        f.line(chart(x, -2.), chart(x, 10.1), WHITE);
        for n in 0..=10 {
            f.line(
                chart(x, n as f64),
                chart(x + 0.1 * x.signum(), n as f64),
                WHITE,
            );
        }
        f.ball(chart(x, 0.), 0.022, MINT);
        f.ball(chart(x, ct + slope * x), 0.017, BLUE);
        if p[3] > 0.5 {
            let end = chart(cam, (x - cam).abs());
            f.line(chart(x, 0.), end, GOLD);
            ring(f, end, 0.025, GOLD);
            let travel = tm.min((x - cam).abs());
            f.ball(chart(x + (cam - x).signum() * travel, travel), 0.015, GOLD);
        }
    }
    f.handle(chart(cam, 0.), 1);
    if p[3] > 0.5 {
        f.line(chart(cam, 0.), chart(cam, 4.), PINK);
    }
}
fn rod(f: &mut Frame, p: &[f64], ct: f64) {
    let (b, cam) = (p[0], p[1]);
    let len = 10. * (1. - b * b).sqrt();
    // Solve (ct_reception-ct_emission)^2=(x_emission-x_camera)^2+25 and take the past root.
    let scale = 0.9 / (6. + (6. + len / 2. + 5. * b.abs()) / (1. - b.abs()));
    let pos = |x: f64, h: f64| [x * scale, -0.27 + h * 0.14, 0.];
    f.read("同时长度", len, "m");
    let camera = pos(cam, 0.);
    f.ball(camera, 0.032, GOLD);
    f.handle(camera, 1);
    let mut width = 0.;
    for (s, k) in [(-1., "左发射"), (1., "右发射")] {
        let x = b * ct + s * len / 2.;
        let d = x - cam;
        let delay = ((d * d + 25. * (1. - b * b)).sqrt() - b * d) / (1. - b * b);
        let source = x - b * delay;
        f.read(k, ct - delay, "m(ct)");
        width += s * ((source - cam) / 5.).atan();
        f.line(camera, pos(source, 5.), GOLD);
        f.ball(pos(source, 5.), 0.023, GOLD);
        f.ball(pos(x, 5.), 0.023, MINT);
        f.handle(pos(x, 5.), 0);
    }
    f.line(pos(b * ct - len / 2., 5.), pos(b * ct + len / 2., 5.), MINT);
    f.read("角宽", width, "rad");
}
fn reception(beta: f64, pulse: f64) -> f64 {
    (2.4 + pulse) / (1. - beta)
}
pub(super) fn forecast(beta: f64, ns: f64, key: &str) -> bool {
    let pulse = match key {
        "接收间隔" | "频率比" => 1.,
        "首达位置" | "首达时刻" => 0.,
        _ => return false,
    };
    ns < reception(beta, pulse)
}
fn doppler(f: &mut Frame, b: f64, t: f64) {
    let g = 1. / (1. - b * b).sqrt();
    let t = if b < 0. { t.min(-2.4 / b) } else { t };
    let arrival = |i: f64| reception(b, i);
    let delta = (arrival(1.) - arrival(0.)) / g;
    f.read("接收间隔", delta, "ns");
    f.read("频率比", 1. / delta, "1");
    f.read("首达位置", 2.4 + b * arrival(0.), "光ns");
    f.read("首达时刻", arrival(0.), "ns");
    let point = |x: f64| [-0.58 + 0.12 * x, 0., 0.];
    f.ball(point(0.), 0.035, GOLD);
    f.ball(point(2.4 + b * t), 0.036, MINT);
    f.handle(point(2.4 + b * t), 0);
    let mut received = 0.;
    for j in 0..=10 {
        let a = j as f64;
        if a <= t {
            let radius = (t - a) * 0.12;
            for rot in [0., FRAC_PI_4, PI / 2.] {
                let pt = |q: f64| {
                    [
                        -0.58 + radius * q.cos(),
                        radius * q.sin() * rot.cos(),
                        radius * q.sin() * rot.sin(),
                    ]
                };
                for k in -3..3 {
                    f.line(pt(k as f64 * 0.12), pt((k + 1) as f64 * 0.12), BLUE);
                }
            }
        }
        if arrival(a) <= t {
            let x = -0.74 + 0.16 * arrival(a) / g;
            received += 1.;
            f.line([x, -0.56, 0.], [x, -0.44, 0.], GOLD);
        }
    }
    f.read("已接收", received, "1");
}
fn twins(f: &mut Frame, b: f64, t: f64) {
    let g = 1. / (1. - b * b).sqrt();
    let x = b * (5. - (5. - t).abs());
    let pt = |x: f64, y: f64| [-0.5 + 0.21 * x, -0.55 + 0.11 * y, 0.];
    let turn = pt(5. * b, 5.);
    f.line(pt(0., 0.), pt(0., 10.), MINT);
    f.line(pt(0., 0.), turn, GOLD);
    f.line(turn, pt(0., 10.), GOLD);
    f.handle(turn, 0);
    for i in 0..=10 {
        let y = i as f64;
        if y <= t {
            f.ball(pt(0., y), 0.016, MINT);
        }
        if y * g <= t {
            f.ball(pt(b * (5. - (5. - y * g).abs()), y * g), 0.017, GOLD);
        }
    }
    f.ball(pt(x, t), 0.03, GOLD);
    f.ball(pt(0., t), 0.03, MINT);
    let sent = if t <= 5. * (1. + b) {
        t / (1. + b)
    } else {
        (t - 10. * b) / (1. - b)
    };
    f.line(pt(0., t - x), pt(x, t), BLUE);
    f.line(pt(0., t), pt(t - sent, sent), PINK);
    for (k, v) in [
        ("地球钟", t),
        ("旅行钟", t / g),
        ("收到地球", t - x),
        ("收到旅行", sent / g),
        ("赋时", if t < 5. { t - b * x } else { t + b * x }),
    ] {
        f.read(k, v, "yr");
    }
}
fn tides(f: &mut Frame, p: &[f64], t: f64) {
    let radius = p[0];
    let uniform = p[1] < 0.5;
    let acc = |x: f64, y: f64, z: f64| {
        if uniform {
            return [-1., 0., 0.];
        }
        let g = -(x * x + y * y + z * z).powf(-1.5);
        [x * g, y * g, z * g]
    };
    let a = acc(1. + radius, 0., 0.);
    let b = acc(1. - radius, 0., 0.);
    let radial = (a[0] - b[0]) / (2. * radius);
    let lateral = acc(1., radius, 0.)[1] / radius;
    for (k, r) in [
        ("径向梯度", radial),
        ("横向梯度", lateral),
        ("纵深梯度", lateral),
    ] {
        f.read(k, r, "1/s^2");
    }
    for i in 0..=6 {
        for j in 0..12 {
            let q = i as f64 * PI / 6.;
            let a = j as f64 * PI / 6.;
            let u = [q.cos(), q.sin() * a.cos(), q.sin() * a.sin()];
            let mut delta = acc(1. + radius * u[0], radius * u[1], radius * u[2]);
            delta[0] += 1.;
            let point =
                |scale: f64| std::array::from_fn(|k| 0.38 * (u[k] + scale * delta[k] / radius));
            f.ball(point(0.5 * t * t), 0.014, MINT);
            f.line(point(0.5 * t * t), point(0.5 * t * t + 0.15), GOLD);
        }
    }
    f.handle([0.38, 0., 0.], 0);
    f.handle([0., 0.38, 0.], 1);
    f.note = "珠团归一，按初加速度短时展开";
}
fn redshift(f: &mut Frame, p: &[f64], t: f64) {
    let rate = |r: f64| (1. - 1. / r).sqrt();
    let ratio = rate(p[0]) / rate(p[1]);
    f.read("频率比", ratio, "1");
    f.read("波峰间隔比", 1. / ratio, "1");
    // This is the usable rail, spanned by static clocks outside the safety
    // stop. A scale break separates it from the horizon marker below.
    let rail = |r: f64| -0.212 + 0.14 * (r - 1.25);
    for (j, &r) in p.iter().enumerate() {
        let y = rail(r);
        let x = if j == 0 { -0.4 } else { 0.4 };
        let pt = [x, y, 0.];
        f.line([x - 0.17, y, 0.], [x + 0.17, y, 0.], BLUE);
        f.handle(pt, j);
        ring(f, pt, 0.12, WHITE);
        let q = TAU * rate(r) * t;
        f.line(pt, [x + 0.1 * q.sin(), y + 0.1 * q.cos(), 0.], GOLD);
        f.read(if j == 0 { "发射钟" } else { "接收钟" }, t * rate(r), "s");
    }
    for i in 0..60 {
        let u = i as f64 / 60.;
        let y = rail(p[0] + u * (p[1] - p[0]));
        let dy = 0.045 * (TAU * (u * 4. - t * rate(p[0]))).sin();
        f.ball([0.8 * u - 0.4, y + dy, 0.], 0.008, MINT);
    }
    f.note = "波形示意，频率按两地固有钟比较";
}
fn lens(f: &mut Frame, p: &[f64], t: f64) {
    let u = p[0];
    let (s, c) = p[1].sin_cos();
    let pos = |x: f64, z: f64| [0.34 * c * x, 0.31 * s * x, z];
    f.ball(pos(0., 0.), 0.055, GOLD);
    let star = pos(u, -0.51);
    f.ball(star, 0.033, WHITE);
    f.handle(star, 0);
    let disc = u.hypot(2.);
    if u.abs() < 1e-9 {
        ring(f, [0., 0., 0.], 0.34, MINT);
        f.read("环半径", disc / 2., "θE");
    }
    for (x, key, col) in [
        ((u + disc) / 2., "正像", MINT),
        ((u - disc) / 2., "负像", PINK),
    ] {
        let image = pos(x, 0.);
        let eye = pos(0., 0.51);
        f.line(star, image, col);
        f.line(image, eye, col);
        f.ball(image, 0.024, col);
        f.handle(image, 1);
        let a = t / 3.;
        let v = if a < 1. {
            pos(u + (x - u) * a, -0.51 * (1. - a))
        } else {
            pos(x * (2. - a), 0.51 * (a - 1.))
        };
        f.ball(v, 0.017, col);
        if u.abs() >= 1e-9 {
            f.read(key, x, "θE");
        }
    }
}
fn polarization(p: &[f64], t: f64) -> (f64, f64) {
    let h = 1e-21 * (TAU * 100. * t).cos();
    if p[1] < 0.5 { (h, 0.) } else { (0., h) }
}
pub fn difference(p: &[f64], t: f64) -> f64 {
    let (a, b) = polarization(p, t);
    a * (2. * p[0]).cos() + b * (2. * p[0]).sin()
}
fn strain(f: &mut Frame, p: &[f64], t: f64) {
    let (a, b) = polarization(p, t);
    let pos = |q: f64| {
        let (y, x) = q.sin_cos();
        [
            0.42 * (x + p[2] * (a * x + b * y) / 2.),
            0.42 * (y + p[2] * (b * x - a * y) / 2.),
            0.,
        ]
    };
    for i in 0..48 {
        f.ball(pos(i as f64 * PI / 24.), 0.012, MINT);
    }
    f.line([0.; 3], pos(p[0]), GOLD);
    f.line([0.; 3], pos(p[0] + PI / 2.), BLUE);
    f.handle(pos(p[0]), 0);
    let diff = difference(p, t);
    f.read("臂一", 0.5 * diff, "1");
    f.read("臂二", -0.5 * diff, "1");
    f.read("差分", diff, "1");
    f.read("放大", p[2], "1");
}
pub fn solve(n: u8, p: &[f64], t: f64, _seed: u64) -> Frame {
    let mut f = Frame::default();
    match n {
        1 => clock(&mut f, p, t * 1e9),
        2 => rod(&mut f, p, t * C),
        3 => doppler(&mut f, p[0], t * 1e9),
        4 => twins(&mut f, p[0], t / YEAR),
        5 => tides(&mut f, p, t),
        6 => redshift(&mut f, p, t),
        7 => lens(&mut f, p, t),
        8 => strain(&mut f, p, t),
        _ => unreachable!(),
    }
    f
}
