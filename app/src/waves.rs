//! Wave benches. Probe traces are the solver's actual sample polylines.
//! Handle offsets point to fixtures, not to an alternate simulation.
use super::{Gallery, rig::Rig};
use glam::{Quat, Vec3, vec3};
use model::lab::{BLUE, Frame, GOLD, MINT, PINK, WHITE};
use protocol::{Board, Panel};
use std::f32::consts::{PI, TAU};

const STEEL: u32 = 0x638da5;
const DARK: u32 = 0x233d51;
const BRASS: u32 = 0xd6974b;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    if !(8..16).contains(&g.index) {
        return false;
    }
    let recipe = &g.runs[&g.index];
    let t = recipe.clock.0 * g.cursor.unwrap_or(recipe.tick) as f64 / recipe.clock.1 as f64;
    let p = recipe.params.iter().map(|&x| x as f32).collect::<Vec<_>>();
    let f = &g.frame;
    let mut r = Rig::new(b, g.spin);
    let first = (r.b.lines.len(), r.b.tiles.len());
    match g.index {
        8 => {
            water(&mut r, f, &p, g.probe == 1);
            super::tile(
                r.b,
                1.08,
                -0.149,
                1.08,
                if g.probe == 1 {
                    "收起测量图"
                } else {
                    "两周期实测地图"
                },
                Some(Panel::Probe(u16::from(g.probe != 1))),
                GOLD,
            );
            if g.probe == 1 {
                let mut nodes = 0;
                let mid = 1.1 * (p[1] + p[2]);
                let mut max = 0_f64;
                for (z, y, ratio) in model::lab::wav::bisector(&recipe.params, t) {
                    let at = Quat::from_rotation_x(0.51)
                        * vec3(mid, 0.07 * y as f32, z as f32 * 1.6 - 0.43);
                    let node = ratio < 0.01;
                    nodes += usize::from(node);
                    max = max.max(y);
                    r.b.beads.push((
                        r.map(at) + Vec3::Z * 0.018,
                        0.009,
                        if node { MINT } else { GOLD },
                    ));
                }
                r.rack(-0.283, format!("节点 {nodes}/21 · 峰值 {max:.3} mm"), MINT);
                let map = model::lab::wav::level_map(&recipe.params, t);
                let pixel =
                    |x: f32, z: f32| vec3(-0.529 + 0.79 * x, -0.397 - (z - 0.30) * 0.455, 0.548);
                for (j, row) in map.iter().enumerate() {
                    for (i, &height) in row.iter().enumerate() {
                        let c = pixel((i as f32 - 15.) * 0.02, (j + 5) as f32 * 0.02);
                        let a = Vec3::X * 0.00796;
                        let v = Vec3::Y * 0.00460;
                        let scale = (height / 4.).clamp(0., 1.);
                        let rgb = u32::from_be_bytes([
                            0,
                            (10. + 245. * scale) as u8,
                            (25. + 197. * scale.sqrt()) as u8,
                            (55. + 104. * (1. - scale)) as u8,
                        ]);
                        for tri in [
                            [c - a - v, c + a - v, c + a + v],
                            [c - a - v, c + a + v, c - a + v],
                        ] {
                            r.b.faces.push((tri.map(|a| r.map(a)), rgb));
                        }
                    }
                }
                let here = pixel(p[3], p[4]) + Vec3::Z * 0.009;
                for u in [Vec3::X, Vec3::Y] {
                    r.line(here - u * 0.026, here + u * 0.026, WHITE);
                }
                r.rack(-0.404, "格距 2 cm · 暗至亮 0–4 mm", WHITE);
            }
        }
        9 => pulse(&mut r, f, &p, t as f32),
        10 => string(&mut r, f, &p),
        11 => pipe(&mut r, f, &p),
        12 => doppler(&mut r, f, &p, t, g.probe, &recipe.params),
        13 => beats(&mut r, f, &p),
        14 => packet(&mut r, f, &p, t as f32, g),
        15 => array(&mut r, f, &p, t as f32, g),
        _ => unreachable!(),
    }
    if g.palette {
        let recolor = |c| match c {
            MINT => 0xffff77,
            PINK => 0xc0aaff,
            _ => c,
        };
        for (_, _, c) in &mut r.b.lines[first.0..] {
            *c = recolor(*c);
        }
        for tile in &mut r.b.tiles[first.1..] {
            tile.color = recolor(tile.color);
        }
    }
    true
}

fn v(x: [f64; 3]) -> Vec3 {
    Vec3::from_array(x.map(|a| a as f32))
}

fn ticks(r: &mut Rig, a: Vec3, b: Vec3, n: usize) {
    r.line(a, b, STEEL);
    for j in 0..=n {
        let p = a.lerp(b, j as f32 / n as f32);
        r.line(
            p,
            p + Vec3::Y * if j % 5 == 0 { 0.044 } else { 0.018 },
            WHITE,
        );
    }
}

fn dial(r: &mut Rig, at: Vec3, angle: f32, size: f32, color: u32, j: usize) {
    r.rod(at - Vec3::Z * 0.046, at, size, DARK);
    r.tube(at, at + Vec3::Z * 0.018, size, size - 0.012, BRASS);
    let o = at + Vec3::Z * 0.024;
    let d = |t: f32| vec3(t.cos(), t.sin(), 0.);
    for i in 0..24 {
        let v = d(i as f32 * TAU / 24.) * size;
        r.line(o + 0.8 * v, o + 0.94 * v, WHITE);
    }
    r.arrow(o, o + d(angle) * size * 0.86, 0.008, color);
    r.handle(o + Vec3::Z * 0.026, j, color);
}

fn water(r: &mut Rig, f: &Frame, p: &[f32], map: bool) {
    // Keep the 0.51 rad water-plane rotation shared with field.wgsl.
    let q = Quat::from_rotation_x(0.51);
    let at = |x, y, z| q * vec3(x, y, z);
    for &(a, b, c) in &f.lines {
        let (a, b) = (v(a), v(b));
        if a.z > 0.5 {
            let graph = |u: Vec3| {
                vec3(
                    if map { u.x * 0.65 + 0.27 } else { u.x },
                    -0.402 + (u.y + 0.44) * 0.54,
                    0.535,
                )
            };
            r.line(graph(a), graph(b), c);
        } else if a.z < -0.42 && a.y > 0.29 && b.y > 0.29 {
            if c != WHITE {
                let phasor = |v: Vec3| {
                    vec3(
                        0.342 + (v.x - p[2] * 2.2) * 1.45,
                        0.516 + (v.y - 0.36) * 1.45,
                        0.361,
                    )
                };
                r.arrow(phasor(a), phasor(b), 0.008, c);
            }
        } else {
            r.line(q * a, q * b, c);
        }
    }
    let base = if p[5] == 1. { -0.41 } else { -0.264 };
    r.oriented(
        at(0., base, 0.015),
        0.88 * Vec3::X,
        at(0., 0.018, 0.),
        at(0., 0., 0.476),
        0x11364c,
    );
    for x in [-0.86, 0.86] {
        r.oriented(
            at(x, base * 0.5, 0.015),
            0.018 * Vec3::X,
            at(0., -base * 0.5, 0.),
            at(0., 0., 0.476),
            STEEL,
        );
        r.rod(at(x, 0., -0.46), at(x, 0., 0.49), 0.016, WHITE);
    }
    r.rod(at(-0.88, 0., -0.43), at(0.88, 0., -0.43), 0.019, STEEL);
    for (j, col) in [(1, BLUE), (2, PINK)] {
        let x = p[j] * 2.2;
        let foot = at(x, 0., -0.43);
        r.rod(foot, at(x, 0.18, -0.43), 0.023, WHITE);
        r.rod(at(x, 0.09, -0.43), at(x, 0.175, -0.43), 0.071, col);
        r.tube(foot, foot + Vec3::Z * 0.061, 0.063, 0.039, BRASS);
        r.rod(foot, foot + Vec3::Z * 0.163, 0.012, BRASS);
        r.handle(foot + Vec3::Z * 0.196, j, col);
    }
    let mid = 1.1 * (p[1] + p[2]);
    for j in 0..14 {
        let z = 0.062 * j as f32 - 0.43;
        r.line(at(mid, 0., z), at(mid, 0., z + 0.032), WHITE);
    }
    let pin = q * v(f.handles[2].0);
    let cross = vec3(pin.x, 0.426, 0.22);
    r.rod(
        vec3(-0.52, 0.426, 0.22),
        vec3(0.52, 0.426, 0.22),
        0.013,
        STEEL,
    );
    r.rod(cross, pin, 0.012, GOLD);
    r.ball(pin, 0.027, WHITE);
    r.block(cross, vec3(0.11, 0.085, 0.065), BRASS);
    r.handle(cross + 0.056 * Vec3::Z, 3, GOLD);
    let longitudinal = at(-0.86, 0., p[4] * 1.6 - 0.43);
    r.rod(longitudinal, pin, 0.006, STEEL);
    r.handle(longitudinal + Vec3::Z * 0.09, 4, WHITE);
    let lever = vec3(0.84, 0.10 * p[5] - 0.095, 0.474);
    r.block(vec3(0.84, 0., 0.386), vec3(0.07, 0.35, 0.09), DARK);
    r.block(lever, vec3(0.095, 0.075, 0.09), MINT);
    r.handle(lever + 0.06 * Vec3::Z, 5, MINT);
    r.label(vec3(0.84, -0.232, 0.502), 0.24, "分层", MINT);
    dial(r, vec3(0.68, 0.40, 0.40), p[0], 0.116, PINK, 0);
    r.label(vec3(0.68, 0.58, 0.40), 0.3, "相位", PINK);
    r.label(
        vec3(-0.33, 0.58, 0.215),
        1.09,
        if (pin.x - mid).abs() < 0.001 {
            "探针在中垂线 · 转右侧相位环"
        } else {
            "左右移动探针找中垂线"
        },
        GOLD,
    );
    r.block(vec3(0., -0.395, 0.50), vec3(1.64, 0.238, 0.04), 0x122431);
    ticks(r, vec3(-0.75, -0.501, 0.528), vec3(0.75, -0.501, 0.528), 20);
    r.line(vec3(-0.75, -0.402, 0.528), vec3(0.75, -0.402, 0.528), STEEL);
    // The projected surface can reach local z=0.56 in separated mode.
    r.block(
        vec3(-0.021, -0.245, 0.577),
        vec3(1.46, 0.094, 0.008),
        0x122431,
    );
    r.label(
        vec3(-0.021, -0.245, 0.587),
        1.42,
        if map {
            "实测振幅  /  左右与合成水位 ±4 mm"
        } else {
            "两周期水位 ±4 mm   左源 · 右源 · 合成"
        },
        WHITE,
    );
    r.line(vec3(0.75, -0.492, 0.545), vec3(0.75, -0.312, 0.545), GOLD);
    r.ball(
        vec3(0.75, -0.402 + f.readings[3].1 as f32 * 0.042 * 0.54, 0.553),
        0.012,
        WHITE,
    );
}

fn pulse(r: &mut Rig, f: &Frame, p: &[f32], t: f32) {
    let free = p[0] > 0.;
    let endpoint = f.readings[2].1 as f32 * 0.166;
    let end = vec3(0.8, endpoint, 0.19);
    for &(a, b, c) in &f.lines {
        let map = |a| {
            let u = v(a);
            match c {
                MINT => vec3(u.x, u.y * 0.166 / 0.22, 0.19),
                BLUE => vec3(u.x, 0.413 + u.y * 0.42, 0.14),
                _ => vec3(u.x, -0.34 + u.y * 0.32, 0.14),
            }
        };
        if c == MINT {
            r.rod(map(a), map(b), 0.013, c);
        } else if c != WHITE {
            r.line(map(a), map(b), c);
        }
    }
    for y in [0.413, -0.34] {
        r.line(vec3(-0.8, y, 0.128), vec3(0.8, y, 0.128), STEEL);
    }
    r.rack(0.32, "上层入射 → · 下层反射 ←", WHITE);
    r.rack(0.177, format!("端斜率 {:.3} mm/m", f.readings[3].1), MINT);
    r.rack(0.042, format!("往返时差 {:.3} s", f.readings[4].1), WHITE);
    r.rack(-0.091, "底图波峰折返 0–1 m / 0–2 s", WHITE);
    if let Some((a, _, _)) = f.lines.iter().find(|line| line.2 == MINT) {
        let pin = vec3(-0.8, a[1] as f32 * 0.166 / 0.22, 0.19);
        r.rod(vec3(-0.8, -0.17, 0.19), pin, 0.021, BRASS);
        r.ball(pin, 0.026, GOLD);
    }
    let post = vec3(0.8, -0.215, 0.19);
    r.block(vec3(0., -0.228, 0.14), vec3(1.8, 0.038, 0.092), DARK);
    r.rod(post, vec3(0.8, 0.51, 0.19), 0.022, STEEL);
    if free {
        r.tube(
            end - Vec3::Y * 0.032,
            end + Vec3::Y * 0.032,
            0.068,
            0.032,
            GOLD,
        );
    } else {
        for s in [-1., 1.] {
            r.block(end + Vec3::Y * s * 0.033, vec3(0.142, 0.056, 0.09), BRASS);
        }
    }
    if free {
        r.line(
            end + vec3(-0.142, 0., 0.081),
            end + vec3(0.079, 0., 0.081),
            WHITE,
        );
    }
    r.handle(end + vec3(0.079, -0.055, 0.11), 0, GOLD);
    let x = 1.6 * p[1] - 0.8;
    let y = (f.readings[0].1 + f.readings[1].1) as f32 * 0.166;
    r.block(vec3(-0.821, -0.075, 0.19), vec3(0.095, 0.29, 0.111), STEEL);
    r.rod(vec3(x, -0.19, 0.252), vec3(x, y, 0.252), 0.008, WHITE);
    r.handle(vec3(x, -0.163, 0.29), 1, WHITE);
    ticks(r, vec3(-0.8, -0.253, 0.19), vec3(0.8, -0.253, 0.19), 20);
    // Reflection diagram. The outgoing and returning crests meet at x=1 m, t=1 s.
    let crest = |t: f32| vec3(-0.8 + 1.6 * (1. - (t - 1.).abs()), -0.604 + 0.061 * t, 0.16);
    r.line(crest(0.), crest(1.), BLUE);
    r.line(crest(1.), crest(2.), PINK);
    r.ball(crest(t), 0.019, WHITE);
    r.label(
        vec3(0., 0.61, 0.),
        1.6,
        if free {
            "轻环 · 自由端斜率为零 · 拖环换夹"
        } else {
            "固定夹 · 位移为零 · 拖夹换轻环"
        },
        GOLD,
    );
}

fn string(r: &mut Rig, f: &Frame, p: &[f32]) {
    let half = p[3] * 0.45;
    for &(a, b, c) in &f.lines {
        if c == MINT {
            r.rod(v(a), v(b), 0.011, MINT);
        } else if c == GOLD {
            let lift = |a: Vec3| {
                vec3(
                    a.x,
                    a.y * 0.26 + if a.z < 0. { -0.494 } else { 0.444 },
                    0.059,
                )
            };
            r.line(lift(v(a)), lift(v(b)), if a[2] < 0. { PINK } else { GOLD });
        } else {
            r.line(v(a), v(b), c);
        }
    }
    for &(a, _, c) in &f.balls {
        r.ball(v(a), 0.021, c);
    }
    for x in [-half, half] {
        r.block(vec3(x, -0.197, -0.04), vec3(0.043, 0.407, 0.081), STEEL);
        r.block(vec3(x, -0.404, 0.), vec3(0.10, 0.062, 0.18), BRASS);
    }
    r.rod(vec3(-0.9, -0.40, 0.), vec3(0.9, -0.40, 0.), 0.015, WHITE);
    dial(r, vec3(-half, 0., 0.045), TAU * p[0] / 9., 0.088, GOLD, 0);
    r.rod(vec3(half, 0., -0.05), vec3(half, 0., 0.04), 0.055, BRASS);
    r.handle(vec3(half, 0., 0.09), 3, GOLD);
    let x = half * (2. * p[2] - 1.);
    let collar = vec3(x, 0., 0.07);
    r.handle(collar, 2, MINT);
    ticks(r, vec3(-half, -0.37, 0.13), vec3(half, -0.37, 0.13), 30);
    r.label(
        vec3(-0.27, 0.61, 0.15),
        1.25,
        format!("左张力 · 右弦长 · 第 {:.0} 模态", p[1]),
        WHITE,
    );
    for j in 1..=5 {
        let pos = vec3(0.31 + 0.124 * j as f32, 0.58, 0.13);
        r.block(
            pos,
            vec3(0.039, 0.088, 0.047),
            if j == p[1] as i32 { GOLD } else { STEEL },
        );
        if j == p[1] as i32 {
            r.handle(pos + 0.04 * Vec3::Z, 1, GOLD);
        }
    }
    r.label(
        vec3(0., -0.595, 0.083),
        1.74,
        "上层向左 ←    下层向右 →",
        WHITE,
    );
    r.rack(
        0.067,
        if f.readings[1].1 < 1e-6 {
            "节点 · 整周期包络为零"
        } else {
            "移环找节点 · 单帧过零不足"
        },
        MINT,
    );
    let base = f.readings[0].1 as f32;
    let start = vec3(0.571, -0.217, 0.135);
    let pitch = 0.799 / 6.;
    r.b.lines.push((start, start + Vec3::X * 0.799, WHITE));
    for k in 0..=6 {
        let q = start + Vec3::X * (k as f32 * pitch);
        r.b.lines.push((q, q - Vec3::Y * 0.022, WHITE));
    }
    for k in 1..=3 {
        let q = start + Vec3::X * (base * k as f32 * pitch);
        r.b.lines.push((q, q + Vec3::Y * 0.131, GOLD));
    }
    r.rack(-0.312, "共振峰 0–6 Hz · 每格 1 Hz", GOLD);
    r.rack(
        -0.43,
        format!("{base:.3} / {:.3} / {:.3} Hz", 2. * base, 3. * base),
        WHITE,
    );
}

fn pipe(r: &mut Rig, f: &Frame, p: &[f32]) {
    let half = 0.43 * p[2];
    for &(a, b, c) in &f.lines {
        if matches!(c, MINT | GOLD) {
            let scope = |u: Vec3| {
                vec3(
                    u.x,
                    -0.41 + if c == MINT { 0.063 } else { -0.063 } + (u.y + 0.42) * 0.43,
                    0.312,
                )
            };
            if c == MINT || (a[0] * 64.).round() as i32 % 3 != 0 {
                r.line(scope(v(a)), scope(v(b)), c);
            }
        } else {
            r.line(v(a), v(b), c);
        }
    }
    for &(a, _, _) in &f.balls {
        let x = v(a);
        r.rod(x, x + Vec3::X * 0.006, 0.042, WHITE);
    }
    for side in [-half, half] {
        let o = vec3(side, 0., 0.);
        r.tube(
            o - Vec3::X * 0.017,
            o + Vec3::X * 0.017,
            0.265,
            0.242,
            STEEL,
        );
        r.block(vec3(side, -0.246, 0.), vec3(0.1, 0.086, 0.205), DARK);
    }
    for a in [1, 2, 4, 5] {
        let (s, c) = (a as f32 * TAU / 6.).sin_cos();
        let rim = vec3(0., 0.25 * s, 0.25 * c);
        r.rod(rim - Vec3::X * half, rim + Vec3::X * half, 0.006, STEEL);
    }
    if p[0] == 1. {
        r.rod(
            vec3(-half - 0.04, 0., 0.),
            vec3(-half, 0., 0.),
            0.238,
            BRASS,
        );
    }
    r.handle(vec3(-half, -0.08, 0.294), 0, GOLD);
    r.handle(vec3(half, -0.08, 0.294), 2, MINT);
    let at = (2. * p[1] - 1.) * half;
    r.rod(vec3(at, 0., 0.), vec3(at, 0.39, 0.), 0.013, WHITE);
    r.rod(vec3(at, 0.32, 0.), vec3(at, 0.43, 0.), 0.044, GOLD);
    r.handle(vec3(at, 0.38, 0.088), 1, GOLD);
    ticks(r, vec3(-half, 0.283, 0.26), vec3(half, 0.283, 0.26), 20);
    r.block(vec3(0., -0.42, 0.27), vec3(1.59, 0.28, 0.06), DARK);
    r.label(
        vec3(0., 0.57, 0.09),
        1.63,
        if p[0] == 1. {
            "闭端 · 位移节点  /  右侧调管长"
        } else {
            "拖左端盖封管  /  右侧调管长"
        },
        WHITE,
    );
    let freq = f.readings[0].1;
    let span = 1e6 / (1.2 * 340. * std::f64::consts::TAU * freq);
    r.label(vec3(-0.376, -0.589, 0.285), 0.736, "上实线 ±1 Pa", MINT);
    r.label(
        vec3(0.376, -0.589, 0.285),
        0.736,
        format!("下虚线 ±{span:.2} μm"),
        GOLD,
    );
    for j in 0..=8 {
        let a = vec3(-0.75 + 0.1875 * j as f32, -0.538, 0.315);
        r.line(a, a + Vec3::Y * 0.022, WHITE);
    }
    r.rack(0.217, format!("双轨两周期 {:.2} ms", 2000. / freq), WHITE);
    r.rack(0.085, format!("每格 {:.3} ms", 250. / freq), WHITE);
}

fn doppler(r: &mut Rig, f: &Frame, p: &[f32], time: f64, probe: u16, params: &[f64]) {
    use model::lab::wav::{acoustic_position, arrival};
    let t = time as f32;
    let reversed = p[2] > 0. && time >= 2. / params[1];
    let source = v(f.balls[2].0);
    for z in [-0.09, 0.09] {
        r.rod(vec3(-0.88, -0.239, z), vec3(0.88, -0.239, z), 0.016, STEEL);
    }
    ticks(r, vec3(-0.84, -0.303, 0.21), vec3(0.84, -0.303, 0.21), 28);
    for (side, j) in [(1., 0), (-1., 1)] {
        let detector = v(f.balls[j].0);
        r.handle(detector + vec3(0., -0.085, 0.139), 4 - j, PINK);
        r.block(detector - Vec3::Y * 0.12, vec3(0.058, 0.257, 0.09), STEEL);
        r.rod(detector, detector + Vec3::X * 0.045 * side, 0.09, BRASS);
        r.rod(detector - Vec3::X * 0.012 * side, detector, 0.075, PINK);
        let mut stamps = Vec::new();
        let start = vec3(0.49 * side - 0.372, -0.486, 0.12);
        let scale = 0.74 / 0.2;
        r.line(start, start + Vec3::X * 0.74, STEEL);
        for n in 0..=(t * p[1]) as usize {
            let x = arrival(params, n as f64, side as f64);
            if x <= time {
                stamps.push(x);
                let center = start + Vec3::X * (scale * x as f32);
                r.rod(
                    center,
                    center + Vec3::Y * 0.086,
                    0.008,
                    if n >= 3 && reversed { GOLD } else { PINK },
                );
            }
        }
        let cursor = start + Vec3::X * (scale * t);
        r.line(cursor - 0.018 * Vec3::Y, cursor + Vec3::Y * 0.12, WHITE);
        let hz = match stamps.as_slice() {
            [.., a, b] => format!("{:.1} Hz", (b - a).recip()),
            _ => "待两次到达".into(),
        };
        r.label(
            start + vec3(0.37, -0.086, 0.),
            0.86,
            format!("{}  {hz}", if side < 0. { "左" } else { "右" }),
            PINK,
        );
    }
    // Each arc shares its own centre with a fixed emission pin, never with
    // the moving source. The half-plane section removes the second latitude.
    for &(a, b, c) in &f.lines {
        if a[1].min(b[1]) >= 0. && (probe == 0 || a[2] == 0. && b[2] == 0.) {
            r.line(v(a), v(b), c);
        }
    }
    let turns = (p[1] * t).floor() as i32;
    for i in 0..=turns {
        let x = 0.03 * acoustic_position(params, i as f64 / params[1]) as f32;
        let marker = vec3(x, -0.156, 0.206);
        r.line(marker, marker + Vec3::Y * 0.098, WHITE);
        r.b.beads.push((r.map(marker), 0.012, WHITE));
    }
    if turns >= 1 {
        for side in [-1., 1.] {
            let edge = |j: i32| {
                let emit = j as f32 / p[1];
                vec3(
                    0.03 * (acoustic_position(params, j as f64 / params[1]) as f32
                        + side * 340. * (t - emit)),
                    0.204,
                    0.198,
                )
            };
            let a = edge(turns - 1);
            let b = edge(turns);
            if a.x.abs().max(b.x.abs()) < 0.92 {
                r.line(a, b, MINT);
                for e in [a, b] {
                    r.line(e - Vec3::Y * 0.019, e + Vec3::Y * 0.019, MINT);
                }
            }
        }
    }
    r.rack(
        -0.024,
        format!(
            "首段左距 {:.2} m · 右 {:.2} m",
            f.readings[8].1, f.readings[5].1
        ),
        MINT,
    );
    r.rack(
        -0.169,
        if reversed {
            "金线 · 折返后到达"
        } else {
            "白针为各次发射位置"
        },
        WHITE,
    );
    super::tile(
        r.b,
        1.08,
        -0.314,
        1.08,
        if probe == 0 {
            "冻结波前剖面"
        } else {
            "展开波前"
        },
        Some(Panel::Probe(u16::from(probe == 0))),
        GOLD,
    );
    r.block(source - Vec3::Y * 0.187, vec3(0.195, 0.064, 0.243), GOLD);
    r.block(source - Vec3::Y * 0.09, vec3(0.155, 0.143, 0.155), DARK);
    r.rod(
        source - Vec3::X * 0.097,
        source + Vec3::X * 0.097,
        0.091,
        STEEL,
    );
    for x in [-1., 1.] {
        r.tube(
            source + Vec3::X * 0.065 * x,
            source + Vec3::X * 0.095 * x,
            0.098,
            0.069,
            GOLD,
        );
    }
    r.arrow(
        source + Vec3::Y * 0.16,
        source + vec3(p[0] * if reversed { -0.002 } else { 0.002 }, 0.16, 0.),
        0.012,
        GOLD,
    );
    r.handle(source + Vec3::Z * 0.16, 0, GOLD);
    dial(
        r,
        vec3(-0.745, 0.395, 0.145),
        TAU * p[1] / 100.,
        0.105,
        BLUE,
        1,
    );
    r.label(
        vec3(0., 0.587, 0.15),
        1.69,
        "拖声源改速度 · 波前留在发射中心",
        WHITE,
    );
    r.label(
        vec3(0., -0.345, 0.195),
        1.55,
        format!("−{} m    /    到达时间 0–0.2 s    /   +{} m", p[3], p[4]),
        WHITE,
    );
}

fn beats(r: &mut Rig, f: &Frame, p: &[f32]) {
    let signal = vec3(0., -0.061, 0.007);
    r.block(signal, vec3(1.86, 0.685, 0.071), DARK);
    for i in 0..=10 {
        let x = (i as f32 - 5.) * 0.164;
        r.line(vec3(x, -0.35, 0.05), vec3(x, 0.225, 0.05), STEEL);
    }
    let rotor = vec3(0., 0.473, 0.);
    r.tube(rotor - Vec3::Z * 0.035, rotor, 0.157, 0.147, STEEL);
    let mut arrows = [Vec3::ZERO; 2];
    for &(a, b, c) in &f.lines {
        if a[1] == 0.44 {
            let vec = v(b) - v(a);
            arrows[usize::from(c == PINK)] = vec;
            r.arrow(rotor, rotor + vec, 0.01, c);
        } else if a[1] == -0.55 {
            let y = if p[0] == 0. {
                f.readings[0].1 as f32
            } else {
                1.
            };
            if y > 1e-5 {
                r.rod(v(a), v(a) + Vec3::Y * (0.092 * y), 0.012, c);
            }
        } else {
            let trace = |u| {
                let a = v(u);
                let y = match c {
                    BLUE => 0.162 + a.y * 0.408,
                    PINK => 0.025 + a.y * 0.408,
                    WHITE => -0.058 + 0.875 * a.y,
                    _ => -0.195 + a.y * 0.484,
                };
                vec3(a.x * 0.82 / 0.88, y, 0.059)
            };
            r.line(trace(a), trace(b), c);
        }
    }
    for (side, j, c) in [(-1., 2, BLUE), (1., 0, PINK)] {
        let at = vec3(0.61 * side, 0.454, 0.);
        r.block(at - Vec3::Z * 0.068, vec3(0.414, 0.285, 0.123), STEEL);
        dial(
            r,
            at,
            TAU * p[j] / if j == 0 { 6. } else { 20. },
            0.104,
            c,
            j,
        );
        let cable = at - Vec3::X * 0.188 * side - 0.023 * Vec3::Z;
        r.rod(
            cable,
            rotor + Vec3::X * 0.151 * side - 0.023 * Vec3::Z,
            0.012,
            c,
        );
        r.ball(cable, 0.024, c);
        r.label(
            at - Vec3::Y * 0.148 + Vec3::Z * 0.089,
            0.65,
            format!("{:.1} Hz", p[2] + if j == 0 { p[0] } else { 0. }),
            c,
        );
    }
    r.arrow(
        rotor,
        rotor + 0.5 * (arrows[0] + arrows[1]) + Vec3::Z * 0.016,
        0.007,
        MINT,
    );
    r.handle(rotor + Vec3::Z * 0.068, 1, GOLD);
    ticks(r, vec3(-0.75, -0.55, 0.278), vec3(0.738, -0.55, 0.278), 24);
    r.label(
        vec3(0., -0.61, 0.26),
        1.64,
        "声压谱 0–24 Hz · 包络不是新频率",
        WHITE,
    );
    r.label(
        vec3(0., -0.379, 0.073),
        1.45,
        "五秒包络  /  每格 0.5 s",
        GOLD,
    );
    r.rack(0.211, "中心为公共传感器", GOLD);
    r.rack(0.073, "上、 中分别为两个输入", WHITE);
    r.rack(-0.066, "下为合成与包络 ±2 Pa", MINT);
    r.rack(
        -0.207,
        if p[0] == 0. {
            "同频 · 包络恒定".to_owned()
        } else {
            format!("强峰间距 {:.3} s", 1. / p[0])
        },
        GOLD,
    );
}

fn packet(r: &mut Rig, f: &Frame, p: &[f32], t: f32, g: &Gallery) {
    let probe = g.probe;
    let mag = 0.103;
    let front = 0.122;
    let x_axis = |m: f32| -0.416 + mag * m;
    for z in [-front, front] {
        r.rod(vec3(-0.91, -0.32, z), vec3(0.91, -0.32, z), 0.015, STEEL);
    }
    r.block(vec3(0., -0.328, 0.), vec3(1.86, 0.032, 0.367), DARK);
    for side in [-1., 1.] {
        r.block(vec3(0.912 * side, 0., 0.), vec3(0.026, 0.663, 0.38), STEEL);
    }
    for &(a, b, c) in &f.lines {
        let local = |v: Vec3| vec3(x_axis(v.x / 0.0225), v.y * 0.78, v.z);
        let (a, b) = (local(v(a)), local(v(b)));
        if a.x.abs().max(b.x.abs()) > 0.898 || a.y < -0.32 {
            continue;
        }
        if c == MINT {
            let d = Vec3::Z * front;
            r.quad([a + d, b + d, b - d, a - d], 0x1780a8);
            r.line(a + d, b + d, c);
        } else if a.y > -0.4 {
            r.line(a + 0.14 * Vec3::Z, b + 0.14 * Vec3::Z, c);
        }
    }
    let distance = if probe == 1 { 3. } else { 4. };
    let gate = x_axis(distance);
    let diagram = vec3(-0.49, -0.543, 0.22);
    for j in -4..=12 {
        let point = vec3(x_axis(j as f32), -0.297, 0.15);
        r.line(
            point,
            point + Vec3::Y * if j % 4 == 0 { 0.066 } else { 0.035 },
            WHITE,
        );
        if j % 4 == 0 {
            r.label(point + Vec3::Y * 0.106, 0.12, j.to_string(), WHITE);
        }
    }
    for j in 0..10 {
        let at = vec3(gate, -0.304 + j as f32 * 0.076, 0.18);
        r.line(at, at + Vec3::Y * 0.039, WHITE);
    }
    r.line(diagram, diagram + Vec3::X * 0.958, WHITE);
    r.line(diagram, diagram + Vec3::Y * 0.185, WHITE);
    for (j, col) in [(0, GOLD), (1, PINK)] {
        let distance_m = f.readings[j].1 as f32;
        let x = x_axis(distance_m);
        let y = 0.326 + j as f32 * 0.082;
        let tag = vec3(x, y, 0.18);
        let installed = tag + vec3(if j == 0 { -0.101 } else { 0.101 }, 0., 0.105);
        let dock = vec3(-0.057 + j as f32 * 0.354, 0.375, 0.285);
        let knob = r.slide(g, j as u8, dock, installed, col);
        r.block(knob - Vec3::Z * 0.026, vec3(0.066, 0.052, 0.019), col);
        if g.mounted & (1 << j) != 0 {
            r.line(knob, tag, col);
            r.ball(tag, 0.018, col);
            r.line(vec3(x, 0.249, 0.18), tag, col);
        } else {
            r.line(tag - Vec3::X * 0.018, tag + Vec3::X * 0.018, col);
        }
        r.line(
            diagram,
            diagram + vec3(distance_m * 0.079, t * 0.030, 0.),
            col,
        );
        let time = distance / f.readings[j + 2].1 as f32;
        let label = if j == 0 { "包络" } else { "波峰" };
        let at = 0.026 - j as f32 * 0.14;
        if time <= t {
            super::tile(
                r.b,
                1.08,
                at,
                1.08,
                format!("{label}过门 {:.3} s", time),
                Some(Panel::Locate((time * 200.).ceil() as u64)),
                col,
            );
        } else {
            r.rack(at, format!("{label}未过门"), col);
        }
    }
    dial(r, vec3(-0.743, 0.49, 0.), TAU * p[0] / 2.5, 0.096, GOLD, 0);
    dial(r, vec3(0.729, 0.49, 0.), TAU * p[1] / 0.025, 0.096, PINK, 1);
    let mode = vec3(0.747, -0.484, 0.);
    r.block(mode, vec3(0.19, 0.12, 0.07), STEEL);
    r.handle(mode + Vec3::Z * 0.075, 2, MINT);
    r.label(
        vec3(0., 0.59, 0.115),
        1.26,
        if g.mounted & 3 == 3 {
            format!("波长   /   白门 {distance:.0} m   /   谱宽")
        } else {
            "拖入标记 · 金包络 / 粉波峰".to_owned()
        },
        WHITE,
    );
    r.label(vec3(-0.677, -0.437, 0.22), 0.37, "时间 6 s", WHITE);
    r.label(vec3(-0.263, -0.596, 0.22), 0.56, "位置 0–12 m", WHITE);
    r.rack(0.179, format!("二阶包络宽 {:.3} m", f.readings[4].1), WHITE);
    super::tile(
        r.b,
        1.08,
        -0.28,
        1.08,
        "移动测量门 3 / 4 m",
        Some(Panel::Probe(u16::from(probe == 0))),
        WHITE,
    );
    r.label(
        vec3(0.438, -0.598, 0.21),
        0.88,
        if p[2] > 0. {
            "无色散 · 轨迹重合"
        } else {
            "深水 · 斜率不同"
        },
        MINT,
    );
}

fn array(r: &mut Rig, f: &Frame, p: &[f32], t: f32, g: &Gallery) {
    let probe = g.probe;
    let track = vec3(-0.508, -0.437, 0.198);
    let tray = r.slide(g, 0, track, track + Vec3::Y * 0.255, WHITE);
    let raised = tray - track;
    let detached = g.mounted & 1 != 0 || g.fitting.is_some();
    let origin = vec3(0., -0.31, 0.);
    for &(a, b, c) in &f.lines {
        if !detached && a[1] > -0.45 && (probe == 0 || c != BLUE) {
            r.line(v(a), v(b), c);
        }
    }
    let pitch = 0.146 * p[1];
    r.block(vec3(0., -0.55, 0.), vec3(1.78, 0.07, 0.209), STEEL);
    ticks(r, vec3(-0.821, -0.61, 0.17), vec3(0.821, -0.61, 0.17), 45);
    for j in 0..8 {
        let off = p[2] as usize == j + 1;
        let rest = vec3((j as f32 - 3.5) * pitch, -0.46, 0.);
        let foot = rest + raised;
        r.tube(
            rest - Vec3::Y * 0.057,
            rest - Vec3::Y * 0.03,
            0.018,
            0.012,
            BRASS,
        );
        if j == 0 {
            r.rod(tray - Vec3::Z * 0.014, foot - Vec3::Y * 0.052, 0.009, STEEL);
        }
        if j > 0 {
            r.line(
                foot - Vec3::Y * 0.052,
                foot - Vec3::Y * 0.052 - Vec3::X * pitch,
                STEEL,
            );
        }
        let hue = if off { DARK } else { BLUE };
        let size = (pitch * 0.44).min(0.05);
        r.rod(foot - Vec3::Y * 0.067, foot, size, hue);
        r.tube(foot, foot + Vec3::Y * 0.025, size * 1.1, size * 0.63, BRASS);
        if !off && !detached {
            let (s, c) = (TAU * t - p[0] * j as f32).sin_cos();
            r.arrow(foot, foot + vec3(0., 0.10 * s, 0.10 * c), 0.005, GOLD);
        }
    }
    let direction = |a: f32| vec3(a.sin(), a.cos(), 0.);
    for i in -18..=18 {
        let t = i as f32 * PI / 36.;
        let d = direction(t);
        r.line(
            origin + d * 0.855,
            origin + d * if i % 3 == 0 { 0.91 } else { 0.874 },
            WHITE,
        );
        if i < 18 {
            r.rod(
                origin + d * 0.86,
                origin + direction(t + PI / 36.) * 0.86,
                0.009,
                STEEL,
            );
        }
    }
    let phase = origin + direction((p[0] / (TAU * p[1])).clamp(-1., 1.).asin()) * 0.86;
    r.handle(phase + Vec3::Z * 0.10, 0, GOLD);
    let point = origin + direction(p[3]) * 0.624 + 0.162 * Vec3::Z;
    r.rod(origin + 0.16 * Vec3::Z, point, 0.009, PINK);
    r.handle(point + Vec3::Z * 0.029, 3, PINK);
    r.handle(vec3(-0.826, -0.499, 0.16), 1, BLUE);
    r.handle(vec3(0.826, -0.499, 0.16), 2, WHITE);
    r.label(vec3(-0.62, 0.56, 0.19), 0.56, "相移环", GOLD);
    r.label(vec3(0.612, 0.56, 0.19), 0.56, "测角臂", PINK);
    r.rack(
        0.089,
        if detached {
            "向下拖回八元组件 · 读数保留"
        } else {
            "拖白圈提起八元组件"
        },
        WHITE,
    );
    super::tile(
        r.b,
        1.08,
        -0.068,
        1.08,
        if probe == 0 {
            "单看极图剖面"
        } else {
            "展开远场波瓣"
        },
        Some(Panel::Probe(u16::from(probe == 0))),
        MINT,
    );
    r.rack(-0.207, format!("测角臂 {:+.1}°", p[3].to_degrees()), PINK);
    r.rack(-0.343, format!("实测幅比 {:.4}", f.readings[1].1), MINT);
}
