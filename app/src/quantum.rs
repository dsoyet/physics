//! State, preparation and measurement are separate. No inferred particle tracks.
use super::{
    Gallery,
    rig::{COPPER, INK, Rig, SLATE, STEEL, X, Y, Z, point, sample},
};
use glam::{Vec3, vec3};
use model::lab::{BLUE, Frame, GOLD, MINT, PINK, WHITE, qm};
use protocol::Board;
use std::cell::Cell;
use std::f32::consts::TAU;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    if !(49..56).contains(&g.index) {
        return false;
    }
    let recipe = &g.runs[&g.index];
    let p = recipe.params.iter().map(|&v| v as f32).collect::<Vec<_>>();
    let f = &g.frame;
    let mut r = Rig::new(b, g.spin);
    match g.index {
        49 => packet(&mut r, f, &p),
        50 => well(&mut r, f, &p),
        51 => barrier(&mut r, f, &recipe.params),
        52 => oscillator(&mut r, f, &p),
        53 => hydrogen(&mut r, f, &p),
        54 => spin(&mut r, f, &p),
        55 => phase(&mut r, f, &p),
        _ => unreachable!(),
    }
    true
}

fn circle(r: &mut Rig, p: Vec3, u: Vec3, v: Vec3, c: u32) {
    let at = |j| {
        let (s, k) = (TAU * j as f32 / 64.).sin_cos();
        p + k * u + s * v
    };
    for j in 0..64 {
        r.line(at(j), at(j + 1), c);
    }
}

fn rail(r: &mut Rig, p: Vec3, w: f32) {
    r.block(p - Y * 0.026, vec3(2. * w, 0.039, 0.137), SLATE);
    for j in -20..=20 {
        let a = p + vec3(w * j as f32 / 20., -0.041, 0.072);
        r.line(a, a + Y * if j % 5 == 0 { 0.036 } else { 0.016 }, WHITE);
    }
    for sign in [-1., 1.] {
        r.block(
            p + vec3((w - 0.041) * sign, -0.063, 0.),
            vec3(0.073, 0.066, 0.197),
            STEEL,
        );
    }
}

fn ribbon(r: &mut Rig, a: Vec3, b: Vec3, c: u32) {
    let band = Z * 0.065;
    r.quad([a + band, b + band, b - band, a - band], c);
    r.line(a + band, b + band, c);
}

fn packet(r: &mut Rig, f: &Frame, p: &[f32]) {
    let track = |col| {
        if col == MINT {
            vec3(0., -0.407, 0.207)
        } else {
            vec3(0., 0.07, -0.122)
        }
    };
    for (col, j, scale) in [(MINT, 0, 0.05), (GOLD, 1, 0.15)] {
        let origin = track(col);
        rail(r, origin, 0.894);
        let x = if j == 0 { f.readings[2].1 as f32 } else { p[1] };
        let center = origin + X * (scale * x);
        let half = scale * f.readings[j].1 as f32;
        for s in [-1., 1.] {
            let a = center + X * s * half;
            r.rod(a, a + Y * 0.092, 0.007, WHITE);
            r.rod(a - Y * 0.065, a + Y * 0.002, 0.022, COPPER);
        }
        r.line(
            center - X * half + Y * 0.066,
            center + X * half + Y * 0.066,
            col,
        );
        r.handle(center + X * half + Y * 0.033 + Z * 0.102, j, col);
    }
    for &(a, b, c) in &f.lines {
        let map = |a| {
            let v = point(a);
            track(c) + vec3(v.x, (v.y + 0.22) * 0.767, 0.)
        };
        ribbon(r, map(a), map(b), c);
    }
    let cursor = track(MINT) + X * (p[2] * 0.05);
    r.line(cursor, cursor + Y * 0.274, WHITE);
    r.handle(cursor + vec3(0., 0.259, 0.109), 2, WHITE);
    r.label(
        vec3(0., 0.606, 0.038),
        1.732,
        "动量分布 · 独立制备 · 自然单位",
        GOLD,
    );
    r.label(
        vec3(0., -0.602, 0.159),
        1.74,
        "位置概率密度 · 拖绿色钳口改变初宽",
        MINT,
    );
    r.rack(0.20, "上下两批 · 非同次测量", WHITE);
    r.rack(
        0.052,
        format!("初宽 × 动量宽 {:.3}", p[0] as f64 * f.readings[1].1),
        GOLD,
    );
}

fn well(r: &mut Rig, f: &Frame, p: &[f32]) {
    let extent = 0.3 * p[0];
    rail(r, vec3(0., -0.38, 0.), extent + 0.047);
    for s in [-1., 1.] {
        r.block(
            vec3(s * extent, 0.004, 0.),
            vec3(0.032, 0.787, 0.304),
            STEEL,
        );
    }
    r.handle(vec3(extent, 0.285, 0.208), 0, WHITE);
    r.block(vec3(0., 0., -0.153), vec3(extent * 2., 0.753, 0.015), INK);
    for &(a, b, c) in &f.lines {
        if c == MINT {
            let (a, b) = (point(a), point(b));
            let shade = if b.x <= 0. { BLUE } else { MINT };
            ribbon(r, a, b, shade);
            if b.x <= 0. {
                r.line(a, vec3(a.x, -0.38, 0.), 0x397bb2);
            }
        } else if c == GOLD {
            r.arrow(point(a) + Z * 0.526, point(b) + Z * 0.526, 0.008, c);
        }
    }
    r.line(vec3(0., -0.37, 0.109), vec3(0., 0.305, 0.109), WHITE);
    let level = |n: f32| -0.219 + 0.099 * n * n / p[0].powi(2);
    for (n, c) in [(1., GOLD), (2., PINK)] {
        let y = level(n);
        let w = if n == 1. { p[1] } else { 1. - p[1] };
        let base = vec3(-extent, y, 0.148);
        let length = 2. * extent * w;
        r.line(base, base + X * 2. * extent, STEEL);
        if length > 0. {
            r.block(base + X * length * 0.5, vec3(length, 0.016, 0.023), c);
        }
        if n == 1. {
            r.handle(base + X * length + Z * 0.048, 1, GOLD);
        }
    }
    r.dial(vec3(-0.605, 0.439, 0.198), 2, p[2], GOLD);
    r.dial(vec3(0.658, 0.448, 0.192), 3, p[3] * 3., BLUE);
    r.label(
        vec3(0., 0.613, 0.128),
        1.56,
        if p[3] == 1. {
            "混合态 · 左半概率恒定"
        } else {
            "相位轮 · 蓝色为左半阱 · 混合开关"
        },
        WHITE,
    );
    r.label(
        vec3(0., -0.566, 0.139),
        1.638,
        format!(
            "基态 {:.0}%   /   激发态 {:.0}%",
            100. * p[1],
            100. * (1. - p[1])
        ),
        GOLD,
    );
}

// For the two fixed detector surfaces, integrate continuity in the exterior
// regions. The signed net flux is their probability change, not the current
// probability itself. Retain the t=0 tails of the same preparation.
thread_local! {
    static INITIAL:Cell<Option<([f64;2],[f64;2])>>=const{Cell::new(None)};
}
fn net_flux(f: &Frame, p: &[f64]) -> [f64; 2] {
    let state = [p[0], p[1]];
    let outer = |s: &Frame| [s.readings[1].1, s.readings[0].1];
    let initial = INITIAL.with(|old| {
        if let Some((a, v)) = old.get()
            && state == a
        {
            return v;
        }
        let values = outer(&qm::solve(4, p, 0., 0));
        old.set(Some((state, values)));
        values
    });
    let now = outer(f);
    [initial[0] - now[0], now[1] - initial[1]]
}

fn barrier(r: &mut Rig, f: &Frame, p: &[f64]) {
    let width = p[0] as f32 / 46.;
    let h = 0.28 * p[1] as f32;
    rail(r, vec3(0., -0.3, 0.), 0.932);
    let top = vec3(width * 0.5, (h - 0.3) * 0.5, -0.078);
    r.block(top, vec3(width, h + 0.30, 0.074), COPPER);
    let mut previous = None;
    for &(a, b, c) in &f.lines {
        if c == MINT {
            let (a, b) = (point(a), point(b));
            r.line(a, b, MINT);
            if let Some(last) = previous {
                ribbon(r, last, b, MINT);
            }
            previous = Some(b);
        }
    }
    let flux = net_flux(f, p);
    for j in 0..2 {
        let at = vec3(j as f32 * width, -0.31, 0.128);
        let side = j as f32 * 2. - 1.;
        let sensor = vec3(0.584 * side, 0.292, 0.144);
        r.block(sensor, vec3(0.442, 0.123, 0.052), SLATE);
        r.label(sensor + Z * 0.058, 0.403, format!("{:+.4}", flux[j]), MINT);
        r.rod(at, at + Y * (h + 0.31), 0.006, GOLD);
        r.line(at + Y * (h + 0.31), sensor, GOLD);
    }
    r.handle(vec3(width, h, 0.192), 0, GOLD);
    r.dial(vec3(-0.546, -0.476, 0.146), 1, p[1] as f32 * 2., PINK);
    r.label(
        vec3(0., 0.616, 0.174),
        1.681,
        "两侧累计净通量 · 向右为正",
        WHITE,
    );
    r.label(
        vec3(0.343, -0.482, 0.124),
        1.073,
        "拖金环改垒宽 · 密度不是轨迹",
        MINT,
    );
    r.rack(0.294, format!("高能尾 {:.3e}", f.readings[3].1), GOLD);
    r.rack(
        0.152,
        format!(
            "三区合计 {:.6}",
            f.readings[..3].iter().map(|a| a.1).sum::<f64>()
        ),
        WHITE,
    );
}

fn oscillator(r: &mut Rig, f: &Frame, p: &[f32]) {
    rail(r, vec3(0., -0.404, 0.041), 0.902);
    let branch = |v: Vec3, c: u32| {
        vec3(
            v.x,
            -0.402 + 0.54 * (v.y + 0.42),
            if c == MINT { 0.172 } else { -0.14 },
        )
    };
    for &(a, b, c) in &f.lines {
        if c == GOLD {
            r.line(point(a), point(b), c);
        } else {
            ribbon(r, branch(point(a), c), branch(point(b), c), c);
        }
    }
    let potential = |x: f32| vec3(x, -0.394 + 0.65 * (x * p[1]).powi(2), 0.024);
    for j in -48..48 {
        let x = |j: i32| j as f32 * 0.85 / (48. * p[1]);
        r.line(potential(x(j)), potential(x(j + 1)), WHITE);
    }
    r.ball(
        potential(f.readings[0].1 as f32 * 0.2) + Z * 0.228,
        0.031,
        WHITE,
    );
    let phase = vec3(0., 0.34, 0.);
    r.line(phase - X * 0.41, phase + X * 0.41, STEEL);
    r.line(phase - Y * 0.246, phase + Y * 0.246, STEEL);
    r.ball(point(f.balls[0].0), 0.027, PINK);
    r.handle(vec3(p[0] * 0.18, 0.34, 0.084), 0, GOLD);
    r.dial(vec3(-0.684, 0.358, 0.), 1, p[1] * 2., WHITE);
    r.handle(vec3(p[2] * 0.2, -0.422, 0.244), 2, MINT);
    r.label(
        vec3(0., 0.626, 0.059),
        1.68,
        "相空间 · 横轴位置 / 纵轴动量",
        GOLD,
    );
    r.label(
        vec3(0., -0.581, 0.141),
        1.782,
        "蓝色激发态 · 绿色相干态 · 白球经典参照",
        WHITE,
    );
}

fn hydrogen(r: &mut Rig, f: &Frame, p: &[f32]) {
    let center = -0.38 * X;
    let z = p[3] * 0.058;
    // Keep the shell, plane and analytic nodes on one a0 scale.
    let on_slice = |a: Vec3| center + (a - center) * (0.058 / 0.074);
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == MINT {
            let scale = |v: Vec3| {
                vec3(
                    0.16 + (v.x - 0.18) * 0.884,
                    -0.346 + (v.y + 0.36) * 0.76,
                    0.,
                )
            };
            let (u, w) = (scale(a), scale(b));
            if w.y > u.y {
                r.block((u + w) * 0.5, vec3(0.008, w.y - u.y, 0.024), MINT);
            }
        } else if c == WHITE {
            r.line(a, b, c);
        } else {
            let a = on_slice(a);
            let delta = on_slice(b).z - a.z;
            r.block(a + Z * delta * 0.5, vec3(0.017, 0.017, delta), c);
        }
    }
    if p[0] == 1. {
        let radius = 0.116;
        for (u, v) in [(X, Y), (Y, Z), (Z, X)] {
            circle(r, center, u * radius, v * radius, GOLD);
        }
    }
    if p[0] == 2. {
        r.line(center - X * 0.372 + Z * z, center + X * 0.372 + Z * z, GOLD);
    }
    let tool = center + vec3(-0.41, 0., z);
    r.rod(tool - Y * 0.364, tool + Y * 0.364, 0.009, STEEL);
    r.handle(tool + Z * 0.064, 3, GOLD);
    r.handle(center + vec3(0.058 * p[1], 0., 0.372), 1, WHITE);
    r.dial(vec3(-0.679, -0.445, 0.082), 0, p[0] * TAU / 3., GOLD);
    r.dial(vec3(-0.136, -0.466, 0.115), 2, p[2] * 5., BLUE);
    rail(r, vec3(0.512, -0.357, 0.), 0.354);
    r.label(
        vec3(-0.345, 0.576, 0.139),
        1.11,
        "波函数正蓝负红 · 金为解析节点",
        WHITE,
    );
    r.label(vec3(0.514, 0.548, 0.05), 0.748, "径向计数", MINT);
    r.label(vec3(0.527, -0.498, 0.159), 0.678, "0–20 a₀", WHITE);
    r.rack(0.138, "左下切轨道 · 白环调壳径", WHITE);
    r.rack(0.003, "壳层概率不同于点密度", GOLD);
}

fn spin(r: &mut Rig, f: &Frame, p: &[f32]) {
    rail(r, vec3(0., -0.432, 0.), 0.874);
    for (x, label) in [(-0.728, "制备 +z"), (-0.178, "筛选"), (0.401, "测 z")] {
        r.rod(vec3(x, -0.428, 0.), vec3(x, -0.078, 0.), 0.019, STEEL);
        let at = X * x;
        r.block(at, vec3(0.263, 0.286, 0.192), SLATE);
        for s in [-1., 1.] {
            r.block(
                at + Y * 0.084 * s,
                vec3(0.244, 0.065, 0.21),
                if s > 0. { PINK } else { BLUE },
            );
        }
        r.label(at + vec3(0., -0.197, 0.164), 0.45, label, WHITE);
    }
    let center = vec3(-0.18, 0.358, 0.);
    let u = vec3(p[0].sin(), p[0].cos(), 0.) * (2. * p[1] - 1.);
    for (x, y) in [(X, Y), (Y, Z), (Z, X)] {
        circle(r, center, x * 0.164, y * 0.164, STEEL);
    }
    r.arrow(center, center + 0.155 * u, 0.009, GOLD);
    r.dial(vec3(-0.178, 0., 0.122), 0, TAU / 4. - p[0], GOLD);
    r.handle(vec3(-0.179, -0.341, 0.126), 1, BLUE);
    for &(a, _, c) in &f.balls {
        let loc = point(a);
        let index = ((loc.z + 0.4) / 0.008).round();
        let at = vec3(
            loc.x + 0.008 * (index % 10. - 4.5),
            loc.y + 0.008 * ((index / 10.).floor() - 4.5),
            0.,
        );
        r.b.beads.push((r.map(at), 0.004, c));
    }
    let n = |k| sample(f, k).unwrap() as usize;
    r.label(
        vec3(0., 0.613, 0.16),
        1.704,
        "制备态箭头不是自转 · 显示最近 100 次",
        WHITE,
    );
    r.label(
        vec3(0., -0.579, 0.127),
        1.751,
        format!(
            "制备 {}  /  中级通过 {}  /  末级正向 {}",
            n("初数"),
            n("中数"),
            n("末数")
        ),
        MINT,
    );
    r.rack(
        0.301,
        if p[1] == 1. {
            "中级正向放行"
        } else {
            "中级负向放行"
        },
        GOLD,
    );
    r.rack(0.141, "条件概率以中级通过数为分母", WHITE);
}

fn phase(r: &mut Rig, f: &Frame, p: &[f32]) {
    let center = -0.4 * X;
    for (u, v) in [(X, Y), (Y, Z), (Z, X)] {
        circle(r, center, 0.44 * u, 0.44 * v, STEEL);
    }
    let tip = point(f.handles[0].0);
    r.arrow(center, tip, 0.011, MINT);
    r.ball(tip, 0.025, GOLD);
    r.handle(tip + Z * 0.067, 0, GOLD);
    r.dial(vec3(-0.794, -0.419, 0.08), 1, p[1] * 3., PINK);
    r.dial(vec3(0.045, -0.419, 0.098), 2, p[2] * 3., BLUE);
    let panel = vec3(0.545, 0.023, -0.084);
    r.block(panel, vec3(0.749, 0.673, 0.045), INK);
    for &(a, b, c) in &f.lines {
        if c == MINT {
            r.line(point(a), point(b), MINT);
        }
        if c == GOLD {
            let phase = (a[1] / 0.34).clamp(-1., 1.);
            let gain = ((phase + 1.) * 0.5).sqrt();
            let c = u32::from_be_bytes(GOLD.to_be_bytes().map(|v| (v as f64 * gain) as u8));
            r.block(vec3(a[0] as f32, 0.054, 0.), vec3(0.00672, 0.42, 0.032), c);
            let x = (a[0] - 0.2) / 0.65;
            let amp = (0.5 + 0.5 * (std::f64::consts::TAU * x * 3.).cos()).sqrt();
            let ref_color = u32::from_be_bytes(BLUE.to_be_bytes().map(|v| (v as f64 * amp) as u8));
            r.block(
                vec3(a[0] as f32, -0.233, 0.),
                vec3(0.00672, 0.09, 0.032),
                ref_color,
            );
        }
    }
    r.label(
        vec3(0.519, 0.492, 0.127),
        0.774,
        if p[2] > 0. {
            "非绝热 · 预测停用"
        } else {
            "闭合后预测 / 蓝参考"
        },
        WHITE,
    );
    r.label(vec3(-0.404, 0.594, 0.083), 0.907, "磁场方向球", MINT);
    r.label(
        vec3(-0.359, -0.575, 0.11),
        1.135,
        "左调方向 · 右调绝热条件",
        GOLD,
    );
}
