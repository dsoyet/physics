//! State, preparation and measurement are separate. No inferred particle tracks.
use super::{
    Gallery,
    rig::{COPPER, INK, Rig, SLATE, STEEL, X, Y, Z, point, sample},
};
use glam::{Vec3, vec3};
use model::lab::{BLUE, Frame, GOLD, MINT, PINK, WHITE, qm};
use protocol::{Board, Panel};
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
        49 => {
            packet(&mut r, f, &p);
            r.rack(
                -0.079,
                format!("探针相位梯度 {:+.4}", f.readings[3].1),
                MINT,
            );
            let mut sum = (0., 0., 0., 0., 0.);
            let at = |x: f64, y: f64| vec3(0.612 + x as f32 * 0.05, -0.36 + y as f32 * 0.009, 0.12);
            r.b.lines.push((at(0., 0.), at(16., 0.), STEEL));
            r.b.lines.push((at(0., 0.), at(0., 18.), STEEL));
            for data in &recipe.samples {
                let time = data.tick as f64 * recipe.clock.0 / recipe.clock.1 as f64;
                let sigma = data.readings[0].1;
                // Only admit points with the displayed +/-4 sigma range in view.
                // This analytic free-space solution has no periodic boundary.
                let (x, y) = (time * time, sigma * sigma);
                let valid = data.readings[2].1.abs() + 4. * sigma <= 18.;
                r.b.beads
                    .push((at(x, y), 0.012, if valid { GOLD } else { PINK }));
                if valid {
                    sum.0 += x;
                    sum.1 += y;
                    sum.2 += x * x;
                    sum.3 += x * y;
                    sum.4 += 1.;
                }
            }
            let (sx, sy, xx, xy, n) = sum;
            let den = n * xx - sx * sx;
            if den > 1e-14 {
                let slope = (n * xy - sx * sy) / den;
                let intercept = (sy - slope * sx) / n;
                r.b.lines
                    .push((at(0., intercept), at(16., intercept + 16. * slope), GOLD));
                r.rack(-0.435, format!("方差 / t² 斜率 {:.4}", slope), GOLD);
            } else {
                r.rack(-0.435, "拟合需两时刻 · 4σ 越界停用", WHITE);
            }
        }
        50 => {
            well(&mut r, f, &p);
            let at = |t: f64, value: f64| {
                vec3(
                    0.592 + 0.222 * t as f32,
                    -0.319 + value as f32 * 0.214,
                    0.127,
                )
            };
            let density = |t: f64| {
                0.5 + (1. - recipe.params[3])
                    * 8.
                    * (recipe.params[1] * (1. - recipe.params[1])).sqrt()
                    / (3. * std::f64::consts::PI)
                    * (f.readings[2].1 * t - recipe.params[2]).cos()
            };
            for j in 0..192 {
                let t = j as f64 / 48.;
                let u = (j + 1) as f64 / 48.;
                r.b.lines.push((at(t, density(t)), at(u, density(u)), MINT));
            }
            let t = g.cursor.unwrap_or(recipe.tick) as f64 / 300.;
            r.b.beads.push((at(t, f.readings[1].1), 0.015, GOLD));
            for row in &recipe.samples {
                r.b.beads
                    .push((at(row.tick as f64 / 300., row.readings[1].1), 0.012, WHITE));
            }
            r.rack(0.062, "左半阱概率 · 自然时间 0–4", MINT);
            r.rack(-0.429, "绿预测 · 白样本 · 金游标", WHITE);
            if p[3] == 1. || p[1] == 0. || p[1] == 1. {
                r.rack(-0.040, "无拍频 · 周期栏为能隙换算", GOLD);
            }
        }
        51 => {
            barrier(&mut r, f, &recipe.params, g.probe);
            super::tile(
                r.b,
                1.08,
                -0.011,
                1.08,
                if g.probe & 1 == 1 {
                    "收起剖面"
                } else {
                    "展开垒内振幅"
                },
                Some(Panel::Probe(g.probe ^ 1)),
                GOLD,
            );
            if g.probe & 1 == 1 {
                let origin = vec3(0.598, -0.354, 0.141);
                let mut last = None;
                for &(a, b, c) in &f.lines {
                    if c != MINT || a[0] < 0. || a[0] * 46. > recipe.params[0] {
                        continue;
                    }
                    let amp = ((b[1] - a[1]) / 5.).sqrt();
                    let mark = origin
                        + X * (0.913 * (a[0] * 46. / recipe.params[0]) as f32)
                        + Y * (amp as f32 * 0.407);
                    r.b.beads.push((mark, 0.011, MINT));
                    if let Some(q) = last {
                        r.b.lines.push((q, mark, MINT));
                    }
                    last = Some(mark);
                }
                r.b.lines.push((origin, origin + X * 0.913, WHITE));
                r.b.lines.push((origin, origin + Y * 0.202, WHITE));
                r.rack(-0.428, format!("|ψ|   0–{:.1}  垒内网格", p[0]), MINT);
            }
        }
        52 => {
            oscillator(&mut r, f, &p);
            let mut observed = vec![];
            for j in [1, 3] {
                let tick = (300. * j as f64 / recipe.params[1]).round() as u64;
                let y = 0.186 - 0.144 * ((j - 1) / 2) as f32;
                let label = if j == 1 { "负向" } else { "正向" };
                if tick <= recipe.tick {
                    if let Some(t) = crossing(recipe, tick) {
                        observed.push(t);
                    }
                    super::tile(
                        r.b,
                        1.08,
                        y,
                        1.08,
                        format!("{label}过零  t≈{:.4}", tick as f64 * recipe.clock.0 / 1200.),
                        Some(Panel::Locate(tick)),
                        GOLD,
                    );
                } else {
                    r.rack(y, format!("{label}过零未到"), WHITE);
                }
            }
            if let [a, b] = observed[..] {
                let gap = b - a;
                r.rack(-0.115, format!("反向间隔 {gap:.4}"), WHITE);
                r.rack(
                    -0.254,
                    format!("估计角频率 {:.4}", std::f64::consts::PI / gap),
                    MINT,
                );
            }
        }
        53 => hydrogen(&mut r, f, &p, g.probe == 1),
        54 => spin(&mut r, f, &p),
        55 => phase(&mut r, f, &p),
        _ => unreachable!(),
    }
    true
}

// The oscillator model bounds the search interval. Read the actual adjacent
// packet centres before reporting an event or estimating the frequency.
fn crossing(recipe: &model::lab::Recipe, tick: u64) -> Option<f64> {
    let dt = recipe.clock.0 / recipe.clock.1 as f64;
    let mut before = sample(&recipe.frame(tick - 1).ok()?, "中心")?;
    for i in tick..=(tick + 1).min(recipe.tick) {
        let next = sample(&recipe.frame(i).ok()?, "中心")?;
        if next.abs() <= 1e-14 {
            return Some(i as f64 * dt);
        }
        if next.signum() != before.signum() {
            return Some((i as f64 - 1. + before / (before - next)) * dt);
        }
        before = next;
    }
    None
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

fn barrier(r: &mut Rig, f: &Frame, p: &[f64], probe: u16) {
    let width = p[0] as f32 / 46.;
    let h = 0.28 * p[1] as f32;
    rail(r, vec3(0., -0.3, 0.), 0.932);
    let top = vec3(width * 0.5, (h - 0.3) * 0.5, -0.078);
    r.block(top, vec3(width, h + 0.30, 0.074), COPPER);
    let mut previous = None;
    for &(a, b, c) in &f.lines {
        if c == MINT {
            let (a, b) = (point(a), point(b));
            let b = b.with_y(-0.3 + (b.y + 0.3) * 0.43);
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
        let bit = 2 << j;
        r.socket(
            sensor - Y * 0.121 + Z * 0.041,
            Panel::Probe(probe ^ bit),
            GOLD,
        );
        if probe & bit != 0 {
            r.label(sensor + Z * 0.058, 0.403, "插入通量计", GOLD);
            continue;
        }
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

fn hydrogen(r: &mut Rig, f: &Frame, p: &[f32], density: bool) {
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
            if density {
                let v = (a - center) / 0.058;
                let psi = qm::orbital_amplitude(p[0] as usize, v.length() as f64, v.y as f64);
                let peak = match p[0] as usize {
                    0 => 1. / std::f64::consts::PI,
                    1 => 1. / (8. * std::f64::consts::PI),
                    _ => 1. / (8. * std::f64::consts::PI * std::f64::consts::E.powi(2)),
                };
                let fraction = (psi * psi / peak).clamp(0., 1.) as f32;
                let dz = 0.004 + 0.129 * fraction;
                let scale = fraction.sqrt();
                let c = u32::from_be_bytes([
                    0,
                    (18. + 209. * scale) as u8,
                    (47. + 202. * scale) as u8,
                    (79. + 90. * scale) as u8,
                ]);
                r.block(a + Z * dz * 0.5, vec3(0.017, 0.017, dz), c);
            } else {
                r.block(a + Z * delta * 0.5, vec3(0.017, 0.017, delta), c);
            }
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
    r.ball(center, 0.011, WHITE);
    r.rod(tool - Y * 0.364, tool + Y * 0.364, 0.009, STEEL);
    r.handle(tool + Z * 0.064, 3, GOLD);
    let tip = center + vec3(0.058 * p[1], 0., 0.);
    let grip = tip + vec3(0., 0.264, 0.318);
    r.rod(tip, grip, 0.006, STEEL);
    r.handle(grip + Z * 0.039, 1, WHITE);
    r.dial(vec3(-0.679, -0.445, 0.082), 0, p[0] * TAU / 3., GOLD);
    r.dial(vec3(-0.136, -0.466, 0.115), 2, p[2] * 5., BLUE);
    rail(r, vec3(0.512, -0.357, 0.), 0.354);
    r.label(
        vec3(-0.345, 0.576, 0.139),
        1.11,
        if density {
            "柱高为相对密度 · 暗低亮高"
        } else {
            "波函数正蓝负红 · 金为解析节点"
        },
        WHITE,
    );
    r.label(vec3(0.514, 0.548, 0.05), 0.748, "径向计数", MINT);
    r.label(vec3(0.527, -0.498, 0.159), 0.678, "0–20 a0", WHITE);
    super::tile(
        r.b,
        1.08,
        0.138,
        1.08,
        if density {
            "切回波函数正负"
        } else {
            "查看概率密度"
        },
        Some(Panel::Probe(u16::from(!density))),
        GOLD,
    );
    r.rack(0.003, "壳层概率不同于点密度", GOLD);
    r.rack(-0.136, format!("独立样本 {:.0} 次", f.readings[3].1), MINT);
    r.rack(
        -0.278,
        format!("测量壳 {:.2}–{:.2} a0", p[1], p[1] + 0.25),
        WHITE,
    );
    if p[0] == 0. {
        r.rack(-0.418, "1s 点密度峰 0 · 径向峰 1 a0", GOLD);
    }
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
    for (a, b) in [(-0.597, -0.309), (-0.047, 0.27)] {
        r.rod(X * a, X * b, 0.009, STEEL);
    }
    let reject = if p[1] > 0. { -0.32 } else { 0.32 };
    for (x, y, col) in [(0., reject, PINK), (0.65, 0.32, MINT), (0.65, -0.32, PINK)] {
        let at = vec3(x, y, 0.);
        let start = if x == 0. { -0.057 } else { 0.523 };
        r.rod(vec3(start, 0.06 * y.signum(), 0.), at, 0.008, STEEL);
        r.block(at - 0.025 * Z, vec3(0.16, 0.157, 0.025), INK);
        let label = if x == 0. {
            if y > 0. { "拒 +" } else { "拒 −" }
        } else if y > 0. {
            "末 +"
        } else {
            "末 −"
        };
        r.label(at + vec3(0.178, 0., 0.069), 0.179, label, col);
    }
    let center = vec3(-0.40, 0.358, 0.);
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
            loc.x + 0.014 * (index % 10. - 4.5),
            (if loc.x == 0. { reject } else { loc.y }) + 0.014 * ((index / 10.).floor() - 4.5),
            0.,
        );
        r.b.beads.push((r.map(at), 0.0058, c));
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
    let tilt = glam::Quat::from_rotation_x(0.58);
    let pivot = |p| center + tilt * (point(p) - center);
    let tip = pivot(f.handles[0].0);
    r.arrow(center, tip, 0.011, MINT);
    r.ball(tip, 0.025, GOLD);
    r.handle(tip + Z * 0.067, 0, GOLD);
    r.dial(vec3(-0.794, -0.419, 0.08), 1, p[1] * 3., PINK);
    r.dial(vec3(0.045, -0.419, 0.098), 2, p[2] * 3., BLUE);
    let panel = vec3(0.545, 0.023, -0.084);
    r.block(panel, vec3(0.749, 0.673, 0.045), INK);
    for &(a, b, c) in &f.lines {
        if c == MINT {
            r.line(pivot(a), pivot(b), MINT);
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
            "理想闭环 / 蓝参考"
        },
        WHITE,
    );
    r.label(vec3(-0.404, 0.594, 0.083), 0.907, "磁场方向球", MINT);
    if let Some(phase) = sample(f, "闭合几何相位") {
        r.rack(
            0.233,
            format!("闭环预测相移 {:+.4} 周期", phase / std::f64::consts::TAU),
            GOLD,
        );
        for n in 0..=3 {
            let x = 0.2 + 0.65 * n as f32 / 3.;
            r.line(vec3(x, -0.208, 0.041), vec3(x, 0.285, 0.041), WHITE);
        }
    }
    r.label(
        vec3(-0.359, -0.575, 0.11),
        1.135,
        "左调方向 · 右调绝热条件",
        GOLD,
    );
}
