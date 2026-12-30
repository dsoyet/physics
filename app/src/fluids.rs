//! Fluid sections, physical gates and probe carriers.
use super::{
    Gallery,
    rig::{COPPER, INK, Rig, SLATE, STEEL, X, Y, Z, point},
};
use glam::{Vec3, vec3};
use model::lab::{BLUE, Frame, GOLD, MINT, PINK, WHITE, flu};
use protocol::Board;
use std::f32::consts::TAU;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    if !(40..48).contains(&g.index) {
        return false;
    }
    let recipe = &g.runs[&g.index];
    let t = g.cursor.unwrap_or(recipe.tick) as f64 * recipe.clock.0 / recipe.clock.1 as f64;
    let p = recipe.params.iter().map(|&v| v as f32).collect::<Vec<_>>();
    let mut r = Rig::new(b, g.spin);
    let f = &g.frame;
    match g.index {
        40 => pressure(&mut r, f, &p),
        41 => float(&mut r, f, &p),
        42 => venturi(&mut r, f, &p),
        43 => laminar(&mut r, f, &p),
        44 => couette(&mut r, f, &p, t as f32),
        45 => stokes(&mut r, f, &recipe.params, t),
        46 => bucket(&mut r, f, &p),
        47 => wake(&mut r, f, &p),
        _ => unreachable!(),
    }
    true
}

fn level(r: &mut Rig, center: Vec3, w: f32, col: u32) {
    let dx = w * X;
    let dz = 0.124 * Z;
    for z in [dz, -dz] {
        r.line(center - dx + z, center + dx + z, col);
        r.line(center + dx + z, center + dx - z, col);
        r.line(center - dx + z, center - dx - z, col);
    }
    for i in -3..=3 {
        let at = center + dx * (i as f32 * 0.25);
        r.line(at - dz, at + dz, col);
    }
}

fn pressure(r: &mut Rig, f: &Frame, p: &[f32]) {
    let mut wall = vec![];
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        match c {
            WHITE => {
                let z = Z * 0.128;
                r.quad([a - z, b - z, b + z, a + z], STEEL);
                r.line(a + z, b + z, c);
                wall.push((a, b));
            }
            PINK => r.arrow(a + Z * 0.134, b + Z * 0.134, 0.008, c),
            _ => level(r, (a + b) * 0.5, (a.x - b.x).abs() * 0.5, c),
        }
    }
    for container in wall.chunks_exact(40) {
        let z = Z * 0.125;
        for i in 0..20 {
            let (a, b) = container[i];
            let (d, c) = container[i + 20];
            r.quad([a - z, b - z, c - z, d - z], 0x105578);
        }
    }
    let probe = point(f.handles[0].0);
    r.block(vec3(0., -0.541, 0.), vec3(1.829, 0.062, 0.308), SLATE);
    r.rod(probe, vec3(probe.x, 0.551, 0.), 0.01, GOLD);
    r.ball(probe, 0.028, GOLD);
    r.handle(probe + Z * 0.186, 0, GOLD);
    r.rod(
        vec3(-0.813, 0.551, -0.064),
        vec3(0.797, 0.551, -0.064),
        0.015,
        WHITE,
    );
    r.block(
        vec3(probe.x, 0.551, -0.038),
        vec3(0.119, 0.063, 0.088),
        COPPER,
    );
    r.handle(vec3(probe.x, 0.577, 0.045), 2, WHITE);
    r.rack(0.219, format!("水深 {:.1} m", p[0]), MINT);
    r.rack(0.071, "上端换容器 · 金环调深度", GOLD);
    r.rack(-0.078, "红箭头为壁面压力", PINK);
}

fn float(r: &mut Rig, f: &Frame, p: &[f32]) {
    let y = (0.12 - 0.52 * (p[0] + p[1])) * 0.621;
    let base = vec3(-0.278, y, 0.);
    let h = 0.52 * 0.621;
    let top = base + Y * h;
    let level_y = 0.12 * 0.621;
    for x in [-0.834, 0.221] {
        r.block(vec3(x, -0.169, 0.), vec3(0.02, 0.865, 0.391), STEEL);
    }
    r.block(vec3(-0.31, -0.591, 0.), vec3(1.059, 0.029, 0.4), SLATE);
    r.block(
        vec3(-0.31, (level_y - 0.58) * 0.5, -0.216),
        vec3(1.05, level_y + 0.58, 0.041),
        0x095577,
    );
    for end in [base, top] {
        r.rod(end - Y * 0.014, end + Y * 0.014, 0.165, STEEL);
    }
    for j in 0..8 {
        let (s, c) = (j as f32 * TAU / 8.).sin_cos();
        let rail = vec3(0.158 * s, 0., 0.158 * c);
        r.rod(base + rail, top + rail, 0.005, WHITE);
    }
    for i in 0..(p[0] * 10.).round() as usize {
        let at = base + Y * (i as f32 * 0.1 + 0.05) * h;
        r.rod(at - Y * 0.011, at + Y * 0.011, 0.124, COPPER);
    }
    r.rod(top, top + Y * 0.115, 0.013, WHITE);
    r.rod(
        top + vec3(-0.112, 0.122, 0.),
        top + vec3(0.112, 0.122, 0.),
        0.021,
        GOLD,
    );
    r.handle(top + vec3(0., 0.122, 0.077), 1, GOLD);
    r.handle(base + vec3(0., 0.111, 0.211), 0, WHITE);
    let u = base + Y * h * 0.5;
    for (x, i, sign, c) in [
        (-0.337, 1, 1., MINT),
        (0.271, 2, -1., PINK),
        (0.397, 3, -1., GOLD),
    ] {
        let a = u + X * x;
        r.arrow(
            a,
            a + Y * sign * f.readings[i].1 as f32 * 0.000204,
            0.011,
            c,
        );
    }
    r.line(vec3(-0.83, level_y, 0.23), vec3(0.215, level_y, 0.23), BLUE);
    let jar = vec3(0.59, -0.448, 0.);
    r.rod(jar - Y * 0.027, jar, 0.184, STEEL);
    r.rod(jar, jar + Y * 0.765 * f.readings[0].1 as f32, 0.117, BLUE);
    for j in 0..=10 {
        let h = jar + Y * (j as f32 * 0.0765);
        r.line(
            h + vec3(0.148, 0., 0.121),
            h + vec3(if j % 5 == 0 { 0.029 } else { 0.085 }, 0., 0.121),
            WHITE,
        );
    }
    r.label(
        vec3(0.589, 0.483, 0.153),
        0.636,
        format!("{:.1} L", f.readings[4].1 * 1000.),
        BLUE,
    );
    r.rack(0.286, "白环配重 · 金环下压", WHITE);
    r.rack(0.139, "浮力向上 · 重力向下", MINT);
    r.rack(-0.012, format!("手压 {:.1} N", f.readings[3].1), GOLD);
}

fn flange(r: &mut Rig, x: f32, radius: f32, c: u32) {
    let at = X * x;
    r.tube(at - 0.019 * X, at + 0.019 * X, radius + 0.02, radius, c);
}

fn venturi(r: &mut Rig, f: &Frame, p: &[f32]) {
    for x in [-0.849, 0.849] {
        flange(r, x, 0.34, STEEL);
    }
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == WHITE {
            for j in 0..5 {
                let (s, cos) = (j as f32 * TAU / 10.).sin_cos();
                let radial = Y * cos + Z * s;
                r.line(
                    X * a.x + radial * a.y,
                    X * b.x + radial * b.y,
                    if j == 0 { WHITE } else { SLATE },
                );
            }
        } else if c == MINT {
            let normal = Y * b.y;
            for i in 0..20 {
                let at = |j| {
                    let (s, c) = (j as f32 * TAU / 20.).sin_cos();
                    X * a.x + normal * c + Z * (b.y * s)
                };
                r.line(at(i), at(i + 1), c);
            }
        }
    }
    let xx = p[3] * 0.85;
    let radius = 0.34 * (p[1] / f.readings[0].1 as f32).sqrt();
    flange(r, xx, radius + 0.006, GOLD);
    r.rod(vec3(xx, 0., 0.354), vec3(xx, -0.417, 0.354), 0.012, GOLD);
    r.handle(vec3(xx, -0.416, 0.385), 3, GOLD);
    let throat = p[0].sqrt() * 0.34;
    for s in [-1., 1.] {
        r.block(
            vec3(0., s * (throat + 0.03), 0.),
            vec3(0.169, 0.048, 0.288),
            STEEL,
        );
    }
    r.handle(vec3(0., throat + 0.044, 0.396), 0, WHITE);
    r.label(
        vec3(0., 0.595, 0.155),
        1.61,
        "等时染色 0.05 s · 金色流量环",
        MINT,
    );
    r.label(
        vec3(0., -0.57, 0.115),
        1.63,
        format!(
            "流量 {:.1} L/s · 动压 {:.0} Pa",
            1000. * f.readings[3].1,
            f.readings[4].1
        ),
        GOLD,
    );
    r.rack(
        0.116,
        if p[2] > 0. {
            "有损 · 静压差含总压损失"
        } else {
            "理想流 · 总压守恒"
        },
        WHITE,
    );
}

fn profile(r: &mut Rig, f: &Frame) {
    let mut last = None;
    for &(a, b, c) in &f.lines {
        if c == BLUE {
            let from = point(a) + 0.089 * Z;
            let to = point(b) + 0.089 * Z;
            r.arrow(from, to, 0.004, c);
            if let Some(q) = last {
                r.line(q, to, WHITE);
            }
            last = Some(to);
        }
    }
    let mut old = None;
    for &(a, _, _) in &f.balls {
        let at = point(a) + Z * 0.053;
        if let Some(q) = old
            && at.distance(q) < 0.20
        {
            r.line(q, at, MINT);
        }
        r.b.beads.push((r.map(at), 0.012, MINT));
        old = Some(at);
    }
}

fn laminar(r: &mut Rig, f: &Frame, p: &[f32]) {
    let rad = 100. * p[0];
    for x in [-0.836, 0.836] {
        flange(r, x, rad, STEEL);
        r.block(vec3(x, -0.438, 0.), vec3(0.132, 0.058, 0.297), COPPER);
        r.rod(vec3(x, -0.42, 0.), vec3(x, -rad, 0.), 0.022, STEEL);
    }
    for j in 0..8 {
        let (s, c) = (TAU * j as f32 / 8.).sin_cos();
        let p = vec3(0., rad * s, rad * c);
        r.line(
            p - X * 0.856,
            p + X * 0.856,
            if j % 4 == 2 { WHITE } else { SLATE },
        );
    }
    profile(r, f);
    r.handle(vec3(-0.791, rad, 0.289), 0, GOLD);
    r.dial(vec3(0.696, 0.464, 0.111), 1, p[1] * 54., BLUE);
    r.label(
        vec3(-0.161, 0.596, 0.181),
        1.481,
        "左端换管 · 右端调黏度",
        WHITE,
    );
    r.label(
        vec3(0., -0.568, 0.116),
        1.709,
        "染料片 · 管长 1 m / 压差 1000 Pa",
        MINT,
    );
    r.rack(0.316, format!("雷诺数 {:.2}", f.readings[3].1), WHITE);
    r.rack(0.149, "中心速度是均速两倍", BLUE);
}

fn couette(r: &mut Rig, f: &Frame, p: &[f32], t: f32) {
    let h = 20. * p[0];
    for s in [1., -1.] {
        r.block(
            vec3(0., s * (h + 0.026), 0.),
            vec3(1.763, 0.05, 0.394),
            if s > 0. { STEEL } else { SLATE },
        );
        for i in 0..16 {
            let x = (i as f32 * 0.11 + if s > 0. { t * p[1] * 1.68 } else { 0. }).rem_euclid(1.76)
                - 0.88;
            r.line(vec3(x, s * h, 0.205), vec3(x, s * (h + 0.05), 0.205), WHITE);
        }
    }
    profile(r, f);
    let y = h * (2. * p[3] - 1.);
    level(r, vec3(0., y, 0.), 0.8, PINK);
    r.handle(vec3(0., y, 0.236), 3, PINK);
    r.handle(vec3(-0.722, h + 0.03, 0.255), 0, WHITE);
    r.handle(vec3(0.732, h + 0.03, 0.255), 1, GOLD);
    let start = vec3(-0.586, -0.49, 0.096);
    r.arrow(
        start,
        start + X * (0.059 * f.readings[1].1 as f32),
        0.013,
        GOLD,
    );
    r.label(
        vec3(0., 0.605, 0.139),
        1.64,
        "调板距    /    拖右端锁定上板速度",
        WHITE,
    );
    r.label(
        vec3(0., -0.595, 0.11),
        1.53,
        "切片取速 · 金色剪应力 1 格 / Pa",
        PINK,
    );
    for i in 0..21 {
        let at = start + X * (i as f32 * 0.059);
        r.line(at, at - Y * 0.019, WHITE);
    }
}

fn stokes(r: &mut Rig, f: &Frame, p: &[f64], t: f64) {
    let x = -0.45;
    let radius = f.balls[0].1 as f32;
    let center = vec3(x, f.balls[0].0[1] as f32, 0.);
    for s in [-1., 1.] {
        r.rod(
            vec3(x + s * 0.217, -0.519, 0.),
            vec3(x + s * 0.217, 0.546, 0.),
            0.016,
            STEEL,
        );
    }
    r.rod(vec3(x, -0.555, 0.), vec3(x, -0.521, 0.), 0.249, SLATE);
    r.tube(vec3(x, 0.524, 0.), vec3(x, 0.554, 0.), 0.231, 0.204, STEEL);
    r.ball(center, radius, BLUE);
    r.handle(center + Z * 0.269, 0, GOLD);
    let ratio = f.readings[0].1 / f.readings[3].1;
    for (dx, size, c) in [
        (-0.132, -0.179, PINK),
        (0.123, 0.0895, MINT),
        (0.175, 0.0895 * ratio as f32, BLUE),
    ] {
        let start = center + X * dx + Z * 0.15;
        r.arrow(start, start + Y * size, 0.007, c);
    }
    let gates = flu::stokes_gates(p);
    for (j, (x_m, time, v)) in gates.into_iter().enumerate() {
        let y = 0.45 - 0.85 * (x_m / (0.02 * f.readings[3].1)) as f32;
        let color = if t >= time { MINT } else { GOLD };
        for s in [-1., 1.] {
            r.block(vec3(x + s * 0.216, y, 0.), vec3(0.064, 0.065, 0.136), color);
        }
        r.line(vec3(x - 0.21, y, 0.037), vec3(x + 0.21, y, 0.037), color);
        r.handle(vec3(x - 0.217, y, 0.143), j + 2, color);
        let display = if t >= time {
            format!("{:.3} mm/s", v * 1000.)
        } else {
            "未过门".to_string()
        };
        r.rack(
            0.096 - j as f32 * 0.129,
            format!("门{} {:.2} μm  {display}", j + 1, x_m * 1e6),
            color,
        );
    }
    let mut prev = None;
    for &(a, _, _) in f.balls.iter().skip(1) {
        let q = vec3(0.067 + ((a[0] - 0.05) * t / 0.02) as f32, a[1] as f32, 0.);
        if let Some(last) = prev {
            r.line(last, q, MINT);
        }
        prev = Some(q);
    }
    r.label(vec3(0.45, 0.544, 0.), 0.914, "球速 / 终速", MINT);
    r.label(vec3(0.45, -0.502, 0.), 0.863, "0–20 ms", WHITE);
    r.rack(-0.167, "红重力 · 绿浮力 · 蓝阻力", WHITE);
}

fn bucket(r: &mut Rig, f: &Frame, p: &[f32]) {
    // Axial exaggeration is the model's 8 display units per metre.
    let offset = vec3(-0.222, 0., 0.);
    let map = |a| offset + point(a) * vec3(1., 1., 1.2);
    for j in 0..28 {
        let (s, c) = (TAU * j as f32 / 28.).sin_cos();
        let at = offset + vec3(s, 0., c) * 0.604;
        r.line(at - Y * 0.425, at + Y * 0.4, SLATE);
    }
    r.rod(offset - Y * 0.445, offset - Y * 0.419, 0.616, STEEL);
    r.tube(offset + Y * 0.38, offset + Y * 0.411, 0.612, 0.595, STEEL);
    for &(a, b, c) in &f.lines {
        if c == BLUE {
            r.line(map(a), map(b), c);
        }
        if c == WHITE {
            r.rod(map(a) + Y * 0.026, map(b) + Y * 0.026, 0.008, c);
        }
    }
    let needle = map(f.balls[0].0);
    r.ball(needle, 0.027, MINT);
    r.rod(needle, vec3(needle.x, 0.501, needle.z), 0.009, GOLD);
    let slider = vec3(needle.x, 0.51, 0.571);
    r.rod(vec3(needle.x, 0.501, needle.z), slider, 0.009, GOLD);
    r.block(slider, vec3(0.081, 0.072, 0.047), COPPER);
    r.handle(slider + 0.052 * Z, 1, GOLD);
    r.dial(vec3(-0.788, -0.514, 0.349), 0, p[0], GOLD);
    r.dial(vec3(0.697, -0.481, 0.135), 2, p[2] * 3., MINT);
    for &(a, _, _) in f.balls.iter().skip(1) {
        let q = vec3(0.489 + 1.91 * (a[0] as f32 - 0.66), a[1] as f32, 0.);
        r.b.beads.push((r.map(q), 0.009, GOLD));
    }
    r.label(vec3(0.641, 0.48, 0.08), 0.539, "Δh / r²", GOLD);
    r.label(
        vec3(0.047, -0.568, 0.19),
        0.902,
        if p[2] == 0. {
            "实验室系"
        } else {
            "共转系"
        },
        MINT,
    );
    r.rack(0.24, "高差纵向放大 ×3.33", WHITE);
}

fn wake(r: &mut Rig, f: &Frame, p: &[f32]) {
    if f.readings.is_empty() {
        return;
    }
    // x,z map directly to the existing DFG capture grid. No particle extrapolation.
    let origin = vec3(-0.7525, 0.11625, 0.);
    r.block(vec3(0., 0.119, -0.331), vec3(1.81, 0.774, 0.028), INK);
    for y in [-0.263, 0.504] {
        r.block(vec3(0., y, 0.), vec3(1.817, 0.019, 0.163), STEEL);
    }
    for j in 0..36 {
        let at = |i| {
            let (s, c) = (TAU * i as f32 / 36.).sin_cos();
            origin + vec3(0.05 * c, 0.095 * s, 0.)
        };
        let a = at(j);
        let b = at(j + 1);
        r.quad([a, b, b + Z * 0.139, a + Z * 0.139], STEEL);
        r.face([origin + Z * 0.139, a + Z * 0.139, b + Z * 0.139], COPPER);
    }
    let mut history = vec![];
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == GOLD && a.y < -0.251 {
            if history.is_empty() {
                history.push(a);
            }
            history.push(b);
        } else if c == BLUE || c == PINK {
            let z = b.z;
            let intensity = (z.abs() / 0.3).sqrt();
            let color = u32::from_be_bytes(c.to_be_bytes().map(|u| (u as f32 * intensity) as u8));
            let dx = 0.0102 * X;
            let dy = 0.0192 * Y;
            let panel = a - Z * 0.039;
            r.quad(
                [
                    panel - dx - dy,
                    panel + dx - dy,
                    panel + dx + dy,
                    panel - dx + dy,
                ],
                color,
            );
        } else {
            r.line(a, b, c);
        }
    }
    if p[2] != 0. {
        for (h, c) in [(6., MINT), (13., GOLD)] {
            let u = vec3(-0.68, -0.24 + 0.038 * h, 0.);
            r.rod(u + Z * 0.139, u + Z * 0.012, 0.014, c);
            r.ball(u, 0.018, c);
        }
    }
    let probe = point(f.handles[0].0);
    r.rod(probe, probe + Z * 0.16, 0.009, WHITE);
    r.handle(probe + Z * 0.185, 0, WHITE);
    r.dial(vec3(-0.834, 0.36, 0.177), 2, p[2] * 1.57, GOLD);
    r.handle(vec3(0.883, probe.y, 0.067), 1, BLUE);
    for pair in history.windows(2) {
        r.line(pair[0], pair[1], GOLD);
    }
    let valleys = history
        .windows(3)
        .filter(|v| v[0].y > v[1].y && v[1].y <= v[2].y)
        .map(|w| w[1])
        .rev()
        .take(2)
        .collect::<Vec<_>>();
    for &p in &valleys {
        r.ball(p, 0.018, WHITE);
    }
    if valleys.len() == 2 {
        r.rack(
            0.225,
            format!("相邻谷间隔 {:.2} s", (valleys[0].x - valleys[1].x) / 0.32),
            GOLD,
        );
    }
    r.label(
        vec3(0., 0.603, 0.094),
        1.732,
        "DFG  Re = 100 · 二维切片 · 25–30 s",
        WHITE,
    );
    r.label(
        vec3(0., -0.326, 0.086),
        1.664,
        if p[2] == 0. {
            "涡量 红正蓝负 · 下方升力系数"
        } else {
            "左侧切换流线、轨迹、迹线"
        },
        WHITE,
    );
}
