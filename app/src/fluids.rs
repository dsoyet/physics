//! Fluid sections, physical gates and probe carriers.
use super::{
    Gallery,
    rig::{COPPER, INK, Rig, SLATE, STEEL, X, Y, Z, point},
};
use glam::{Vec3, vec3};
use model::lab::{BLUE, Frame, GOLD, MINT, PINK, WHITE, flu};
use protocol::{Board, Panel};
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
    let focus = g.probe == 1;
    let mode = match g.index {
        42 => Some((-0.076, "沿程三量剖面")),
        43 => Some((-0.014, "抽取速度剖面")),
        47 => Some((0.102, "定位相邻波谷")),
        _ => None,
    };
    if let Some((at, name)) = mode {
        super::tile(
            r.b,
            1.08,
            at,
            1.08,
            if focus { "合拢对照" } else { name },
            Some(Panel::Probe(u16::from(!focus))),
            GOLD,
        );
    }
    match g.index {
        40 => {
            pressure(&mut r, f, &p);
            let origin = vec3(0.61, -0.425, 0.134);
            r.b.lines.push((origin, origin + X * 0.89, WHITE));
            r.b.lines.push((origin, origin + Y * 0.219, WHITE));
            for (record, c) in g
                .comparisons
                .get(&40)
                .into_iter()
                .map(|a| (a, GOLD))
                .chain([(recipe, MINT)])
            {
                for data in &record.samples {
                    let pressure = data.readings[0].1 as f32;
                    let mark = origin
                        + X * (pressure / data.readings[1].1 as f32) * 0.89
                        + Y * (pressure / 12000. * 0.219);
                    r.b.beads.push((mark, 0.015, c));
                }
            }
            r.rack(-0.166, "已采压强 / 深度 · 金A 绿B", WHITE);
            r.rack(-0.49, "0–12 kPa / 0–1 m", WHITE);
        }
        41 => {
            float(&mut r, f, &p);
            let origin = vec3(0.592, -0.372, 0.127);
            let mark = |h: f32| origin + X * h * 0.499 + Y * h.min(1.) * 0.208;
            r.b.lines.push((origin, origin + X * 0.9, WHITE));
            r.b.lines.push((origin, mark(1.), MINT));
            r.b.lines.push((mark(1.), mark(1.8), MINT));
            r.b.lines.push((mark(1.), mark(1.) - 0.207 * Y, GOLD));
            r.b.beads.push((mark(p[0] + p[1]), 0.016, WHITE));
            r.rack(-0.454, "浸深 0–1.8 m · 1 m 起全浸", WHITE);
        }
        42 => venturi(&mut r, f, &p, focus, t, g),
        43 => {
            laminar(&mut r, f, &p, focus);
            let origin = vec3(0.61, -0.382, 0.13);
            r.b.lines.push((origin, origin + 0.87 * X, WHITE));
            r.b.lines.push((origin, origin + 0.237 * Y, WHITE));
            for (record, c) in g
                .comparisons
                .get(&43)
                .into_iter()
                .map(|a| (a, GOLD))
                .chain([(recipe, MINT)])
            {
                for s in &record.samples {
                    let y = s.readings[0].1;
                    if y > 0. {
                        // Even during a radius preview the sample is still
                        // the original pair (Q,v_mean), so recover A=Q/v_mean.
                        let radius = (y / (std::f64::consts::PI * s.readings[2].1)).sqrt();
                        let spot = origin
                            + X * ((radius * 1000.).log2() as f32 * 0.422)
                            + Y * (0.039 * (y * 1e9).log10() as f32);
                        r.b.beads.push((spot, 0.016, c));
                    }
                }
            }
            for n in 0..=2 {
                let x = origin + X * (0.422 * n as f32);
                r.b.lines.push((x, x + Y * 0.019, WHITE));
            }
            for n in 0..=6 {
                let y = origin + Y * (0.039 * n as f32);
                r.b.lines.push((y, y + X * 0.022, WHITE));
            }
            r.rack(-0.119, "流量每格 ×10 · 起点 1 μL/s", WHITE);
            r.rack(-0.465, "双对数 · 半径 1 / 2 / 4 mm", WHITE);
        }
        44 => couette(&mut r, f, &p, t as f32),
        45 => stokes(&mut r, f, &recipe.params, t),
        46 => bucket(&mut r, f, &p, g.probe),
        47 => wake(&mut r, f, &p, g.probe, recipe, g.cursor),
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
                let z = Z * 0.063;
                r.line(a - z, b - z, STEEL);
                r.line(a - z, a + z, STEEL);
                r.line(a + z, b + z, c);
                wall.push((a, b));
            }
            PINK => r.arrow(a + Z * 0.195, a + 0.69 * (b - a) + Z * 0.195, 0.006, c),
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
    r.block(vec3(0., -0.558, -0.066), vec3(1.829, 0.027, 0.178), SLATE);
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

fn venturi(r: &mut Rig, f: &Frame, p: &[f32], focus: bool, t: f64, g: &Gallery) {
    for x in [-0.849, 0.849] {
        flange(r, x, 0.34, STEEL);
    }
    for &(a, b, c) in &f.lines {
        if c != WHITE {
            continue;
        }
        let (a, b) = (point(a), point(b));
        for j in 0..5 {
            let (s, k) = (j as f32 * TAU / 10.).sin_cos();
            let radial = Y * k + Z * s;
            r.line(
                X * a.x + radial * a.y,
                X * b.x + radial * b.y,
                if j == 0 { WHITE } else { SLATE },
            );
        }
    }
    // Draw the two tracked faces of a material slug on a common axial
    // slice. Further pulses remain dim and do not obscure the first.
    let first = flu::dye_interval(p[0] as f64, p[1] as f64, t);
    let mut section = 0;
    for &(a, b, c) in &f.lines {
        if c != MINT {
            continue;
        }
        let (a, b) = (point(a), point(b));
        let color = if section < 2 && first.is_some() {
            if section == 0 { PINK } else { MINT }
        } else {
            0x367a81
        };
        r.line(a + Z * 0.128, b + Z * 0.128, color);
        if section < 2 && first.is_some() {
            r.ball(a + Z * 0.13, 0.011, color);
            r.ball(b + Z * 0.13, 0.011, color);
        }
        section += 1;
    }
    if let Some([a, b]) = first {
        let start = vec3(0.85 * a as f32, 0.384, 0.286);
        let end = vec3(0.85 * b as f32, 0.384, 0.286);
        r.line(start, end, WHITE);
        r.line(start - Y * 0.031, start + Y * 0.031, PINK);
        r.line(end - Y * 0.031, end + Y * 0.031, MINT);
        r.label(
            vec3(-0.478, 0.465, 0.299),
            0.737,
            format!("首段 {:.1} cm", 100. * (b - a)),
            MINT,
        );
    }
    if focus {
        let at = |x: f32, j: usize| {
            let area = flu::area_ratio(x as f64, p[0] as f64) as f32;
            let speed = p[1] / area;
            let dynamic = 500. * speed.powi(2);
            let loss = 500. * p[2] * (p[1] / p[0]).powi(2) * ((x + 0.7) / 0.7).clamp(0., 1.);
            let y = [
                speed / 7.,
                (500. * p[1] * p[1] - dynamic - loss) / 36000.,
                dynamic / 36000.,
            ][j];
            vec3(0.85 * x, [0.126, -0.092, 0.011][j] + 0.139 * y, 0.363)
        };
        r.block(vec3(0., 0., 0.33), vec3(1.72, 0.579, 0.02), INK);
        for (j, c) in [GOLD, PINK, BLUE].into_iter().enumerate() {
            for i in -50..50 {
                r.line(at(i as f32 / 50., j), at((i + 1) as f32 / 50., j), c);
            }
            r.ball(at(p[3], j), 0.012, c);
        }
        r.rack(-0.222, "金速度 · 红静压差 · 蓝动压", WHITE);
        r.rack(-0.364, "满格 7 m/s 或 36 kPa", WHITE);
    }
    let xx = p[3] * 0.85;
    let radius = 0.34 * (p[1] / f.readings[0].1 as f32).sqrt();
    flange(r, xx, radius + 0.006, GOLD);
    let at = vec3(xx, -0.409, 0.311);
    r.rod(at - Z * 0.028, at, 0.069, SLATE);
    let dial = f.readings[1].1 as f32 * 4. / 36000.;
    r.line(
        at + Z * 0.01,
        at + vec3(-0.05 * dial.cos(), 0.05 * dial.sin(), 0.01),
        PINK,
    );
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
    if !focus {
        for (j, sign) in [1., -1.].into_iter().enumerate() {
            let c = if j == 0 { PINK } else { MINT };
            let jaw = vec3(-0.233, sign * (throat + 0.03), 0.402);
            r.rod(jaw - Z * 0.062, vec3(-0.066, jaw.y, 0.071), 0.014, c);
            r.rod(jaw - Z * 0.073, jaw - Z * 0.021, 0.052, STEEL);
            r.socket(jaw, Panel::Probe(4310 + j as u16), c);
            if let [a, p, b, q] = g.drawing.as_slice() {
                let (o, hit) = if (p.y > q.y) == (j == 0) {
                    (*a, *p)
                } else {
                    (*b, *q)
                };
                let latch = r.map(jaw);
                r.b.lines.push((o, hit, c));
                r.b.lines.push((hit, latch, c));
                r.b.beads.push((hit, 0.016, WHITE));
                r.tube(jaw + Z * 0.014, jaw + Z * 0.021, 0.068, 0.061, c);
            }
        }
        r.rack(
            -0.222,
            if g.drawing.len() == 4 {
                "双手调节 · 松开锁定喉口"
            } else {
                "双手捏上下彩环 · 单手调白环"
            },
            WHITE,
        );
    }
    r.label(
        vec3(0., 0.595, 0.155),
        1.61,
        "染色 0.05 s · 青首粉尾 · 金环测压",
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

fn profile(r: &mut Rig, f: &Frame, expanded: bool, plate: bool) {
    let mut last = None;
    for &(a, b, c) in &f.lines {
        if c == BLUE {
            let base = if plate {
                0.477
            } else if expanded {
                0.067
            } else {
                -0.412
            };
            let from = vec3(base, a[1] as f32, if plate { 0.026 } else { 0.318 });
            let to = from + (point(b) - point(a)) * if expanded { 0.925 } else { 0.54 };
            r.arrow(from, to, 0.004, c);
            if let Some(q) = last {
                r.line(q, to, WHITE);
            }
            last = Some(to);
        }
    }
    let mut old: Option<Vec3> = None;
    for &(a, _, _) in &f.balls {
        let at = point(a) + Z * if plate { 0.127 } else { 0.191 };
        if let Some(q) = old
            && (at.y - q.y).abs() <= 0.034
        {
            r.line(q, at, MINT);
        }
        r.b.beads.push((r.map(at), 0.012, MINT));
        old = Some(at);
    }
}

fn laminar(r: &mut Rig, f: &Frame, p: &[f32], focus: bool) {
    let rad = 100. * p[0];
    for x in [-0.836, 0.836] {
        // Section the front of the mounting collars. The axial dye sheet
        // remains in the transparent bore right up to the inlet/outlet.
        for j in 0..16 {
            let at = |n: i32| {
                let phi = TAU * n as f32 / 32.;
                vec3(x, rad * phi.cos(), -rad * phi.sin())
            };
            r.rod(at(j), at(j + 1), 0.018, STEEL);
        }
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
    profile(r, f, focus, false);
    for &(xyz, _, _) in &f.balls {
        let at = point(xyz);
        if (at.y.abs() - rad).abs() < 0.0001 {
            let mark = at + vec3(0., 0., rad + 0.093);
            r.line(at, mark, MINT);
            r.ball(mark, 0.016, MINT);
        }
    }
    if focus {
        for j in -12..=12 {
            let u = j as f32 / 12.;
            let mark = vec3(
                0.067 + 1.85 * f.readings[1].1 as f32 * (1. - u * u),
                u * rad,
                0.328,
            );
            r.b.beads.push((r.map(mark), 0.008, GOLD));
        }
    }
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
    profile(r, f, false, true);
    r.rack(
        0.047,
        format!("每 1 m² 维持力 {:.3} N", f.readings[1].1),
        GOLD,
    );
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
    r.dial(vec3(-0.825, 0.457, 0.142), 0, p[0] as f32 * 15200., GOLD);
    let ratio = f.readings[0].1 / f.readings[3].1;
    for (dx, size, c) in [
        (0.031, -0.10, PINK),
        (0.086, 0.05, MINT),
        (0.138, 0.05 * ratio as f32, BLUE),
    ] {
        let start = center + X * dx + Z * 0.245;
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
        if t >= time {
            let tick = (time * 60000.).ceil() as u64;
            super::tile(
                r.b,
                0.799 + j as f32 * 0.561,
                -0.314,
                0.533,
                format!("门{} {:.3} ms", j + 1, time * 1000.),
                Some(Panel::Locate(tick)),
                GOLD,
            );
        }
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

fn bucket(r: &mut Rig, f: &Frame, p: &[f32], section: u16) {
    // Axial exaggeration is the model's 8 display units per metre.
    let offset = vec3(-0.222, 0., 0.);
    let map = |a| offset + point(a) * vec3(1., 1., 1.2);
    for j in 0..28 {
        let (s, c) = (TAU * j as f32 / 28.).sin_cos();
        if c > 0. {
            continue;
        }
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
    let depth = match section {
        1 => -0.304,
        2 => 0.304,
        _ => 0.,
    };
    let axis = offset + Z * depth;
    let chord = (0.6_f32.powi(2) - depth * depth).sqrt();
    let height = |x: f32| {
        axis + vec3(
            x,
            -0.3 + 8. * f.readings[1].1 as f32 * (x * x + depth * depth) / (2.4 * 2.4),
            0.,
        )
    };
    for n in -18..18 {
        let q = |j: i32| height(chord * j as f32 / 18.);
        r.line(q(n), q(n + 1), GOLD);
        if n % 3 == 0 {
            r.line(q(n), q(n).with_y(-0.397), STEEL);
        }
    }
    let grip = vec3(0.632, 0.295, 0.341);
    r.line(height(chord), grip, WHITE);
    r.socket(
        grip,
        Panel::Probe(match section {
            0 => 2,
            2 => 1,
            _ => 0,
        }),
        WHITE,
    );
    r.rack(
        -0.199,
        format!("白环移剖面 · 偏轴 {:+.3} m", depth / 2.4),
        GOLD,
    );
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
        vec3(0., -0.487, 0.564),
        0.902,
        if p[2] == 0. {
            "实验室系"
        } else {
            "共转系"
        },
        MINT,
    );
    r.rack(0.24, "高差纵向放大 ×3.33", WHITE);
    // Fit h versus r² through the origin using the same displayed section,
    // independent of the analytic slope channel.
    let (xy, xx) = f
        .balls
        .iter()
        .skip(1)
        .fold((0., 0.), |(xy, xx), (a, _, _)| {
            let radius_sq = (a[0] - 0.66) / 3.;
            let height = (a[1] + 0.3) / 8.;
            (xy + height * radius_sq, xx + radius_sq * radius_sq)
        });
    r.rack(0.103, format!("模型剖面拟合 {:.5} /m", xy / xx), GOLD);
    if p[1] > 0. {
        r.rack(
            -0.035,
            format!(
                "反推 g {:.3} m/s²",
                p[0] as f64 * p[0] as f64 * p[1] as f64 * p[1] as f64 / (2. * f.readings[0].1)
            ),
            MINT,
        );
    }
    let marker = vec3(
        0.489 + 5.73 * p[1] * p[1],
        f.readings[0].1 as f32 * 8. - 0.3,
        0.041,
    );
    r.ball(marker, 0.018, MINT);
}

fn wake(
    r: &mut Rig,
    f: &Frame,
    p: &[f32],
    selector: u16,
    recipe: &model::lab::Recipe,
    cursor: Option<u64>,
) {
    let focus = selector == 1;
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
            if z.abs() > 0.034
                && ((a.x + 0.7) / 0.02).round() as i32 % 7 == 0
                && ((a.y + 0.24) / 0.038).round() as i32 % 4 == 0
            {
                r.line(a - 0.012 * X, a + 0.012 * X, WHITE);
                if z > 0. {
                    r.line(a - 0.012 * Y, a + 0.012 * Y, WHITE);
                }
            }
            r.quad(
                [
                    panel - dx - dy,
                    panel + dx - dy,
                    panel + dx + dy,
                    panel - dx + dy,
                ],
                color,
            );
        } else if c == WHITE || selector != 4 && !(selector == 2 && c == GOLD) {
            r.line(a, b, c);
        }
    }
    if p[2] != 0. || selector >= 2 {
        for (j, (h, c)) in [(6., MINT), (13., GOLD)].into_iter().enumerate() {
            let u = vec3(-0.68, -0.24 + 0.038 * h, 0.);
            let active = if selector == 4 {
                false
            } else if selector == 2 {
                j == 0
            } else {
                p[2] != 0. || selector == 3
            };
            let grip = u + Z * 0.205;
            if active {
                r.rod(grip, u + Z * 0.012, 0.014, c);
                r.ball(u, 0.018, c);
            }
            if selector == 4 && j == 0 {
                r.socket(grip, Panel::Probe(2), c);
            } else if selector == 2 && j == 1 {
                r.socket(grip, Panel::Probe(3), c);
            }
        }
    }
    if p[2] != 0. && !focus && selector != 4 && selector != 2 {
        super::tile(
            r.b,
            1.08,
            -0.05,
            1.08,
            "拔起染料针",
            Some(Panel::Probe(4)),
            MINT,
        );
    }
    let probe = point(f.handles[0].0);
    r.rod(probe, probe + Z * 0.16, 0.009, WHITE);
    let knob = vec3(probe.x, 0.396, 0.187);
    r.rod(probe + Z * 0.16, knob, 0.005, WHITE);
    r.handle(knob + 0.058 * Z, 0, WHITE);
    r.dial(vec3(-0.834, 0.36, 0.177), 2, p[2] * 1.57, GOLD);
    r.handle(vec3(0.883, probe.y, 0.067), 1, BLUE);
    if focus && let Ok(full) = recipe.frame(recipe.tick) {
        history.clear();
        for &(a, b, c) in &full.lines {
            if c == GOLD && a[1] < -0.251 {
                if history.is_empty() {
                    history.push(point(a));
                }
                history.push(point(b));
            }
        }
    }
    // One pair of minima drives the event locators, the interval and the
    // two physical markers. At a shared minimum keep the interval which
    // ends there, so dragging between its two troughs cannot switch pairs.
    let minima = history
        .windows(3)
        .enumerate()
        .filter_map(|(i, w)| (w[0].y > w[1].y && w[1].y <= w[2].y).then_some(i + 1))
        .collect::<Vec<_>>();
    let current = (cursor.unwrap_or(0) as f64 / 2.4).round() as usize;
    let selected = if focus {
        minima
            .windows(2)
            .find(|pair| pair[1] >= current)
            .or_else(|| minima.windows(2).last())
    } else {
        minima.windows(2).last()
    };
    if focus {
        if let Some(&[lo, hi]) = selected {
            let [a, b] = [lo, hi].map(|i| (i as f64 * 2.4).round() as u64);
            for (j, n) in [a, (a + b) / 2, b].into_iter().enumerate() {
                super::tile(
                    r.b,
                    1.08,
                    -0.052 - 0.139 * j as f32,
                    1.08,
                    format!(
                        "{} · {:.2} s",
                        ["首谷", "半周期", "次谷"][j],
                        25. + (n as f64 / 2.4).round() * 0.01
                    ),
                    Some(Panel::Locate(n)),
                    GOLD,
                );
            }
        } else {
            r.rack(-0.209, "需录到第二个完整谷", WHITE);
        }
    }
    let marker = vec3(-0.8 + (f.readings[2].1 as f32 - 25.) * 0.32, -0.492, 0.026);
    r.line(marker - Y * 0.083, marker + Y * 0.083, WHITE);
    if focus && recipe.tick > 0 {
        r.socket(marker + Z * 0.157, Panel::Probe(4000), MINT);
    }
    for v in &mut history {
        v.y = -0.499 + (v.y + 0.48) * 0.756;
    }
    for pair in history.windows(2) {
        r.line(pair[0], pair[1], GOLD);
    }
    if let Some(&[lo, hi]) = selected {
        for j in [lo, hi] {
            let v = history[j];
            r.ball(v + Z * 0.007, 0.018, WHITE);
            r.line(v + Y * 0.027, v + Y * 0.153, WHITE);
        }
        r.rack(
            0.225,
            format!("相邻谷间隔 {:.2} s", (hi - lo) as f32 * 0.01),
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
        vec3(0., -0.295, 0.175),
        1.664,
        if p[2] == 0. {
            "涡量 红正蓝负 · 下方升力系数"
        } else {
            "左侧切换流线、轨迹、迹线"
        },
        WHITE,
    );
}
