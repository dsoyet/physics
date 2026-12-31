//! Optical trains and detectors. Screen traces use linear intensity from the model.
use super::{
    Gallery,
    rig::{COPPER, INK, Rig, SLATE, STEEL, X, Y, Z, point, sample},
};
use glam::{Quat, Vec3, vec3};
use model::lab::{BLUE, Frame, GOLD, MINT, PINK, WHITE};
use protocol::{Board, Panel};
use std::f32::consts::{PI, TAU};

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    if !(16..24).contains(&g.index) && g.index != 48 {
        return false;
    }
    let recipe = &g.runs[&g.index];
    let p = recipe.params.iter().map(|&x| x as f32).collect::<Vec<_>>();
    let f = &g.frame;
    let mut r = Rig::new(b, g.spin + if g.index == 17 { 0.39 } else { 0. });
    let focus = g.probe == 1;
    let time =
        (recipe.clock.0 * g.cursor.unwrap_or(recipe.tick) as f64 / recipe.clock.1 as f64) as f32;
    let control = match g.index {
        16 => Some((-0.454, "分解双缝相量")),
        18 => Some((-0.291, "扫描临界角")),
        19 => Some((-0.279, "展开三路角度曲线")),
        20 => Some((-0.205, "细调手轮")),
        21 => Some((-0.131, "切换白光谱")),
        22 => Some((-0.211, "双探头量一级角")),
        23 => Some((-0.196, "单频分解")),
        _ => None,
    };
    if let Some((y, name)) = control {
        super::tile(
            r.b,
            1.08,
            y,
            1.08,
            if g.index == 20 && g.probe >= 2000 {
                "返回装置"
            } else if focus {
                "恢复原视图"
            } else {
                name
            },
            Some(Panel::Probe(u16::from(!focus))),
            GOLD,
        );
    }
    let start = r.b.lines.len();
    match g.index {
        16 => slits(&mut r, f, &p, focus, g),
        17 => lens(&mut r, f, &p),
        18 => interface(&mut r, f, &p, focus, g),
        19 => polarizers(&mut r, f, &p, focus, g),
        20 => michelson(&mut r, f, &p, focus, time, g),
        21 => film(&mut r, f, &p, focus),
        22 => grating(&mut r, f, &p, focus, g),
        23 => fourier(&mut r, f, &p, focus, time, g),
        48 => photons(&mut r, g, f, &p),
        _ => unreachable!(),
    }
    if g.palette {
        for (_, _, c) in &mut r.b.lines[start..] {
            *c = match *c {
                MINT => 0xffff77,
                PINK => 0xc0aaff,
                _ => *c,
            };
        }
    }
    true
}

fn rail(r: &mut Rig, y: f32) {
    for z in [-0.102, 0.102] {
        r.rod(vec3(-0.88, y, z), vec3(0.88, y, z), 0.02, STEEL);
    }
    for x in [-0.84, 0.84] {
        r.block(vec3(x, y - 0.037, 0.), vec3(0.105, 0.066, 0.294), SLATE);
    }
    for j in -16..=16 {
        let at = vec3(j as f32 * 0.05, y - 0.006, 0.126);
        r.line(at, at + Y * if j % 4 == 0 { 0.041 } else { 0.018 }, WHITE);
    }
}

fn post(r: &mut Rig, x: f32, y: f32, top: f32) {
    r.block(vec3(x, y + 0.026, 0.), vec3(0.112, 0.061, 0.248), SLATE);
    r.rod(vec3(x, y, 0.), vec3(x, top, 0.), 0.015, WHITE);
    r.rod(
        vec3(x, y + 0.045, 0.),
        vec3(x, y + 0.097, 0.),
        0.034,
        COPPER,
    );
}

fn sensor(r: &mut Rig, at: Vec3, w: f32, h: f32) {
    r.block(at, vec3(w + 0.046, h + 0.055, 0.05), STEEL);
    r.block(at + Z * 0.031, vec3(w, h, 0.016), INK);
}

fn intensity(c: u32, power: f32) -> u32 {
    // Display gamma only. Geometric heights and exported samples stay linear.
    let gain = power.clamp(0., 1.).sqrt();
    u32::from_be_bytes(c.to_be_bytes().map(|n| (n as f32 * gain) as u8))
}

fn slit_plate(r: &mut Rig, p: Vec3, half: f32, offset: f32, closed: bool) {
    let inner = offset - half;
    let outer = offset + half;
    let width = 0.56 - outer;
    r.block(p, vec3(2. * inner, 0.144, 0.065), SLATE);
    for s in [-1., 1.] {
        let mid = p + X * (offset * s);
        r.block(
            p + X * ((outer + width * 0.5) * s),
            vec3(width, 0.144, 0.065),
            SLATE,
        );
        for side in [-1., 1.] {
            r.rod(
                mid + X * half * side - Y * 0.068,
                mid + X * half * side + Y * 0.068,
                0.006,
                WHITE,
            );
        }
        if s > 0. && closed {
            r.block(
                mid + Z * 0.046,
                vec3(half * 2. + 0.023, 0.148, 0.028),
                COPPER,
            );
        }
    }
    r.block(p - Y * 0.078, vec3(1.16, 0.019, 0.093), STEEL);
}

fn slits(r: &mut Rig, f: &Frame, p: &[f32], focus: bool, g: &Gallery) {
    let half = p[0] * 0.0013;
    let offset = p[1] * 0.0013;
    let closed = p[5] > 0.5;
    rail(r, -0.551);
    post(r, 0., -0.551, -0.29);
    let plate = vec3(0., -0.316, -0.095);
    slit_plate(r, plate, half, offset, closed);
    // A close screen is deliberately outside this Fraunhofer solver.
    let latch = r.slide(
        g,
        0,
        vec3(-0.881, 0.369, 0.227),
        vec3(-0.881, 0.151, 0.227),
        GOLD,
    );
    let shift = latch.y - 0.369;
    sensor(r, vec3(0., 0.296 + shift, 0.102), 1.71, 0.441);
    if g.mounted & 1 != 0 || g.fitting.is_some() {
        r.label(vec3(0., 0.44, 0.15), 1.61, "屏距 1 mm · 已离开远场", GOLD);
        r.label(
            vec3(0., 0.10, 0.17),
            1.56,
            "近似失效 · 不计算近场强度",
            PINK,
        );
        r.rack(-0.28, "上拖左侧屏扣回到 2 m", MINT);
        return;
    }
    let x = p[3] * 0.021;
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if a.z < -0.4 {
            let center = vec3(-0.74, if c == PINK { -0.31 } else { -0.054 }, 0.079);
            let d = b - a;
            r.tube(center - 0.034 * Z, center, 0.12, 0.112, STEEL);
            if d.length() > 0.0001 {
                r.arrow(center, center + d * 0.88, 0.009, c);
            } else {
                r.ball(center, 0.011, c);
            }
        } else if c == MINT || c == GOLD {
            let graph = |u: Vec3| vec3(u.x, 0.268 + 0.44 * (u.y - 0.06), 0.16);
            r.line(graph(a), graph(b), c);
            if c == MINT {
                let i = (a.y - 0.06) / 0.48;
                let at = vec3((a.x + b.x) * 0.5, 0.179, 0.15);
                r.quad(
                    [
                        at + vec3(-0.0022, -0.064, 0.),
                        at + vec3(0.0022, -0.064, 0.),
                        at + vec3(0.0022, 0.064, 0.),
                        at + vec3(-0.0022, 0.064, 0.),
                    ],
                    intensity(0xffad6b, i),
                );
            }
        } else if c != WHITE {
            let section = |u: Vec3| vec3(u.x, u.y - 0.126 + 0.91 * u.z, -0.095 + u.z * 0.58);
            r.line(section(a), section(b), c);
        }
    }
    for j in -4..=4 {
        let a = vec3(j as f32 * 0.21, 0.086, 0.18);
        r.line(a, a + Y * 0.024, WHITE);
    }
    if focus && !closed {
        let line = |x: f64| {
            let delta =
                model::lab::opt::slit(p[0] as f64, p[1] as f64, p[2] as f64, x, p[4] as f64, 1.)[2];
            vec3(
                0.021 * x as f32,
                0.272 + 0.21 * (delta * 0.5).cos().powi(2) as f32,
                0.173,
            )
        };
        for i in -200..200 {
            r.line(line(i as f64 * 0.2), line((i + 1) as f64 * 0.2), BLUE);
        }
    }
    let sin3 = 3. * 0.001 * p[2] / p[1];
    let third = 42. * sin3 / (1. - sin3 * sin3).sqrt();
    if p[4] == 0. && third <= 0.84 && !closed {
        for s in [-1., 1.] {
            let a = vec3(s * third, 0.28, 0.186);
            r.arrow(a + Y * 0.121, a, 0.006, PINK);
        }
    }
    let needle = vec3(x, 0.15, 0.198);
    r.rod(needle - Y * 0.14, needle + Y * 0.101, 0.007, WHITE);
    r.handle(needle - Y * 0.14 + Z * 0.041, 3, WHITE);
    r.handle(plate - X * offset + Z * 0.115, 0, GOLD);
    r.handle(plate + X * offset + Z * 0.115, 1, BLUE);
    r.dial(vec3(0.746, -0.285, 0.08), 4, p[4], PINK);
    r.block(
        plate + vec3(0.476, 0., 0.08),
        vec3(0.115, 0.112, 0.075),
        COPPER,
    );
    r.handle(plate + vec3(0.476, 0., 0.137), 5, GOLD);
    r.label(vec3(-0.32, -0.463, 0.135), 0.57, "左调缝宽", GOLD);
    r.label(vec3(0.25, -0.463, 0.135), 0.55, "右调缝距", BLUE);
    r.label(
        vec3(0.683, -0.465, 0.16),
        0.348,
        if closed { "开缝" } else { "遮缝" },
        GOLD,
    );
    r.label(
        vec3(0., 0.604, 0.2),
        1.68,
        "−40 mm    /    屏距 2 m    /    +40 mm",
        WHITE,
    );
    r.rack(
        -0.185,
        if focus && !closed {
            format!("蓝线干涉因子 {:.3}", (f.readings[3].1 * 0.5).cos().powi(2))
        } else {
            format!("探针 {:.1} mm", p[3])
        },
        WHITE,
    );
    r.rack(
        -0.32,
        if closed {
            "仅剩单缝包络"
        } else if p[0] == 50. && p[1] == 150. && p[4] == 0. {
            "第三级落在包络零点"
        } else {
            "红箭头为同相第三级"
        },
        GOLD,
    );
}

fn lens(r: &mut Rig, f: &Frame, p: &[f32]) {
    rail(r, -0.437);
    let (obj, focus, screen) = (-p[0], p[1], p[2]);
    for (x, y) in [(obj, 0.), (0., -0.301), (screen, -0.318)] {
        post(r, x, -0.437, y);
    }
    r.tube(-X * 0.026, X * 0.026, 0.336, 0.311, STEEL);
    for sign in [-1., 1.] {
        let lens = |u: f32| vec3(sign * 0.044 * (1. - u * u), u * 0.31, 0.);
        for j in -16..16 {
            r.line(lens(j as f32 / 16.), lens((j + 1) as f32 / 16.), BLUE);
        }
    }
    for &(a, b, c) in &f.lines {
        if c == GOLD || c == PINK || c == WHITE {
            r.line(point(a), point(b), c);
        }
    }
    for d in [-focus, focus] {
        r.ball(X * d, 0.019, GOLD);
    }
    r.arrow(X * obj, vec3(obj, 0.14, 0.), 0.012, MINT);
    r.handle(vec3(obj, 0.14, 0.127), 0, MINT);
    r.handle(vec3(-focus, -0.204, 0.234), 1, GOLD);
    r.line(vec3(-focus, -0.204, 0.234), -focus * X, GOLD);
    // Frosted screen frame. Sampling grid makes the ray intersections visible edge-on.
    for sign in [-1., 1.] {
        let o = screen * X;
        r.rod(
            o + sign * 0.26 * Z - 0.32 * Y,
            o + sign * 0.26 * Z + 0.32 * Y,
            0.014,
            STEEL,
        );
        r.rod(
            o + sign * 0.32 * Y - 0.26 * Z,
            o + sign * 0.32 * Y + 0.26 * Z,
            0.014,
            STEEL,
        );
    }
    for j in -5..=5 {
        let row = vec3(screen, j as f32 * 0.06, 0.);
        r.line(row - Z * 0.25, row + Z * 0.25, SLATE);
    }
    if let Some(distance) = sample(f, "像距") {
        let x = distance as f32;
        let y = 0.14 * x / obj;
        if y.abs() < 0.54 && x.abs() < 0.91 {
            r.arrow(x * X, vec3(x, y, 0.), 0.009, PINK);
        }
    }
    r.handle(vec3(screen, 0.319, 0.31), 2, BLUE);
    r.label(
        vec3(0., 0.592, 0.16),
        1.61,
        "推发光箭头   /   沿轨移动磨砂屏",
        WHITE,
    );
    r.label(
        vec3(0., -0.566, 0.13),
        1.5,
        if sample(f, "清晰实像") == Some(1.) {
            "合焦 · 倒立实像"
        } else {
            "未合焦 · 每格 5 cm"
        },
        GOLD,
    );
}

fn interface(r: &mut Rig, f: &Frame, p: &[f32], focus: bool, g: &Gallery) {
    let d = vec3(-p[0].sin(), -p[0].cos(), 0.);
    let beam = d * 0.58;
    r.block(vec3(0., -0.306, -0.225), vec3(1.806, 0.60, 0.065), 0x1b546e);
    r.block(-Z * 0.13, vec3(1.823, 0.012, 0.05), STEEL);
    r.rod(d * 0.67 + Z * 0.03, d * 0.51 + Z * 0.03, 0.059, COPPER);
    r.rod(d * 0.512 + Z * 0.03, d * 0.485 + Z * 0.03, 0.047, GOLD);
    r.handle(beam + Z * 0.142, 0, GOLD);
    for j in 0..=18 {
        let a = j as f32 * PI / 36.;
        let v = vec3(-a.sin(), -a.cos(), 0.);
        r.line(
            0.433 * v,
            if j % 3 == 0 { 0.486 * v } else { 0.45 * v },
            WHITE,
        );
    }
    for &(a, b, c) in &f.lines {
        r.line(point(a), point(b), c);
    }
    for j in 0..8 {
        let a = Y * (j as f32 * 0.073) + Z * 0.002;
        r.line(a, a + Y * 0.035, WHITE);
    }
    let q = p[1] * p[0].sin();
    if q < 1. {
        r.arrow(
            Vec3::ZERO,
            vec3(q, (1. - q * q).sqrt(), 0.) * 0.54,
            0.011,
            MINT,
        );
    }
    let section = r.slide(
        g,
        0,
        vec3(-0.769, 0.107, 0.291),
        vec3(-0.769, 0.44, 0.291),
        MINT,
    );
    if section.y > 0.11 {
        // Perpendicular TE amplitude section. Depth is in vacuum wavelengths.
        let base = vec3(-0.621, 0.041, 0.302);
        let height = section.y - 0.107;
        r.line(base, base + Y * height, WHITE);
        if q > 1. {
            let depth = sample(f, "衰减深度波长比").unwrap() as f32;
            let at = |u: f32| base + Y * height * u + X * (0.283 * (-2. * u / depth).exp());
            for k in 0..50 {
                r.line(at(k as f32 / 50.), at((k + 1) as f32 / 50.), GOLD);
            }
            r.rack(-0.438, "法向振幅比 · 深度 0–2 λ", GOLD);
        }
    }
    let h = 0.29 * p[2];
    r.rod(vec3(0.865, 0., 0.29), vec3(0.865, 0.61, 0.29), 0.013, STEEL);
    r.rod(vec3(0., h, 0.29), vec3(0.865, h, 0.29), 0.007, GOLD);
    r.handle(vec3(0.865, h, 0.331), 2, GOLD);
    r.label(vec3(-0.36, 0.604, 0.271), 0.99, "空气 · 高度 0–2 λ", BLUE);
    r.label(
        vec3(0.54, -0.491, 0.143),
        0.73,
        format!("临界角 {:.1}°", f.readings[3].1.to_degrees()),
        WHITE,
    );
    if focus {
        let axis = vec3(0.588, -0.456, 0.149);
        let angle = |v: f32| {
            axis + vec3(
                0.919 * v / (PI / 2.),
                0.104 * model::lab::opt::reflection(v as f64, p[1] as f64) as f32,
                0.,
            )
        };
        for i in 0..90 {
            r.b.lines.push((
                angle((i as f32).to_radians()),
                angle(((i + 1) as f32).to_radians()),
                BLUE,
            ));
        }
        r.b.lines.push((axis, axis + 0.92 * X, WHITE));
        for (u, color) in [(p[0], GOLD), (f.readings[3].1 as f32, PINK)] {
            let pt = angle(u);
            r.b.lines.push((pt, pt.with_y(axis.y), color));
            r.b.beads.push((pt, 0.012, color));
        }
        r.rack(-0.166, "反射率 0–1 · 角度 0–90°", WHITE);
    }
    r.rack(0.23, format!("玻璃侧入射 {:.1}°", p[0].to_degrees()), GOLD);
    if let Some(depth) = sample(f, "衰减深度波长比") {
        r.rack(-0.06, format!("1/e 深度  {depth:.3} λ"), WHITE);
    }
    r.rack(
        0.095,
        if q >= 1. {
            "全反射 · 检查场深度"
        } else {
            "未达临界角"
        },
        WHITE,
    );
}

fn polarizers(r: &mut Rig, f: &Frame, p: &[f32], focus: bool, g: &Gallery) {
    let mid = p[1] > 0.5;
    let turn = Quat::from_rotation_x(0.34) * Quat::from_rotation_y(-0.31);
    rail(r, -0.39);
    for (j, angle) in [0., p[0], PI / 2.].into_iter().enumerate() {
        let x = (j as f32 - 1.) * 0.6;
        let pos = turn * (x * X);
        let active = j != 1 || mid;
        r.rod(vec3(pos.x, -0.38, 0.), pos - Y * 0.265, 0.02, STEEL);
        if active {
            let axis = turn * X;
            r.tube(pos - 0.02 * axis, pos + 0.02 * axis, 0.302, 0.267, STEEL);
            let dir = turn * vec3(0., angle.cos(), angle.sin());
            let n = dir.cross(axis);
            for k in -4..=4 {
                let at = pos + n * (k as f32 * 0.053);
                let e = dir
                    * (0.266_f32.powi(2) - at.distance_squared(pos))
                        .max(0.)
                        .sqrt();
                r.line(at - e, at + e, if k == 0 { WHITE } else { SLATE });
            }
        }
        let power = f.readings[2 - j].1 as f32;
        let gauge = vec3(x, 0.495, 0.183);
        sensor(r, gauge, 0.451, 0.118);
        r.label(
            gauge + Z * 0.065,
            0.44,
            if active {
                format!("I{}  {:.3}", j + 1, power)
            } else {
                "已抽出".to_owned()
            },
            WHITE,
        );
        if power > 1e-6 {
            r.block(
                gauge + vec3(0.2 * (power - 1.), -0.047, 0.059),
                vec3(0.4 * power, 0.017, 0.013),
                MINT,
            );
        }
    }
    for &(a, b, c) in &f.lines {
        if c == MINT {
            r.line(turn * point(a), turn * point(b), MINT);
        }
    }
    r.dial(vec3(0., 0.246, 0.338), 0, p[0], GOLD);
    r.handle(vec3(0., -0.316, 0.3), 1, WHITE);
    r.rack(0.21, format!("转角 {:.1}°", p[0].to_degrees()), GOLD);
    let chart = |deg: f32, channel: usize| {
        let theta = deg.to_radians();
        let y = if mid {
            [1., theta.cos().powi(2), (theta.cos() * theta.sin()).powi(2)]
        } else {
            [1., 1., 0.]
        };
        vec3(-0.78 + 1.56 * deg / 90., -0.546 + 0.12 * y[channel], 0.25)
    };
    for (j, col) in [BLUE, PINK, GOLD].into_iter().enumerate() {
        if focus || j == 2 {
            for i in 0..90 {
                if j != 1 || i % 3 != 0 {
                    r.line(chart(i as f32, j), chart((i + 1) as f32, j), col);
                }
            }
            r.ball(chart(p[0].to_degrees(), j), 0.012, col);
        }
    }
    for i in 0..=6 {
        let x = -0.78 + 0.26 * i as f32;
        r.line(vec3(x, -0.549, 0.25), vec3(x, -0.567, 0.25), WHITE);
        if i % 2 == 0 {
            r.label(vec3(x, -0.593, 0.25), 0.198, format!("{}°", i * 15), WHITE);
        }
    }
    if focus {
        r.rack(0.05, "模型 · 初蓝 中红虚线 末金", WHITE);
        if let Some(points) = g.sweep.get(&19) {
            let mut n = 0;
            for (_, run) in points.iter().filter(|(_, r)| r.params[1] == p[1] as f64) {
                let obs = run.samples.last().unwrap();
                for (j, col) in [BLUE, PINK, GOLD].into_iter().enumerate() {
                    let center = vec3(
                        -0.78 + 1.56 * run.params[0].to_degrees() as f32 / 90.,
                        -0.546 + 0.12 * obs.readings[2 - j].1 as f32,
                        0.266 + j as f32 * 0.006,
                    );
                    r.tube(
                        center - Z * 0.003,
                        center + Z * 0.003,
                        0.023 - j as f32 * 0.004,
                        0.019 - j as f32 * 0.004,
                        col,
                    );
                }
                n += 1;
            }
            r.rack(-0.087, format!("圆环 · {n} 组实测点"), MINT);
        }
    }
    r.rack(
        0.383,
        if mid {
            "中片已插入 · 拖盘调角"
        } else {
            "拖底座插入中片"
        },
        GOLD,
    );
}

fn michelson(r: &mut Rig, f: &Frame, p: &[f32], focus: bool, time: f32, g: &Gallery) {
    let m = 0.56 + p[0] / 5000.;
    // Six reference wavelengths are drawn schematically. Only the round-trip
    // phase difference carries the mirror displacement.
    let phi = f.readings[2].1 as f32;
    for (direction, path, phase, color) in [(X, m, phi, GOLD), (Y, 0.396, 0., BLUE)] {
        let at = |s: f32| {
            let u = if s < 1. { s } else { 2. - s };
            let shift = if s < 1. {
                Vec3::ZERO
            } else {
                (X + Y - direction) * 0.016
            };
            direction * u * path
                + shift
                + Z * (0.075 + 0.06 * (TAU * (3. * s - time) + phase * s * 0.5).sin())
        };
        for j in 0..144 {
            r.line(at(j as f32 / 72.), at((j + 1) as f32 / 72.), color);
        }
    }
    r.block(vec3(0., 0.063, -0.175), vec3(1.86, 0.93, 0.048), SLATE);
    for (x, y) in [(-0.88, 0.46), (0.88, 0.46), (-0.88, -0.336), (0.88, -0.336)] {
        r.rod(vec3(x, y, -0.16), vec3(x, y, -0.117), 0.025, STEEL);
    }
    let axis = (X + Y).normalize();
    r.oriented(
        Vec3::ZERO,
        0.174 * axis,
        vec3(-0.016, 0.016, 0.),
        0.106 * Z,
        0xace8fb,
    );
    r.rod(vec3(-0.86, 0., 0.), vec3(-0.601, 0., 0.), 0.078, COPPER);
    r.rod(vec3(-0.632, 0., 0.), vec3(-0.59, 0., 0.), 0.047, GOLD);
    r.rod(-X * 0.598, Vec3::ZERO, 0.007, GOLD);
    r.rod(Vec3::ZERO, X * m, 0.007, GOLD);
    r.rod(Vec3::ZERO, Y * 0.396, 0.007, BLUE);
    r.rod(X * m + Y * 0.016, Y * 0.016, 0.006, GOLD);
    r.rod(Y * 0.396 + X * 0.016, X * 0.016, 0.006, BLUE);
    r.rod(-0.01 * X, -0.32 * Y - 0.01 * X, 0.005, GOLD);
    r.rod(0.01 * X, -0.32 * Y + 0.01 * X, 0.005, BLUE);
    r.block(vec3(0., -0.348, 0.), vec3(0.33, 0.04, 0.133), WHITE);
    r.block(vec3(m, 0., 0.), vec3(0.035, 0.264, 0.185), WHITE);
    let q = Quat::from_rotation_z(p[2] * 0.01);
    r.oriented(
        vec3(0., 0.407, 0.),
        q * X * 0.139,
        q * Y * 0.016,
        Z * 0.096,
        WHITE,
    );
    r.rod(
        vec3(0.218, -0.208, 0.),
        vec3(0.89, -0.208, 0.),
        0.016,
        STEEL,
    );
    r.block(vec3(m, -0.166, 0.), vec3(0.065, 0.141, 0.097), COPPER);
    r.dial(
        vec3(m, -0.228, 0.115),
        0,
        p[0] / p[1] * TAU * if focus { 2. } else { 1. },
        GOLD,
    );
    r.dial(vec3(0.286, 0.402, 0.035), 2, p[2] * 0.53, BLUE);
    sensor(r, vec3(0., -0.5, 0.166), 1.69, 0.147);
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == MINT {
            let power = (b.y - a.y) / 0.16;
            r.block(
                vec3(a.x, -0.5, 0.21),
                vec3(0.0206, 0.13, 0.009),
                intensity(MINT, power),
            );
        } else if matches!(c, GOLD | BLUE) && a.y > 0.15 && b.y > 0.15 {
            r.arrow(a + Z * 0.044, b + Z * 0.044, 0.01, c);
        }
    }
    r.arrow(
        vec3(0., -0.619, 0.235),
        vec3(0., -0.548, 0.235),
        0.008,
        WHITE,
    );
    r.label(vec3(-0.605, 0.593, 0.), 0.596, "往返相位", WHITE);
    r.label(vec3(0.29, 0.593, 0.), 0.58, "微倾镜", BLUE);
    if g.probe < 2000 {
        r.rack(
            0.23,
            if focus {
                "细调 · 每圈半波长"
            } else {
                "粗调 · 每圈一波长"
            },
            GOLD,
        );
    }
    if let Some(data) = g.sweep.get(&20)
        && g.probe >= 2000
    {
        let series: Vec<_> = data
            .iter()
            .enumerate()
            .filter(|(_, (_, s))| s.params[1..] == g.runs[&20].params[1..])
            .collect();
        if let (Some((_, a)), Some((_, b))) = (series.first(), series.last())
            && b.0 > a.0
        {
            let span = (b.0 - a.0) as f32;
            let peak = series
                .iter()
                .map(|(_, (_, v))| v.params[0].abs())
                .fold(1., f64::max);
            let count = series
                .iter()
                .map(|(_, (_, v))| v.samples.last().unwrap().readings[1].1)
                .fold(1., f64::max);
            let map = |t: i64, lane: i32, value: f64| {
                vec3(
                    -0.84 + 1.68 * (t - a.0) as f32 / span,
                    0.368 - 0.246 * lane as f32 + 0.166 * value as f32,
                    0.55,
                )
            };
            // Put the instrument history on the oscilloscope itself. Its
            // calibrated axes remain independent, its time base is shared.
            r.block(vec3(0., 0.193, 0.51), vec3(1.86, 0.802, 0.022), INK);
            for j in 0..3 {
                r.line(map(a.0, j, 0.), map(b.0, j, 0.), STEEL);
                r.line(map(a.0, j, 0.), map(a.0, j, 1.), WHITE);
            }
            for &(n, (t, run)) in &series {
                let c = run.samples.last().unwrap();
                let x = map(*t, 2, 0.);
                let selected = n + 2001 == g.probe as usize;
                if selected {
                    r.line(x - Y * 0.057, map(*t, 0, 1.12), WHITE);
                }
                for (j, (value, col)) in [
                    ((run.params[0] / peak + 1.) * 0.5, BLUE),
                    (c.readings[1].1 / count, GOLD),
                    (c.readings[0].1, MINT),
                ]
                .into_iter()
                .enumerate()
                {
                    let at = map(*t, j as i32, value);
                    r.ball(at + Z * 0.012, 0.014, col);
                }
                r.socket(
                    x - Y * 0.139 + Z * 0.018,
                    Panel::Probe((2001 + n) as u16),
                    if selected { GOLD } else { WHITE },
                );
            }
            r.rack(0.23, format!("蓝 位移 ±{peak:.0} nm"), BLUE);
            r.rack(0.106, format!("金 周期 0–{count:.1}"), GOLD);
            r.rack(-0.021, "青 相对强度 0–1", MINT);
            r.rack(-0.342, format!("操作时间 0–{:.2} s", span * 1e-9), WHITE);
            if let Some((t, s)) = data.get((g.probe as usize).saturating_sub(2001))
                && g.probe > 2000
            {
                let values = &s.samples.last().unwrap().readings;
                r.rack(
                    -0.458,
                    format!(
                        "{:.2} s  {:.0} nm  {:.2} 周  I {:.3}",
                        (*t - a.0) as f64 * 1e-9,
                        s.params[0],
                        values[1].1,
                        values[0].1
                    ),
                    MINT,
                );
            }
        }
    } else {
        r.rack(-0.046, format!("正交预测 sin φ = {:+.3}", phi.sin()), MINT);
        r.rack(0.095, format!("每周期 {:.0} nm", p[1] * 0.5), WHITE);
    }
    let can_scan = g.sweep.get(&20).is_some_and(|s| {
        s.iter()
            .filter(|(_, r)| r.params[1..] == g.runs[&20].params[1..])
            .map(|v| v.0)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            > 1
    });
    if can_scan && g.probe < 2000 {
        super::tile(
            r.b,
            1.08,
            -0.36,
            1.08,
            "查看三路测量",
            Some(Panel::Probe(2000)),
            WHITE,
        );
    } else if g.probe < 2000 {
        r.rack(-0.361, "采两组点按操作时间对照", WHITE);
    }
}

fn film(r: &mut Rig, f: &Frame, p: &[f32], focus: bool) {
    let a = p[0] / 625. - 0.8;
    let slit = vec3(a, -0.00024 * p[0], 0.136);
    let l = vec3(-0.8, 0., 0.);
    let u = vec3(0.8, 0., 0.);
    let d = u - Y * 0.24;
    for side in [-1., 1.] {
        let at = Z * 0.134 * side;
        if side < 0. {
            r.face([l + at, d + at, u + at], 0x277791);
        } else {
            r.line(l + at, d + at, BLUE);
            r.line(l + at, u + at, PINK);
            for i in 0..=25 {
                let f = i as f32 / 25.;
                r.line(l.lerp(d, f) + at, l.lerp(u, f) + at, SLATE);
            }
        }
        r.block(at + vec3(0., -0.256, 0.), vec3(1.776, 0.044, 0.054), STEEL);
    }
    r.quad(
        [l + 0.134 * Z, u + 0.134 * Z, u - 0.134 * Z, l - 0.134 * Z],
        BLUE,
    );
    r.quad(
        [l - 0.134 * Z, u - 0.134 * Z, d - 0.134 * Z, l + 0.134 * Z],
        STEEL,
    );
    for x in [-0.84, 0.84] {
        r.block(vec3(x, -0.128, 0.), vec3(0.058, 0.298, 0.326), COPPER);
    }
    r.rod(vec3(a, -0.247, 0.17), vec3(a, 0.057, 0.17), 0.008, WHITE);
    r.handle(slit + Z * 0.068, 0, WHITE);
    r.dial(vec3(0.704, 0.438, 0.097), 2, p[2] / 300. * TAU, BLUE);
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == GOLD && !focus {
            continue;
        }
        if c == GOLD || (c == BLUE && a.z > 0.2) {
            r.line(a, b, c);
        } else if c != WHITE {
            let base = vec3(if c == PINK { -0.563 } else { -0.223 }, 0.409, 0.133);
            r.arrow(base, base + (b - a), 0.009, c);
            r.line(
                base - Y * 0.147,
                vec3(
                    if c == PINK { -0.563 } else { -0.223 },
                    if c == PINK { 0. } else { -0.08655 },
                    0.144,
                ),
                c,
            );
        }
    }
    for j in 0..=10 {
        let q = vec3(-0.8 + j as f32 * 0.16, -0.55, 0.34);
        r.line(q, q + Y * 0.027, WHITE);
    }
    r.line(vec3(a, -0.543, 0.339), vec3(a, -0.301, 0.339), WHITE);
    let selected = vec3((p[2] - 400.) / 187.5 - 0.8, 0.079, -0.29);
    if focus {
        r.line(selected, selected + Y * 0.25, WHITE);
    }
    r.label(
        vec3(0., 0.607, 0.143),
        1.52,
        "上表面相变 π  /  下表面往返 2nd",
        WHITE,
    );
    r.label(
        vec3(0., -0.601, 0.265),
        1.51,
        "单色反射率 · 膜厚 0–1000 nm",
        BLUE,
    );
    r.rack(
        0.232,
        if focus {
            "白光反射谱 400–700 nm"
        } else {
            "单色 · 上红下蓝相量"
        },
        GOLD,
    );
    r.rack(
        0.098,
        format!("暗纹间距 {:.1} nm", p[2] / (2. * p[1])),
        BLUE,
    );
}

fn grating(r: &mut Rig, f: &Frame, p: &[f32], focus: bool, g: &Gallery) {
    let hinge = vec3(0., -0.42, 0.);
    let dir = |t: f32| vec3(t.sin(), t.cos(), 0.);
    r.rod(hinge - 0.15 * Y, hinge, 0.068, STEEL);
    r.block(vec3(0., -0.48, 0.), vec3(0.414, 0.063, 0.157), SLATE);
    for j in 0..24 {
        let at = vec3(0.016 * (j as f32 - 11.5), -0.477, 0.083);
        r.line(
            at - Y * 0.027,
            at + Y * 0.027,
            if j as f32 >= p[0] { INK } else { GOLD },
        );
    }
    let plug = r.slide(
        g,
        0,
        vec3(0., -0.57, 0.225),
        vec3(0.467, -0.57, 0.225),
        GOLD,
    );
    r.block(plug - Z * 0.074, vec3(0.31, 0.074, 0.062), STEEL);
    for (x, c) in [(-0.123, PINK), (0.123, BLUE)] {
        let at = vec3(x + plug.x, -0.603, 0.124);
        r.rod(at - Y * 0.036, at + Y * 0.013, 0.041, c);
        r.rod(at, at + Y * 0.111, 0.009, c);
    }
    if g.mounted & 1 != 0 || g.fitting.is_some() {
        r.label(
            vec3(0., 0.1, 0.),
            1.8,
            "将双色源插回光栅下方 · 暂停测量",
            GOLD,
        );
        return;
    }
    if focus {
        for (wavelength, j, c) in [(600., 0, PINK), (400., 1, BLUE)] {
            let th = (wavelength / p[1] as f64).asin();
            let peak = model::lab::opt::grating_power(th, wavelength, p[1] as f64, p[0] as f64);
            r.rack(
                0.072 - j as f32 * 0.13,
                format!("{wavelength:.0} nm  {:.2}°  I={peak:.3}", th.to_degrees()),
                c,
            );
            r.arrow(
                hinge + dir(th as f32) * 0.573,
                hinge + dir(th as f32) * 0.667,
                0.007,
                c,
            );
        }
        r.rack(-0.343, "两色一级 · 精确峰位探针", WHITE);
    }
    let mut previous = hinge + dir(0.) * 0.72;
    for j in 1..=36 {
        let d = dir(j as f32 * PI / 72.);
        let next = hinge + d * 0.72;
        r.rod(previous, next, 0.013, STEEL);
        if j % 2 == 0 {
            r.line(next, next + d * 0.049, WHITE);
        }
        previous = next;
    }
    for &(a, b, c) in &f.lines {
        if c == MINT {
            continue;
        }
        let (a, b) = (point(a), point(b));
        if a.x <= -0.1 {
            r.arrow(
                vec3(
                    a.x,
                    a.y * 0.71 + if c == PINK { 0.194 } else { -0.099 },
                    0.023,
                ),
                vec3(
                    b.x,
                    b.y * 0.71 + if c == PINK { 0.194 } else { -0.099 },
                    0.023,
                ),
                0.004,
                c,
            );
        } else {
            r.line(a, b, c);
        }
    }
    for (lambda, n, col, z) in [(600., 2, PINK, -0.3), (400., 3, BLUE, 0.3)] {
        for order in 1..=n {
            let th = (order as f32 * lambda / p[1]).asin();
            let at = hinge + dir(th) * 0.898 + Z * z;
            r.ball(at, 0.018, col);
        }
    }
    let q = dir(p[2]);
    r.rod(hinge, hinge + q * 0.692, 0.011, MINT);
    r.tube(hinge + q * 0.49, hinge + q * 0.574, 0.048, 0.035, MINT);
    r.handle(hinge + q * 0.527 + Z * 0.105, 2, MINT);
    r.block(vec3(-0.457, -0.409, 0.), vec3(0.327, 0.071, 0.055), STEEL);
    r.handle(vec3(-0.62 + p[0] * 0.013, -0.409, 0.067), 0, GOLD);
    r.label(
        vec3(-0.526, -0.559, 0.158),
        0.68,
        format!("开放 {:.0} 缝", p[0]),
        GOLD,
    );
    r.label(
        vec3(-0.16, 0.620, 0.23),
        1.66,
        "红 600 nm 二级   /   蓝 400 nm 三级",
        WHITE,
    );
    r.rack(
        0.222,
        format!("重叠角 {:.2}°", (1200. / p[1]).asin().to_degrees()),
        WHITE,
    );
}

fn fourier(r: &mut Rig, f: &Frame, p: &[f32], focus: bool, time: f32, g: &Gallery) {
    rail(r, -0.4);
    for x in [-0.64_f32, -0.32, 0., 0.32, 0.64] {
        post(r, x, -0.4, -0.228);
        if x.abs() == 0.32 {
            let grip = r.slide(
                g,
                u8::from(x > 0.),
                vec3(x, 0.296, 0.285),
                vec3(x, 0.508, 0.285),
                BLUE,
            );
            let center = grip.y - 0.296;
            r.tube(
                vec3(x - 0.017, center, 0.),
                vec3(x + 0.017, center, 0.),
                0.25,
                0.228,
                STEEL,
            );
            for j in 0..=16 {
                let a = j as f32 * TAU / 16.;
                r.line(
                    vec3(x, center, 0.),
                    vec3(x, center + a.cos() * 0.22, a.sin() * 0.22),
                    SLATE,
                );
            }
        } else {
            sensor(r, vec3(x, 0., -0.062), 0.413, 0.605);
        }
    }
    if g.mounted & 3 != 0 || g.fitting.is_some_and(|(id, _)| id < 2) {
        r.label(
            vec3(0., -0.578, 0.133),
            1.524,
            "未共焦 · 将蓝环拉回光轴",
            GOLD,
        );
        return;
    }
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == WHITE {
            r.arrow(a, b, 0.006, WHITE);
        } else {
            let i = (b.y - a.y) / 0.6;
            r.block(
                vec3(a.x * 0.69 + 0.31 * a.x.signum() * 0.64, 0., 0.),
                vec3(0.00327, 0.573, 0.013),
                intensity(c, i),
            );
        }
    }
    let open = p[0] > 0.;
    let circular = g.mounted & 4 != 0;
    let slide = r.slide(
        g,
        2,
        vec3(-0.177, -0.318, 0.294),
        vec3(-0.177, 0., 0.294),
        PINK,
    );
    let center = vec3(0., slide.y, 0.116);
    let radius = 0.01 * p[1];
    r.tube(
        center - Z * 0.012,
        center + Z * 0.005,
        0.254,
        radius,
        COPPER,
    );
    r.rod(slide - Z * 0.016, center - X * 0.173, 0.011, STEEL);
    if g.fitting.is_some() {
        r.rack(-0.349, "移动圆孔中 · 到位后重新计算", GOLD);
        return;
    }
    for &(a, size, c) in &f.balls {
        let point = point(a);
        let spot = vec3(point.x, 0., 0.025);
        r.ball(spot, size as f32 * 0.688, c);
        if point.x != 0. {
            let blade = spot + Y * if open || circular { 0.20 } else { 0. } + Z * 0.059;
            r.block(blade, vec3(0.035, 0.136, 0.026), COPPER);
            r.rod(blade, vec3(spot.x, 0.313, 0.084), 0.007, STEEL);
        }
    }
    r.handle(
        vec3(p[1] * 0.02, if open || circular { 0.2 } else { 0. }, 0.152),
        0,
        GOLD,
    );
    if focus {
        let center = vec3(0., 0.455, 0.094);
        let amp = 0.25 * p[0];
        let theta = TAU * (time + p[1] * p[2]);
        r.arrow(
            center,
            center + amp * vec3(theta.cos(), theta.sin() * 0.4, 0.),
            0.009,
            GOLD,
        );
        r.rack(0.19, format!("正边带振幅 {amp:.2}"), GOLD);
        r.rack(0.05, format!("实部 {:+.3}", amp * theta.cos()), WHITE);
        r.rack(-0.075, format!("虚部 {:+.3}", amp * theta.sin()), WHITE);
    }
    let probe = 0.64 + (p[2] - 0.5) * 0.56 * 0.69;
    r.line(vec3(probe, -0.314, 0.024), vec3(probe, 0.312, 0.024), WHITE);
    r.handle(vec3(probe, -0.228, 0.102), 2, MINT);
    r.dial(vec3(-0.64, 0.45, 0.049), 1, p[1] * TAU / 12., BLUE);
    for (x, text, col) in [
        (-0.64, "物面", BLUE),
        (0., "频谱 · 拖挡片", GOLD),
        (0.64, "倒像", MINT),
    ] {
        r.label(vec3(x, 0.597, 0.119), 0.55, text, col);
    }
    r.label(
        vec3(0., -0.59, 0.207),
        1.694,
        if circular {
            "圆孔仅通直流 · 粉环下移取出"
        } else if open {
            "两边带通过 · 每米采样 128 点"
        } else {
            "仅直流 · 复振幅 0.5，强度 0.25"
        },
        WHITE,
    );
}

fn condition(angle: f64) -> Option<usize> {
    [0., std::f64::consts::FRAC_PI_3, std::f64::consts::FRAC_PI_2]
        .iter()
        .position(|a| (angle - a).abs() < 1e-8)
}

/// Keep the actual last prefix, not idealized counts evaluated at a new angle.
pub(super) fn remember(g: &mut Gallery) {
    if let Some(run) = g.runs.get(&48)
        && run.tick > 0
        && let Some(i) = condition(run.params[0])
    {
        g.histograms[i] = Some(run.clone());
    }
}

fn photons(r: &mut Rig, g: &Gallery, f: &Frame, p: &[f32]) {
    let active = &g.runs[&48];
    let count = g.cursor.unwrap_or(active.tick);
    let x = (p[2] - 199.5) * 0.0042;
    let marker = p[0];
    let plate = vec3(0., 0.289, -0.072);
    slit_plate(r, plate, p[4] * 0.0013, p[5] * 0.0013, false);
    for (sign, alpha, index, c) in [(-1., 0., 1, BLUE), (1., marker, 0, PINK)] {
        let at = vec3(0.72 * sign, 0.282, 0.014);
        r.dial(at, index, if index == 0 { alpha } else { p[1] }, c);
        r.label(
            at + vec3(0., 0.157, 0.),
            0.424,
            if index == 0 { "标记角" } else { "相位" },
            c,
        );
        let center = plate + vec3(sign * p[5] * 0.0013, 0., 0.097);
        let axis = vec3(alpha.cos(), alpha.sin(), 0.);
        r.tube(center - 0.017 * Z, center, 0.064, 0.051, c);
        r.rod(center - axis * 0.058, center + axis * 0.058, 0.008, c);
    }
    let angle = p[6] * 0.001 / p[4];
    let zero = 42. * angle / (1. - angle * angle).sqrt();
    if zero < 0.841 {
        for side in [-1., 1.] {
            let a = vec3(zero * side, 0.173, 0.049);
            r.arrow(a, a - Y * 0.071, 0.006, GOLD);
        }
    }
    r.rack(
        -0.317,
        format!("像素 {:.0}  / {:.1} mm", p[2], (p[2] - 199.5) * 0.2),
        WHITE,
    );
    r.rack(-0.443, format!("包络零点 ±{:.2} mm", zero / 0.021), GOLD);
    // Display the latest detector hit, never a path before detection.
    sensor(r, vec3(0., -0.061, -0.059), 1.724, 0.362);
    for &(a, b, c) in &f.lines {
        if c == MINT {
            let x = a[0] as f32 / 0.0045 * 0.0042;
            let height = ((b[1] - a[1]) / 0.75) as f32 * 0.284;
            r.block(
                vec3(x, -0.22 + height * 0.5, 0.012),
                vec3(0.00385, height, 0.024),
                MINT,
            );
        } else if c == GOLD && a[2] == -0.04 {
            let x = a[0] as f32 / 0.0045 * 0.0042;
            r.line(
                vec3(x, -0.22, 0.063),
                vec3(x, -0.22 + (b[1] - a[1]) as f32 * 0.32, 0.063),
                GOLD,
            );
        }
    }
    if p[3] > 0.5 {
        for (angle, color) in [
            (0., MINT),
            (std::f64::consts::PI / 3., GOLD),
            (std::f64::consts::FRAC_PI_2, PINK),
        ] {
            let at = |u: f64| {
                let level =
                    model::lab::qm::phase_signal(&active.params, angle, std::f64::consts::TAU * u)
                        as f32;
                vec3(-0.49 + 0.98 * u as f32, 0.368 + level * 0.187, 0.181)
            };
            for i in 0..96 {
                r.line(at(i as f64 / 96.), at((i + 1) as f64 / 96.), color);
            }
            r.ball(
                at(active.params[1] / std::f64::consts::TAU) + Z * 0.008,
                0.012,
                color,
            );
        }
        let x = -0.49 + p[1] * 0.98 / TAU;
        r.line(vec3(x, 0.348, 0.173), vec3(x, 0.564, 0.173), WHITE);
    }
    if let Some(last) = sample(f, "末次像素") {
        r.ball(
            vec3((last as f32 - 199.5) * 0.0042, 0.099, 0.083),
            0.018,
            WHITE,
        );
    }
    r.handle(vec3(x, -0.203, 0.102), 2, MINT);
    r.line(vec3(x, -0.212, 0.106), vec3(x, 0.103, 0.106), WHITE);
    r.label(
        vec3(0., 0.615, 0.227),
        1.65,
        if p[3] > 0. {
            "像素模型 0–2π · 青0° 金60° 粉90°"
        } else {
            "逐次制备 · 单次不能判定通过哪条缝"
        },
        WHITE,
    );
    for (j, angle) in ["0°", "60°", "90°"].into_iter().enumerate() {
        let at = vec3((j as f32 - 1.) * 0.600, -0.498, 0.052);
        sensor(r, at, 0.521, 0.164);
        let snapshot;
        let run = g.histograms[j]
            .as_ref()
            .filter(|h| h.params[4..] == active.params[4..] && h.seed == active.seed);
        let live = condition(active.params[0]) == Some(j) && (count > 0 || g.cursor.is_some());
        let (prefix, n) = if live {
            (Some(f), count)
        } else if let Some(prior) = run {
            let same_tick = if g.cursor.is_some() {
                prior.tick.min(count)
            } else {
                prior.tick
            };
            snapshot = prior.frame(same_tick).ok();
            (snapshot.as_ref(), same_tick)
        } else {
            (None, 0)
        };
        let caption = if n == 0 {
            format!("{angle} 待制备")
        } else {
            let phase = if live {
                active.params[1]
            } else {
                run.unwrap().params[1]
            };
            format!("{angle}  {n} 次  φ{:.0}°", phase.to_degrees())
        };
        r.label(
            at + Y * 0.156 + Z * 0.067,
            0.561,
            caption,
            if n == 0 { WHITE } else { MINT },
        );
        if let Some(group) = prefix {
            for &(a, b, c) in &group.lines {
                if c != MINT {
                    continue;
                }
                let foot = at + vec3(a[0] as f32 * 0.279, -0.072, 0.052);
                r.line(foot, foot + Y * ((b[1] - a[1]) as f32 * 0.184), MINT);
            }
        }
    }
}
