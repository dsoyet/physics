//! Electric flux and circuit instruments, in the same frame as the sampled fields.
use super::{rig::*, *};
use std::f32::consts::TAU;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    let mut rig = Rig::new(
        b,
        g.spin
            + match g.index {
                30 => 1.01,
                31 => -0.36,
                _ => 0.,
            },
    );
    match g.index {
        24 => induction(g, &mut rig),
        25 => gauss(g, &mut rig),
        26 => potential(g, &mut rig),
        27 => helix(g, &mut rig),
        28 => rc(g, &mut rig),
        29 => resonance(g, &mut rig),
        30 => generator(g, &mut rig),
        31 => poynting(g, &mut rig),
        _ => return false,
    }
    true
}

fn gauss(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&25].params;
    let negative = point(f.balls[1].0);
    let singular = sample(f, "总通量").is_none();
    for &(a, b, c) in &f.lines {
        r.line(point(a), point(b), c);
    }
    r.rod(X * (-0.80), X * 0.83, 0.008, STEEL);
    for j in -8..=8 {
        let q = X * (j as f32 * 0.1);
        r.line(q - Y * 0.015, q + Y * 0.015, WHITE);
    }
    for (j, (symbol, c)) in [("+", PINK), ("−", BLUE)].into_iter().enumerate() {
        let q = point(f.balls[j].0);
        r.ball(q, 0.051, c);
        r.label(q + Z * 0.056, 0.1, symbol, INK);
    }
    // Probe stalk extends in front of the surface, even with both charges inside.
    let foot = negative + Z * 0.5;
    r.rod(negative, foot, 0.008, STEEL);
    r.rod(foot - Z * 0.038, foot, 0.032, BLUE);
    r.handle(foot + Z * 0.012, 0, BLUE);
    r.rod(Y * 0.4, Y * 0.531, 0.016, STEEL);
    r.dial(Y * 0.531, 1, p[1] as f32 * TAU / 4., GOLD);
    r.label(vec3(-0.49, 0.53, 0.), 0.66, "右拖切换立方体", GOLD);
    if singular {
        for j in 0..3 {
            let unit = [X, Y, Z];
            let u = unit[j];
            let v = unit[(j + 1) % 3];
            if p[1] == 0. {
                r.tube(
                    unit[(j + 2) % 3] * (-0.004),
                    unit[(j + 2) % 3] * 0.004,
                    0.4,
                    0.392,
                    STEEL,
                );
            } else {
                for s in [-1., 1.] {
                    for h in [-1., 1.] {
                        let corner = (u * s + v * h) * 0.4;
                        r.line(
                            corner - unit[(j + 2) % 3] * 0.4,
                            corner + unit[(j + 2) % 3] * 0.4,
                            STEEL,
                        );
                    }
                }
            }
        }
        r.tube(negative + Z * 0.06, negative + Z * 0.08, 0.098, 0.085, PINK);
        r.rack(0.26, "奇点 · 负电荷在边界上", PINK);
        r.rack(0.12, "通量缺测 · 拖离面再积分", GOLD);
    } else {
        let q = point(f.balls[2].0);
        let normal = if p[1] == 1. { Z } else { q.normalize() };
        let u = Y.cross(normal).normalize();
        let v = normal.cross(u);
        let center = q + normal * 0.074;
        let e = (q - point(f.balls[0].0)).normalize() / (q - point(f.balls[0].0)).length_squared()
            - (q - negative).normalize() / (q - negative).length_squared();
        r.oriented(center, u * 0.044, v * 0.044, normal * 0.005, GOLD);
        r.arrow(center, center + normal * 0.16, 0.006, WHITE);
        r.arrow(center, center + e.normalize() * 0.16, 0.006, GOLD);
        r.rack(0.32, "白箭头  外法向", WHITE);
        r.rack(0.20, "金箭头  局部电场方向", GOLD);
        r.rack(
            0.08,
            format!("面元夹角  {:.1}°", normal.angle_between(e).to_degrees()),
            WHITE,
        );
        r.rack(-0.08, "正通量青色  负通量粉色", MINT);
        r.rack(
            -0.21,
            if negative.x < 0.4 {
                "净电荷零 · 面元仍有场"
            } else {
                "拖负电荷至 0.4 m 以内"
            },
            BLUE,
        );
    }
    r.label(
        vec3(0., -0.545, 0.),
        1.8,
        "沿水平尺拖负电荷  /  每格 0.1 m",
        WHITE,
    );
}

fn induction(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&24];
    let p = &run.params;
    let x = f.readings[2].1 as f32 * 4.;
    let axis = vec3(0., 0.16, 0.);
    let magnet = axis + X * x;
    // The coil is shallow, with five visible sections per hundred-turn winding.
    for j in -2..=2 {
        let q = axis + X * j as f32 * 0.015;
        r.tube(q - X * 0.006, q + X * 0.006, 0.29, 0.276, COPPER);
    }
    for j in [-1., 1.] {
        let p = axis + X * 0.045 * j;
        r.tube(p - X * 0.005, p + X * 0.005, 0.313, 0.275, STEEL);
    }
    r.block(vec3(0., -0.125, -0.13), vec3(1.86, 0.034, 0.20), SLATE);
    for j in -8..=8 {
        let q = vec3(j as f32 * 0.1, -0.106, -0.04);
        r.line(q, q + Y * if j % 4 == 0 { 0.064 } else { 0.03 }, WHITE);
    }
    for s in [-1., 1.] {
        let q = magnet + X * 0.051 * s;
        let north = (s as f64) * p[1] > 0.;
        r.block(
            q,
            vec3(0.102, 0.085, 0.094),
            if north { PINK } else { BLUE },
        );
        r.label(q + Z * 0.05, 0.095, if north { "N" } else { "S" }, INK);
    }
    r.rod(axis - X * 0.91, axis + X * 0.91, 0.009, STEEL);
    for sign in [-1., 1.] {
        let stem = axis + X * 0.91 * sign;
        r.rod(stem, stem - Y * 0.28 - Z * 0.10, 0.016, STEEL);
        let post = axis + X * sign * 0.065 - Y * 0.22 + Z * 0.21;
        r.rod(
            post,
            post + Z * 0.06,
            0.018,
            if sign > 0. { PINK } else { BLUE },
        );
    }
    r.rod(magnet, magnet + Z * 0.323 - Y * 0.098, 0.007, STEEL);
    r.rod(
        magnet + Z * 0.30 - Y * 0.098,
        magnet + Z * 0.35 - Y * 0.098,
        0.024,
        WHITE,
    );
    r.handle(magnet + Z * 0.363 - Y * 0.098, 3, WHITE);
    r.dial(vec3(0.72, 0.47, 0.), 0, p[0] as f32 * 20., GOLD);
    r.label(vec3(0.47, 0.47, 0.), 0.24, "速度", GOLD);
    r.dial(vec3(-0.74, 0.47, 0.), 1, p[1] as f32 * TAU / 4., PINK);
    r.label(vec3(-0.48, 0.47, 0.), 0.25, "翻极", PINK);
    let probe = point(f.balls[0].0);
    r.rod(probe, probe + Z * 0.42, 0.005, GOLD);
    r.block(probe + Z * 0.42, vec3(0.07, 0.045, 0.019), GOLD);
    r.handle(probe + Z * 0.44, 4, GOLD);
    for &(a, b, c) in &f.lines {
        if a[1] <= -0.14 && b[1] <= -0.14 {
            r.line(point(a), point(b), c);
        } else if a[0] == 0. && a[1] == b[1] && a[2] == b[2] && (c == MINT || c == PINK) {
            r.line(point(a), point(b), c);
        }
    }
    if let Some(old) = g
        .comparisons
        .get(&24)
        .and_then(|a| a.frame(g.cursor.unwrap_or(run.tick)).ok())
    {
        for &(u, v, c) in old.lines.iter().step_by(3) {
            if u[1] <= -0.14 && v[1] <= -0.14 && (c == MINT || c == GOLD) {
                r.line(
                    point(u) - Z * 0.012,
                    point(v) - Z * 0.012,
                    if c == MINT { PINK } else { WHITE },
                )
            }
        }
    }
    r.label(
        vec3(0.38, -0.587, 0.12),
        0.85,
        "0–4 s  青电压 / 金磁通",
        WHITE,
    );
    r.label(vec3(-0.50, -0.19, 0.16), 0.84, "右端看逆时针为正", BLUE);
    r.arrow(Y * 0.54, Y * 0.54 + X * 0.24, 0.006, WHITE);
    r.label(vec3(-0.175, 0.54, 0.), 0.31, "+ 法向", WHITE);
    r.rack(-0.025, "拖磁体设起点 · 每格 0.025 m", WHITE);
    // Sample a radial strip clipped to the actual aperture. This local estimate
    // uses the probe reading, not the analytic whole-coil flux.
    let inner = (p[4] - 0.0005).max(0.);
    let outer = (p[4] + 0.0005).min(0.04);
    let area = std::f64::consts::PI * (outer * outer - inner * inner);
    let rim = axis + X * 0.058;
    r.tube(
        rim,
        rim + X * 0.004,
        (outer * 7.) as f32,
        (inner * 7.) as f32,
        GOLD,
    );
    r.label(
        vec3(-0.442, -0.587, 0.12),
        0.97,
        format!("探环估计 {:+.3} μWb", area * f.readings[3].1 * 1e6),
        GOLD,
    );
    r.rack(
        -0.14,
        format!("探针  {:+.4} mT", f.readings[3].1 * 1000.),
        GOLD,
    );
    r.rack(
        -0.255,
        format!("单匝磁通 {:+.2} μWb", f.readings[1].1 * 1e6),
        GOLD,
    );
    r.rack(
        -0.37,
        format!("开路 {:+.2} mV  /  正向向右", f.readings[5].1),
        MINT,
    );
}

fn potential(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&26].params;
    let q = point(f.balls[0].0);
    let depth = Z * 0.3;
    for &(a, b, c) in &f.lines {
        if c == MINT {
            r.line(point(a) + depth, point(b) + depth, c);
        } else {
            let origin = point(a) - Z * 0.23;
            r.oriented(origin, X * 0.019, Y * 0.011, Z * 0.005, c);
        }
    }
    for &(at, rad, c) in &f.balls[1..] {
        let pos = point(at) + depth;
        r.ball(pos, rad as f32, c);
        r.label(
            pos + Z * 0.053,
            0.09,
            if c == PINK { "+" } else { "−" },
            INK,
        );
    }
    r.ball(q + depth, 0.028, GOLD);
    r.rod(q + depth, q + depth + Z * 0.1, 0.008, STEEL);
    r.handle(q + depth + Z * 0.12, 0, GOLD);
    let source = point(f.balls[2].0) + depth;
    r.rod(source, source - Y * 0.13, 0.012, BLUE);
    r.handle(source - Y * 0.13 + Z * 0.026, 1, BLUE);
    r.rack(
        0.35,
        ["水平直路", "上方弧路", "零电势中面"][p[0] as usize],
        GOLD,
    );
    r.rack(0.2, "拖探针换路径，拖蓝柄调源距", WHITE);
    r.rack(0.04, "背景为电势高度图 · 红正蓝负", WHITE);
    r.rack(-0.12, format!("切向场  {:+.3} V/m", f.readings[3].1), MINT);
    r.rack(
        -0.27,
        format!("积分残差  {:+.3e} nJ", f.readings[0].1 - f.readings[2].1),
        GOLD,
    );
}

fn helix(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&27].params;
    let q = point(f.balls[0].0);
    let radius = f.readings[0].1 as f32 * 0.7;
    let station = X * q.x;
    let emitter = point(f.lines[0].0);
    r.block(-X * 0.89, vec3(0.042, 0.97, 0.11), SLATE);
    r.rod(emitter - X * 0.06, emitter, 0.039, STEEL);
    for &(a, b, c) in &f.lines {
        if c == BLUE || c == WHITE {
            r.line(point(a), point(b), c);
        }
    }
    r.tube(
        station - X * 0.008,
        station + X * 0.008,
        radius + 0.013,
        radius,
        STEEL,
    );
    r.ball(q, 0.029, MINT);
    let (_, head, _) = f.lines.last().unwrap();
    r.arrow(q, point(*head), 0.007, GOLD);
    r.arrow(q, q + (station - q) * 0.63, 0.006, PINK);
    r.handle(emitter + Z * 0.067, 0, WHITE);
    r.dial(vec3(0., 0.5, 0.18), 1, p[1] as f32 * TAU / 4., BLUE);
    r.label(vec3(0.31, 0.51, 0.18), 0.34, "电荷符号", BLUE);
    r.rack(0.18, "拖发射器调横向初速", MINT);
    r.rack(0.04, "金色速度 · 粉色向心力", GOLD);
    let v = point(*head) - q;
    r.rack(
        -0.1,
        format!("夹角  {:.2}°", v.angle_between(station - q).to_degrees()),
        WHITE,
    );
    r.rack(-0.24, format!("动能  {:.3} J", f.readings[3].1), BLUE);
    r.rack(-0.38, format!("螺距  {:.3} m", f.readings[4].1), WHITE);
}

fn rc(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&28].params;
    let voltage = f.readings[0].1 as f32;
    for side in [-1., 1.] {
        let center = X * side * 0.16;
        r.block(center, vec3(0.026, 0.61, 0.43), COPPER);
        r.rod(center, X * side * 0.81, 0.009, STEEL);
        r.rod(X * side * 0.81, X * side * 0.81 + Y * 0.48, 0.009, STEEL);
        r.rod(
            X * side * 0.81 + Y * 0.48,
            X * side * 0.035 + Y * 0.48,
            0.009,
            STEEL,
        );
        r.block(
            X * side * 0.035 + Y * 0.48,
            vec3(0.02, if side < 0. { 0.19 } else { 0.1 }, 0.079),
            GOLD,
        );
        r.label(
            center - Y * 0.365,
            0.16,
            if side < 0. { "+" } else { "−" },
            WHITE,
        );
    }
    r.rod(vec3(-0.63, 0.48, 0.), vec3(-0.36, 0.48, 0.), 0.042, COPPER);
    r.handle(vec3(-0.50, 0.48, 0.067), 0, GOLD);
    r.handle(vec3(0.16, 0., 0.24), 1, WHITE);
    for &(a, b, c) in &f.lines {
        if c == GOLD {
            r.arrow(point(a), point(b), 0.006, c);
        } else if c == MINT || c == PINK || c == BLUE && a[0] < -0.3 {
            r.line(point(a), point(b), c);
        }
    }
    r.tube(-X * 0.512, -X * 0.49, 0.371, 0.358, MINT);
    r.rack(0.35, "拖上方电阻或右极板调 RC", WHITE);
    r.rack(0.22, format!("板压达到  {:.2}%", 20. * voltage), GOLD);
    r.rack(0.08, format!("时间常数  {:.3} s", p[0] * p[1]), BLUE);
    r.rack(-0.07, "蓝面截导线，粉面鼓入板间", WHITE);
    r.rack(-0.22, "介质内无自由电荷穿过", MINT);
    r.rack(
        -0.37,
        format!("磁场环量  {:.3e} T m", f.readings[3].1),
        MINT,
    );
}

fn resonance(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&29].params;
    let at = |x| vec3(x, 0.52, 0.);
    r.rod(at(-0.78), at(-0.56), 0.012, STEEL);
    r.rod(at(-0.56), at(-0.30), 0.038, COPPER);
    r.rod(at(-0.3), at(-0.17), 0.012, STEEL);
    let coil = |k: f32| {
        at(-0.17 + k * 0.0035) + 0.05 * (Y * (k * TAU / 14.).cos() + Z * (k * TAU / 14.).sin())
    };
    for j in 0..98 {
        r.line(coil(j as f32), coil((j + 1) as f32), COPPER);
    }
    r.rod(at(0.17), at(0.40), 0.012, STEEL);
    r.rod(at(0.46), at(0.78), 0.012, STEEL);
    for x in [0.4, 0.46] {
        r.rod(at(x), at(x + 0.01), 0.074, GOLD);
    }
    r.dial(vec3(0.59, 0.201, 0.1), 0, p[0] as f32 * TAU / 120., GOLD);
    for (x, j) in [(-0.43, 1), (0., 3), (0.43, 2)] {
        r.handle(at(x) + Z * 0.102, j, WHITE);
    }
    for &(a, b, c) in &f.lines {
        if c == BLUE {
            r.line(point(a), point(b), BLUE);
        } else {
            let offset = if c == PINK {
                Z * 0.023 + X * 0.014
            } else {
                Vec3::ZERO
            };
            r.arrow(point(a) + offset, point(b) + offset, 0.007, c);
        }
    }
    // At half power the reactance magnitude equals R. Draw only the two
    // known crossings inside the actual 1–100 Hz scan.
    for sign in [-1., 1.] {
        let w = ((p[1].powi(2) + 4. * p[3] / p[2]).sqrt() + sign * p[1]) / (2. * p[3]);
        let freq = w / std::f64::consts::TAU;
        if (1.0..=100.0).contains(&freq) {
            let q = vec3(
                0.08 + 0.008 * freq as f32,
                -0.35 + 4. / (std::f32::consts::SQRT_2 * p[1] as f32),
                0.,
            );
            r.tube(q - Z * 0.003, q + Z * 0.003, 0.015, 0.009, GOLD);
        }
    }
    r.ball(point(f.balls[0].0), 0.023, WHITE);
    r.label(vec3(0.43, -0.47, 0.), 0.91, "频响 1–100 Hz", BLUE);
    r.label(vec3(0.43, -0.57, 0.), 0.91, "空环为半功率点", GOLD);
    r.rack(0.09, "拖盘扫频 · 金色电感 / 粉色电容", WHITE);
    r.rack(-0.05, format!("磁场能  {:.4} J", f.readings[3].1), GOLD);
    r.rack(-0.18, format!("电场能  {:.4} J", f.readings[4].1), PINK);
    r.rack(
        -0.31,
        format!(
            "谐振频率  {:.3} Hz",
            1. / (std::f64::consts::TAU * (p[2] * p[3]).sqrt())
        ),
        MINT,
    );
}

fn generator(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&30].params;
    for sign in [-1., 1.] {
        let pole = vec3(0., 0., sign * 0.64);
        r.block(
            pole,
            vec3(0.17, 0.52, 0.052),
            if sign > 0. { BLUE } else { PINK },
        );
        r.label(
            pole + Z * 0.048,
            0.16,
            if sign > 0. { "S" } else { "N" },
            WHITE,
        );
    }
    r.rod(-Y * 0.44, Y * 0.44, 0.014, STEEL);
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == MINT || c == GOLD {
            r.rod(a, b, 0.012, COPPER);
        } else if c == PINK {
            r.arrow(a, b, 0.009, PINK);
        }
    }
    let handle = point(f.handles[0].0);
    let crank = Y * 0.437 + handle * 0.7;
    r.rod(Y * 0.437, crank, 0.012, STEEL);
    r.rod(crank, crank + Y * 0.077, 0.024, GOLD);
    r.handle(crank + Y * 0.077 + Z * 0.044, 0, GOLD);
    // Keep the load switch on the bench, outside the rotating magnet assembly.
    let mut r = Rig::new(r.b, 0.);
    let hinge = vec3(0.72, -0.3, 0.13);
    let lever = hinge + Y * 0.2 + X * p[2] as f32 * 0.105;
    r.block(hinge, vec3(0.19, 0.08, 0.1), SLATE);
    r.rod(hinge, lever, 0.017, COPPER);
    r.handle(lever + Z * 0.036, 2, MINT);
    r.label(hinge - Y * 0.132, 0.40, "负载开关", MINT);
    r.rack(0.19, "拖曲柄调转频，右拖开关断路", WHITE);
    r.rack(0.045, format!("机械输入  {:.3} W", f.readings[3].1), GOLD);
    r.rack(-0.1, format!("焦耳热  {:.3} W", f.readings[4].1), MINT);
    // For the configured constant-speed ideal loop, integrate sin² over one turn.
    let cycle = (1. - p[2]) * std::f64::consts::TAU.powi(2) * p[0] / (2. * p[1]);
    r.rack(-0.39, format!("模型整周 功=热 {cycle:.3} J"), BLUE);
    r.rod(hinge, vec3(0.0, -0.36, 0.13), 0.008, COPPER);
    r.block(vec3(0.4, -0.33, 0.13), vec3(0.21, 0.053, 0.055), GOLD);
    r.rack(
        -0.25,
        if p[2] == 1. {
            "开路无阻转力偶"
        } else {
            "粉箭头为磁力偶"
        },
        PINK,
    );
}

fn poynting(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&31].params;
    for (j, &(a, b, c)) in f.lines.iter().enumerate() {
        if c == WHITE {
            continue;
        }
        if j % 9 < 3 {
            r.arrow(point(a), point(b), 0.004, c);
        } else {
            r.line(point(a), point(b), c);
        }
    }
    let meter = X * p[1] as f32 * 0.8;
    for (j, center) in [Vec3::ZERO, meter].into_iter().enumerate() {
        r.tube(
            center - X * 0.009,
            center + X * 0.009,
            0.33,
            0.318,
            if j == 0 { STEEL } else { MINT },
        );
        let pos = center - Y * 0.335;
        r.block(pos, vec3(0.052, 0.086, 0.07), STEEL);
        if j == 1 {
            r.handle(pos + Z * 0.068, 1, MINT);
        }
    }
    r.dial(vec3(-0.68, 0.42, 0.), 2, p[2] as f32, GOLD);
    r.label(vec3(-0.42, 0.42, 0.), 0.22, "偏振", GOLD);
    r.dial(vec3(-0.68, -0.33, 0.), 0, p[0] as f32, BLUE);
    r.label(vec3(-0.418, -0.33, 0.), 0.24, "振幅", BLUE);
    for j in -8..=8 {
        let q = vec3(j as f32 * 0.10, -0.51, 0.);
        r.line(q, q + Y * if j % 2 == 0 { 0.044 } else { 0.022 }, WHITE);
    }
    r.line(vec3(-0.80, -0.51, 0.), vec3(0.80, -0.51, 0.), STEEL);
    r.label(
        vec3(0., -0.60, 0.),
        1.48,
        "大格 0.25 m  /  电场每格 2.5 V/m",
        WHITE,
    );
    r.rack(0.085, "拖右探头改间距", WHITE);
    r.rack(-0.027, "蓝电场 / 金磁场 / 青能流", WHITE);
    r.rack(
        -0.148,
        format!("瞬时  {:.3e} W/m²", sample(f, "瞬时能流").unwrap()),
        MINT,
    );
    r.rack(
        -0.286,
        if let Some(dt) = sample(f, "峰时差") {
            format!("双探头测速  {:.4e} m/s", p[1] / dt)
        } else {
            "驻波 · 单向测速失效".into()
        },
        GOLD,
    );
}
