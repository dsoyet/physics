//! Wave benches. Probe traces are the solver's actual sample polylines.
//! Handle offsets point to fixtures, not to an alternate simulation.
use super::{Gallery, rig::Rig};
use glam::{Quat, Vec3, vec3};
use model::lab::{BLUE, Frame, GOLD, MINT, PINK, WHITE};
use protocol::Board;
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
        8 => water(&mut r, f, &p),
        9 => pulse(&mut r, f, &p, t as f32),
        10 => string(&mut r, f, &p),
        11 => pipe(&mut r, f, &p),
        12 => doppler(&mut r, f, &p, t as f32),
        13 => beats(&mut r, f, &p),
        14 => packet(&mut r, f, &p, t as f32),
        15 => array(&mut r, f, &p, t as f32),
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

fn water(r: &mut Rig, f: &Frame, p: &[f32]) {
    // Keep the 0.51 rad water-plane rotation shared with field.wgsl.
    let q = Quat::from_rotation_x(0.51);
    let at = |x, y, z| q * vec3(x, y, z);
    for &(a, b, c) in &f.lines {
        let (a, b) = (v(a), v(b));
        if a.z > 0.5 {
            let graph = |u: Vec3| vec3(u.x, -0.493 + (u.y + 0.44) * 0.63, 0.584);
            r.line(graph(a), graph(b), c);
        } else if a.z < -0.42 && a.y > 0.29 && b.y > 0.29 {
            if c != WHITE {
                r.arrow(at(a.x, a.y, a.z), at(b.x, b.y, b.z), 0.008, c);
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
    r.block(vec3(0., -0.494, 0.55), vec3(1.64, 0.255, 0.04), 0x122431);
    ticks(r, vec3(-0.75, -0.588, 0.578), vec3(0.75, -0.588, 0.578), 20);
    r.line(vec3(-0.75, -0.493, 0.578), vec3(0.75, -0.493, 0.578), STEEL);
    r.label(
        vec3(0., -0.343, 0.584),
        1.42,
        "两周期水位 ±4 mm   左源 · 右源 · 合成",
        WHITE,
    );
}

fn pulse(r: &mut Rig, f: &Frame, p: &[f32], t: f32) {
    let free = p[0] > 0.;
    let endpoint = f.readings[2].1 as f32 * 0.22;
    let end = vec3(0.8, endpoint, 0.19);
    for &(a, b, c) in &f.lines {
        let map = |a| {
            let u = v(a);
            match c {
                MINT => vec3(u.x, u.y, 0.19),
                BLUE => vec3(u.x, 0.38 + u.y * 0.65, -0.15),
                _ => vec3(u.x, -0.36 + u.y * 0.45, 0.34),
            }
        };
        if c == MINT {
            r.rod(map(a), map(b), 0.013, c);
        } else if c != WHITE {
            r.line(map(a), map(b), c);
        }
    }
    for (y, s, c) in [(0.38, "入射  →", BLUE), (-0.36, "反射  ←", PINK)] {
        r.line(vec3(-0.8, y, -0.16), vec3(0.8, y, -0.16), STEEL);
        r.label(
            vec3(-0.60, if y < 0. { -0.497 } else { y + 0.095 }, 0.342),
            0.41,
            s,
            c,
        );
    }
    if let Some((a, _, _)) = f.lines.iter().find(|line| line.2 == MINT) {
        let pin = vec3(-0.8, a[1] as f32, 0.19);
        r.rod(vec3(-0.8, -0.17, 0.19), pin, 0.021, BRASS);
        r.ball(pin, 0.026, GOLD);
    }
    let post = vec3(0.8, -0.215, 0.19);
    r.block(vec3(0., -0.227, 0.13), vec3(1.8, 0.054, 0.22), DARK);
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
    r.handle(end + Vec3::Z * 0.092, 0, GOLD);
    let x = 1.6 * p[1] - 0.8;
    let y = (f.readings[0].1 + f.readings[1].1) as f32 * 0.22;
    r.block(vec3(-0.821, -0.075, 0.19), vec3(0.095, 0.29, 0.111), STEEL);
    r.rod(vec3(x, -0.19, 0.252), vec3(x, y, 0.252), 0.008, WHITE);
    r.handle(vec3(x, -0.163, 0.29), 1, WHITE);
    ticks(r, vec3(-0.8, -0.23, 0.25), vec3(0.8, -0.23, 0.25), 20);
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
    r.label(
        vec3(0., -0.426, 0.23),
        1.34,
        "波峰折返  0–1 m / 0–2 s",
        WHITE,
    );
}

fn string(r: &mut Rig, f: &Frame, p: &[f32]) {
    let half = p[3] * 0.45;
    for &(a, b, c) in &f.lines {
        if c == MINT {
            r.rod(v(a), v(b), 0.011, MINT);
        } else if c == GOLD {
            let lift = |a: Vec3| vec3(a.x, a.y * 0.48 + 0.443 * a.z.signum(), -0.2);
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
    r.handle(vec3(x, 0., 0.35), 2, MINT);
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
        vec3(0., -0.596, 0.14),
        1.73,
        if f.readings[1].1 < 1e-6 {
            "此处是节点 · 全周期包络为零"
        } else {
            "移光环找节点 · 瞬时过零不是节点"
        },
        MINT,
    );
}

fn pipe(r: &mut Rig, f: &Frame, p: &[f32]) {
    let half = 0.43 * p[2];
    for &(a, b, c) in &f.lines {
        r.line(v(a), v(b), c);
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
    for a in 0..6 {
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
    r.label(vec3(-0.36, -0.611, 0.31), 0.83, "声压 / Pa", MINT);
    r.label(vec3(0.36, -0.611, 0.31), 0.83, "位移 / μm", GOLD);
}

fn doppler(r: &mut Rig, f: &Frame, p: &[f32], t: f32) {
    let source = v(f.balls[2].0);
    for z in [-0.09, 0.09] {
        r.rod(vec3(-0.88, -0.239, z), vec3(0.88, -0.239, z), 0.016, STEEL);
    }
    ticks(r, vec3(-0.84, -0.303, 0.21), vec3(0.84, -0.303, 0.21), 28);
    for (side, j) in [(1., 0), (-1., 1)] {
        let detector = vec3(0.84 * side, 0., 0.);
        r.block(detector - Vec3::Y * 0.12, vec3(0.058, 0.257, 0.09), STEEL);
        r.rod(detector, detector + Vec3::X * 0.045 * side, 0.09, BRASS);
        r.rod(detector - Vec3::X * 0.012 * side, detector, 0.075, PINK);
        let first = f.readings[j * 3 + 3].1 as f32;
        let interval = f.readings[j * 3 + 4].1 as f32 - first;
        let start = vec3(0.49 * side - 0.372, -0.486, 0.12);
        let scale = 0.74 / 0.2;
        r.line(start, start + Vec3::X * 0.74, STEEL);
        for n in 0..=(t * p[1]) as usize {
            let x = first + n as f32 * interval;
            if x <= t {
                let center = start + Vec3::X * (scale * x);
                r.rod(center, center + Vec3::Y * 0.086, 0.008, PINK);
            }
        }
        let cursor = start + Vec3::X * (scale * t);
        r.line(cursor - 0.018 * Vec3::Y, cursor + Vec3::Y * 0.12, WHITE);
        let hz = if t < first + interval {
            "待两次到达".to_owned()
        } else {
            format!("{:.1} Hz", interval.recip())
        };
        r.label(
            start + vec3(0.37, -0.086, 0.),
            0.86,
            format!("{}  {hz}", if side < 0. { "左" } else { "右" }),
            PINK,
        );
    }
    // Every spherical section retains its own emission centre, including on seek.
    for &(a, b, c) in &f.lines {
        if a[1].min(b[1]) >= -0.18 {
            r.line(v(a), v(b), c);
        }
    }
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
        source + vec3(p[0] * 0.002, 0.16, 0.),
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
        "−28 m    /    到达时间 0–0.2 s    /   +28 m",
        WHITE,
    );
}

fn beats(r: &mut Rig, f: &Frame, p: &[f32]) {
    let signal = vec3(0., -0.061, -0.147);
    r.block(signal, vec3(1.86, 0.685, 0.071), DARK);
    for i in 0..=10 {
        let x = (i as f32 - 5.) * 0.176;
        r.line(vec3(x, -0.37, -0.107), vec3(x, 0.25, -0.107), STEEL);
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
                vec3(a.x, a.y - 0.061, a.z * 0.25 + 0.023)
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
        let cable = at - Vec3::X * 0.244 * side;
        r.rod(cable, rotor + Vec3::X * 0.166 * side, 0.009, c);
        r.label(
            at - Vec3::Y * 0.174,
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
        vec3(0., -0.395, 0.138),
        1.45,
        "五秒包络  /  每格 0.5 s",
        GOLD,
    );
}

fn packet(r: &mut Rig, f: &Frame, p: &[f32], t: f32) {
    let mag = 0.0225;
    let front = 0.17;
    for z in [-front, front] {
        r.rod(vec3(-0.91, -0.32, z), vec3(0.91, -0.32, z), 0.015, STEEL);
    }
    r.block(vec3(0., -0.328, 0.), vec3(1.86, 0.032, 0.367), DARK);
    for side in [-1., 1.] {
        r.block(vec3(0.912 * side, 0., 0.), vec3(0.026, 0.663, 0.38), STEEL);
    }
    for &(a, b, c) in &f.lines {
        let (a, b) = (v(a), v(b));
        if c == MINT {
            let d = Vec3::Z * front;
            r.quad([a + d, b + d, b - d, a - d], 0x1780a8);
            r.line(a + d, b + d, c);
        } else if a.y > -0.4 {
            r.line(a, b, c);
        }
    }
    let gate = 4. * mag;
    r.rod(
        vec3(gate, -0.305, 0.19),
        vec3(gate, 0.36, 0.19),
        0.007,
        WHITE,
    );
    for (j, col) in [(0, GOLD), (1, PINK)] {
        let x = f.readings[j].1 as f32 * mag;
        let y = 0.338 + j as f32 * 0.077;
        r.ball(vec3(x, y, 0.06), 0.025, col);
        r.line(vec3(x, 0.25, 0.06), vec3(x, y, 0.06), col);
        let t0 = vec3(-0.50, -0.58, 0.09);
        r.line(t0, t0 + vec3(x * 4.5, t * 0.035, 0.), col);
    }
    dial(r, vec3(-0.743, 0.49, 0.), TAU * p[0] / 2.5, 0.096, GOLD, 0);
    dial(r, vec3(0.729, 0.49, 0.), TAU * p[1] / 0.025, 0.096, PINK, 1);
    let mode = vec3(0.747, -0.484, 0.);
    r.block(mode, vec3(0.19, 0.12, 0.07), STEEL);
    r.handle(mode + Vec3::Z * 0.075, 2, MINT);
    r.label(
        vec3(0., 0.59, 0.115),
        1.26,
        "波长   /   白门 4 m   /   谱宽",
        WHITE,
    );
    r.label(vec3(-0.677, -0.476, 0.22), 0.43, "包络", GOLD);
    r.label(vec3(-0.677, -0.571, 0.22), 0.43, "波峰", PINK);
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

fn array(r: &mut Rig, f: &Frame, p: &[f32], t: f32) {
    let origin = vec3(0., -0.31, 0.);
    for &(a, b, c) in &f.lines {
        if a[1] > -0.45 {
            r.line(v(a), v(b), c);
        }
    }
    let pitch = 0.146 * p[1];
    r.block(vec3(0., -0.55, 0.), vec3(1.78, 0.07, 0.209), STEEL);
    ticks(r, vec3(-0.821, -0.61, 0.17), vec3(0.821, -0.61, 0.17), 45);
    for j in 0..8 {
        let off = p[2] as usize == j + 1;
        let foot = vec3((j as f32 - 3.5) * pitch, -0.46, 0.);
        let hue = if off { DARK } else { BLUE };
        let size = (pitch * 0.44).min(0.05);
        r.rod(foot - Vec3::Y * 0.067, foot, size, hue);
        r.tube(foot, foot + Vec3::Y * 0.025, size * 1.1, size * 0.63, BRASS);
        if !off {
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
    r.label(vec3(-0.66, -0.048, 0.3), 0.38, "间距", BLUE);
    r.label(
        vec3(0.66, -0.048, 0.3),
        0.38,
        format!("停用 {:.0}", p[2]),
        WHITE,
    );
}
