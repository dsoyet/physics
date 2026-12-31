//! Macroscopic instruments use the same snapshot as the representative particles.
use super::{
    Gallery,
    rig::{COPPER, Rig, SLATE, STEEL, X, Y, Z, point},
};
use glam::{Vec3, vec3};
use model::lab::{BLUE, Frame, GOLD, MINT, PINK, WHITE};
use protocol::{Board, Panel};
use std::f32::consts::TAU;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    if !(32..40).contains(&g.index) {
        return false;
    }
    let recipe = &g.runs[&g.index];
    let tick = g.cursor.unwrap_or(recipe.tick);
    let t = (tick as f64 * recipe.clock.0 / recipe.clock.1 as f64) as f32;
    let p = recipe.params.iter().map(|&v| v as f32).collect::<Vec<_>>();
    let mut r = Rig::new(b, g.spin);
    let f = &g.frame;
    let focus = g.probe == 1;
    let mode = match g.index {
        32 => Some((-0.351, "双箱均方速与动能")),
        35 => Some((-0.018, "锁定熵降片段")),
        36 => Some((-0.429, "拉出三面投影")),
        37 => Some((0.073, "展开温度环")),
        38 => Some((-0.23, "分离温度曲线")),
        _ => None,
    };
    if let Some((y, name)) = mode {
        super::tile(
            r.b,
            1.08,
            y,
            1.08,
            if focus { "合拢对照" } else { name },
            Some(Panel::Probe(u16::from(!focus))),
            WHITE,
        );
    }
    match g.index {
        32 => {
            speed(&mut r, f, &p, t, g.probe == 2);
            if recipe.tick > 0 {
                let grip = vec3(0.5 + t * 0.07, 0.13, 0.37);
                r.line(grip, grip - Z * 0.37, GOLD);
                r.socket(grip, Panel::Probe(4000), GOLD);
            }
            super::tile(
                r.b,
                1.08,
                -0.484,
                1.08,
                if g.probe == 2 {
                    "收起手柄托架"
                } else {
                    "移至手柄射线托架"
                },
                Some(Panel::Probe(if g.probe == 2 { 0 } else { 2 })),
                GOLD,
            );
            if focus {
                for j in 0..2 {
                    let center = vec3(j as f32 - 0.5, -0.113, 0.368);
                    let name = if j == 0 { "甲" } else { "乙" };
                    r.block(center, vec3(0.858, 0.207, 0.019), 0x10243b);
                    r.label(
                        center + Y * 0.043 + Z * 0.022,
                        0.819,
                        format!("{name} 动能 {:.4e} J", f.readings[2 + j].1),
                        GOLD,
                    );
                    let series = |axis: usize| f.readings[5 + 3 * j + axis].1 / 1e6;
                    r.label(
                        center - Y * 0.043 + Z * 0.022,
                        0.819,
                        format!(
                            "xyz  {:.3}  {:.3}  {:.3}",
                            series(0usize),
                            series(1),
                            series(2)
                        ),
                        WHITE,
                    );
                }
                r.label(vec3(0., -0.299, 0.385), 1.146, "分轴均方速 · km²/s²", WHITE);
            }
        }
        33 => compression(&mut r, f, &p, g),
        34 => engine(&mut r, f, &p, t, g),
        35 => {
            expansion(&mut r, f, &p, t, g);
            if focus {
                entropy_window(&mut r, recipe, tick);
            }
        }
        36 => cloud(&mut r, f, &p, g),
        37 => conduction(&mut r, f, &p, t, focus),
        38 => contact(&mut r, f, &p, t, g),
        39 => melt(&mut r, f, &p, t, if g.previewing { 0 } else { recipe.tick }),
        _ => unreachable!(),
    }
    true
}

fn cage(r: &mut Rig, center: Vec3, extent: Vec3) {
    for sign in [-1., 1.] {
        let face = center + sign * extent.z * Z;
        for s in [-1., 1.] {
            let post = face + s * extent.x * X;
            r.rod(post - Y * extent.y, post + Y * extent.y, 0.011, STEEL);
            let bar = face + s * extent.y * Y;
            r.rod(bar - extent.x * X, bar + extent.x * X, 0.011, STEEL);
            r.rod(
                post + s * extent.y * Y,
                post + s * extent.y * Y - sign * Z * extent.z * 2.,
                0.008,
                STEEL,
            );
        }
    }
}

fn particles(r: &mut Rig, f: &Frame, offset: Vec3, scale: f32) {
    for &(p, rad, c) in &f.balls {
        r.b.beads
            .push((r.map(offset + scale * point(p)), rad as f32 * 0.88, c));
    }
}

fn ellipsoid(r: &mut Rig, pos: Vec3, radii: Vec3, c: u32) {
    for (x, y) in [(X, Y), (Y, Z), (Z, X)] {
        let at = |i: usize| {
            let (s, k) = (TAU * i as f32 / 64.).sin_cos();
            pos + radii * (x * k + y * s)
        };
        for i in 0..64 {
            r.line(at(i), at(i + 1), c);
        }
    }
}

fn bar(r: &mut Rig, a: Vec3, delta: Vec3, w: f32, col: u32) {
    if delta.length() > 1e-6 {
        let mut size = delta.abs();
        if size.x == 0. {
            size.x = w;
        }
        if size.y == 0. {
            size.y = w;
        }
        size.z = w;
        r.block(a + 0.5 * delta, size, col);
    }
}

/// Hand-held reference rack. Use the actual controller ray origin, never an
/// inferred wrist pose. The two samples undergo the same display scaling.
pub(super) fn hand_cloud(b: &mut Board, f: &Frame, ray: Option<(Vec3, Vec3)>) {
    let Some((o, end)) = ray else {
        return;
    };
    let d = (end - o).normalize_or_zero();
    if d.length_squared() < 0.5 {
        return;
    }
    // Reserve the shelf below the controls. Both clouds move together with
    // the active controller. A direct tether from the eye-side hand through
    // a meter would hide the meter, so the two origins share a local rail.
    let hand = o + d * 0.32;
    let pivot = vec3(
        hand.x.clamp(-0.95, 0.95),
        -1.482 + hand.y.clamp(-0.5, 0.25) * 0.084,
        (hand.z * 0.26).clamp(0.10, 0.54),
    );
    let offset = X * 0.217;
    let foot = pivot - Y * 0.154;
    b.lines.push((foot - offset, foot + offset, STEEL));
    for (j, col) in [MINT, PINK].into_iter().enumerate() {
        let center = pivot + offset * (2. * j as f32 - 1.);
        b.lines.push((center - Y * 0.154, center, col));
        for &(a, z, c) in &f.lines {
            if c == col && a[1] > -0.5 {
                let tip = center + (point(z) - point(a)) * 0.362;
                b.lines.push((center, tip, c));
                b.beads.push((tip, 0.003, c));
            }
        }
    }
}
fn speed(r: &mut Rig, f: &Frame, p: &[f32], t: f32, held: bool) {
    let radius = t * 0.07;
    for (j, col) in [MINT, PINK].into_iter().enumerate() {
        let center = vec3(j as f32 - 0.5, 0.13, 0.);
        cage(r, center, vec3(0.39, 0.345, 0.29));
        ellipsoid(r, center, Vec3::splat(radius), WHITE);
        let sigma = (1.380649e-23 * p[1] / (6.64e-27 * if j == 0 { 1. } else { p[0] })).sqrt();
        let bin = (radius / 0.00011 / sigma * 4.).floor().min(19.) as usize;
        r.rack(
            -0.02 - j as f32 * 0.15,
            {
                let name = if j == 0 { "甲" } else { "乙" };
                let low = bin as f32 * sigma * 0.25;
                if bin == 19 {
                    format!("{name}箱  ≥{low:.0} m/s · 含溢出")
                } else {
                    format!("{name}箱  {low:.0}–{:.0} m/s", low + sigma * 0.25)
                }
            },
            col,
        );
        let mut k = 0;
        for &(a, b, c) in &f.lines {
            if c != col {
                continue;
            }
            let (a, b) = (point(a), point(b));
            if a.y < -0.5 {
                bar(
                    r,
                    a,
                    b - a,
                    0.032 * sigma / 1050.,
                    if k == bin { GOLD } else { col },
                );
                k += 1;
            } else {
                let speed = (b - center).length() / 0.00011;
                let inside = (speed / sigma * 4.).floor().min(19.) as usize == bin;
                r.line(a, b, if inside { GOLD } else { col });
            }
        }
        r.block(center - Y * 0.675, vec3(0.84, 0.022, 0.136), STEEL);
        bar(
            r,
            center + vec3(-0.385, 0.291, 0.323),
            X * f.readings[2 + j].1 as f32 * 6.8e19,
            0.026,
            GOLD,
        );
        r.dial(
            center + vec3(-0.286, 0.11, 0.307),
            1 - j,
            if j == 0 { p[1] / 100. } else { p[0] },
            col,
        );
        r.label(
            center + vec3(0., 0.446, 0.36),
            0.84,
            if j == 0 {
                "甲 · 等温设定"
            } else {
                "乙 · 更换质量"
            },
            col,
        );
    }
    particles(r, f, Vec3::ZERO, 1.);
    r.label(
        vec3(0., -0.612, 0.18),
        1.75,
        "每箱显示 64 / 100000 · 金条为平均动能",
        WHITE,
    );
    r.rack(0.354, format!("球壳 {:.0} m/s", radius / 0.00011), GOLD);
    r.rack(
        0.213,
        if held {
            "下方随手柄移动 · 左甲右乙"
        } else {
            "金色标出球壳所在速率箱"
        },
        WHITE,
    );
}

fn piston(r: &mut Rig, x: f32, base: f32, height: f32, top: f32, col: u32) {
    let bottom = vec3(x, base, 0.);
    r.rod(bottom - Y * 0.041, bottom, 0.266, STEEL);
    r.tube(
        vec3(x, top, 0.),
        vec3(x, top + 0.029, 0.),
        0.271,
        0.242,
        STEEL,
    );
    for j in 0..10 {
        let (s, c) = (j as f32 * TAU / 10.).sin_cos();
        let offset = 0.258 * vec3(s, 0., c);
        r.rod(bottom + offset, vec3(x, top, 0.) + offset, 0.005, SLATE);
    }
    let at = vec3(x, height, 0.);
    r.rod(at, at + Y * 0.041, 0.251, col);
    r.rod(at, at + Y * 0.119, 0.027, WHITE);
    r.rod(
        at + vec3(-0.118, 0.127, 0.),
        at + vec3(0.118, 0.127, 0.),
        0.023,
        COPPER,
    );
    for j in 0..=10 {
        let mark = vec3(x - 0.28, base + (top - base) * j as f32 / 10., 0.108);
        r.line(
            mark,
            mark + X * if j % 5 == 0 { 0.061 } else { 0.029 },
            WHITE,
        );
    }
}

fn compression(r: &mut Rig, f: &Frame, p: &[f32], g: &Gallery) {
    // At the initial mark the reservoir and insulation have no work or heat
    // history. Moving them in or out there cannot rewrite a recorded stroke.
    let setup = g.moment() == 0 && g.probe >= 2;
    let has_bath = !setup || g.probe == 3;
    if g.moment() == 0 {
        let at = vec3(if setup && has_bath { 0.775 } else { -0.775 }, -0.22, 0.388);
        let next = if !setup {
            2
        } else if has_bath {
            0
        } else {
            3
        };
        r.socket(at, Panel::Probe(next), GOLD);
    } else if g.runs[&33].tick > 0 {
        let head = vec3(0.5, -0.346 + 0.8 / f.readings[0].1 as f32, 0.291);
        r.socket(head, Panel::Probe(4000), GOLD);
    }
    let h = -0.45 + 0.8 / f.readings[0].1 as f32;
    for (j, col) in [MINT, PINK].into_iter().enumerate() {
        let x = j as f32 - 0.5;
        piston(r, x, -0.45, h, 0.35, col);
        if j == 0 {
            for y in [-0.304, -0.256, -0.208] {
                if has_bath {
                    r.tube(vec3(x, y, 0.), vec3(x, y + 0.015, 0.), 0.291, 0.26, BLUE);
                }
            }
            r.handle(vec3(x, h + 0.104, 0.285), 0, GOLD);
        } else {
            for x in [x - 0.26, x + 0.26] {
                if !setup {
                    r.block(vec3(x, -0.051, 0.), vec3(0.04, 0.833, 0.326), COPPER);
                }
            }
            r.dial(vec3(0.752, -0.343, 0.257), 1, p[1] / 100., PINK);
        }
        let target = -0.45 + p[0] * 0.8;
        r.line(
            vec3(x - 0.24, target, 0.28),
            vec3(x + 0.24, target, 0.28),
            GOLD,
        );
        r.label(
            vec3(x + 0.07, 0.621, 0.30),
            0.847,
            if j == 0 { "恒温热浴" } else { "绝热层" },
            col,
        );
    }
    particles(r, f, Vec3::ZERO, 1.);
    for (j, col) in [MINT, PINK].into_iter().enumerate() {
        let base = vec3(0.58 + 0.524 * j as f32, -0.41, 0.10);
        let mut last = None;
        let ceiling = f.readings[1].1.max(4.) as f32;
        for &(a, b, c) in &f.lines {
            if c == col && a[2] < 0. {
                let x = (a[0] as f32 - j as f32 + 0.75) * 0.84;
                let start = base + x * X;
                let top = start + Y * ((b[1] - a[1]) as f32 * 5.2 / ceiling);
                r.b.lines
                    .push((start, top, if j == 0 { 0x197569 } else { 0x952b50 }));
                if let Some(prev) = last {
                    r.b.lines.push((prev, top, col));
                }
                last = Some(top);
            }
        }
        r.b.lines.push((base, base + 0.42 * X, WHITE));
        r.b.lines.push((base, base + 0.26 * Y, WHITE));
        for n in 0..=4 {
            let at = base + n as f32 * 0.065 * Y;
            r.b.lines.push((at, at + X * 0.022, WHITE));
        }
    }
    r.rack(
        -0.486,
        format!("V/V0 0–1 · P/P0 0–{:.1}", f.readings[1].1.max(4.)),
        WHITE,
    );
    r.rack(
        0.401,
        format!(
            "各 32 示踪粒 · 速比 {:.3}",
            (f.readings[2].1 / p[1] as f64).sqrt()
        ),
        GOLD,
    );
    r.label(
        vec3(0., -0.58, 0.174),
        1.74,
        if setup {
            if has_bath {
                "点右金环 · 套入绝热层"
            } else {
                "点左金环 · 接入热浴"
            }
        } else if g.moment() == 0 {
            "左金环重装 · 准静态 · 金线为目标体积"
        } else {
            "准静态 · 右柄拖时刻 · 阴影为功"
        },
        GOLD,
    );
    r.rack(-0.05, "压比 / 体积比   青等温 · 粉绝热", WHITE);
    r.rack(0.28, format!("等温放热 {:.0} J", f.readings[3].1), MINT);
    r.rack(0.123, format!("绝热输入 {:.0} J", f.readings[4].1), PINK);
}

impl Gallery {
    /// A complete hand stroke advances the same solver as normal playback.
    /// No state is committed for a dropped lever, a stale coupler or replay.
    pub(crate) fn commit_stroke(&mut self, id: u8) {
        if self.index != 34 || !(8..=11).contains(&id) {
            return;
        }
        self.mounted &= !(1u32 << id);
        let stage = id - 8;
        if self.cursor.is_some() || self.probe != 4300 + stage as u16 {
            return;
        }
        let run = self.runs.get_mut(&34).unwrap();
        let start = stage as u64 * 300;
        if run.tick != start {
            return;
        }
        run.tick = start + 300;
        if run.measure().is_err() {
            run.tick = start;
            return;
        }
        self.probe = 0;
        self.playing = false;
        self.accumulator = 0;
        self.refresh();
    }
}

fn engine(r: &mut Rig, f: &Frame, p: &[f32], t: f32, g: &Gallery) {
    let run = &g.runs[&34];
    let moving = g.fitting.filter(|(id, _)| (8..=11).contains(id));
    let phase = moving.map_or((t as usize).min(3), |(id, _)| (id - 8) as usize);
    let at_stop = run.tick < 1200 && run.tick % 300 == 0 && !g.playing && g.cursor.is_none();
    let manual = g.probe == 4300 + phase as u16 && (moving.is_some() || at_stop);
    let connected = manual || !at_stop || g.previewing;
    let stage = ["吸热膨胀", "绝热膨胀", "放热压缩", "绝热压缩"][phase];
    let height = -0.392 + f.readings[0].1 as f32 * 5.58;
    piston(
        r,
        -0.535,
        -0.401,
        height,
        0.418,
        [PINK, WHITE, BLUE, GOLD][phase],
    );
    r.handle(vec3(-0.535, height + 0.102, 0.271), 2, GOLD);
    if manual {
        let start = vec3(-0.904, if phase < 2 { -0.264 } else { 0.337 }, 0.317);
        let stop = start.with_y(if phase < 2 { 0.337 } else { -0.264 });
        let grip = r.slide(g, 8 + phase as u8, start, stop, MINT);
        r.rod(start - Z * 0.058, stop - Z * 0.058, 0.011, STEEL);
        r.rod(
            grip - Z * 0.039,
            grip + X * 0.079 - Z * 0.039,
            0.022,
            COPPER,
        );
        r.rod(
            grip + X * 0.079 - Z * 0.039,
            vec3(-0.644, height + 0.127, 0.103),
            0.009,
            STEEL,
        );
        r.rack(
            -0.242,
            if phase < 2 {
                "上拉青柄膨胀 · 到位采样"
            } else {
                "下推青柄压缩 · 到位采样"
            },
            MINT,
        );
    } else if run.tick > 0 && !at_stop {
        let grip = vec3(-0.358, height + 0.102, 0.307);
        r.rod(grip - X * 0.065, grip, 0.009, COPPER);
        r.socket(grip + Z * 0.03, Panel::Probe(4000), MINT);
    }
    for (j, (name, color)) in [("热", PINK), ("绝", GOLD), ("冷", BLUE), ("绝", WHITE)]
        .into_iter()
        .enumerate()
    {
        let tick = j as u64 * 300;
        let at = vec3(-0.093, 0.426 - j as f32 * 0.199, 0.258);
        let active = j == phase && connected;
        r.block(
            at,
            vec3(0.118, 0.123, 0.028),
            if active { color } else { SLATE },
        );
        if at_stop && j == phase && !manual {
            r.socket(at + Z * 0.034, Panel::Probe(4300 + j as u16), color);
        } else if tick < run.tick && !manual {
            r.socket(at + Z * 0.034, Panel::Locate(tick), color);
        }
        r.label(
            at + Z * 0.045,
            0.101,
            name,
            if active { 0x10243b } else { WHITE },
        );
    }
    if at_stop && !manual {
        r.rack(
            -0.242,
            format!("已采 {} 组 · 点第 {} 接头", run.samples.len(), phase + 1),
            MINT,
        );
    } else if !manual && t < 4. {
        r.rack(-0.242, "点接头定位 · 拖青柄回看", MINT);
    }
    for (j, col) in [PINK, BLUE].into_iter().enumerate() {
        let x = -0.73 + j as f32 * 0.386;
        let y = if connected && phase == j * 2 {
            -0.456
        } else {
            -0.539
        };
        r.block(vec3(x, y, 0.), vec3(0.325, 0.087, 0.258), col);
        r.dial(vec3(x, -0.49, 0.301), j, p[j] * 0.008, col);
        if connected && phase == j * 2 {
            r.block(vec3(x, -0.412, 0.), vec3(0.18, 0.06, 0.114), col);
        }
    }
    r.label(
        vec3(-0.54, 0.598, 0.08),
        0.812,
        if t == 4. {
            "四程闭合"
        } else if !connected {
            "选择亮环接入下一程"
        } else {
            stage
        },
        WHITE,
    );
    if connected && phase % 2 == 1 {
        for y in [-0.29, -0.172, -0.054, 0.064, 0.182, 0.30] {
            r.tube(
                vec3(-0.535, y, 0.),
                vec3(-0.535, y + 0.022, 0.),
                0.294,
                0.268,
                COPPER,
            );
        }
    }
    let net = f.readings[4].1;
    let du = f.readings[2].1 - f.readings[3].1 - net;
    r.rack(0.067, format!("气体功 {net:.2} J"), GOLD);
    r.rack(-0.083, format!("内能差 {du:.2} J"), WHITE);
    if !manual && let Some(e) = f.readings.get(5) {
        r.rack(-0.232, format!("闭环效率 {:.3}%", e.1 * 100.), MINT);
    }
    let pv = |p| {
        let v = point(p);
        vec3(v.x, v.y * 0.76 + 0.041, 0.)
    };
    for &(a, b, c) in &f.lines {
        if a[0] >= 0. {
            r.line(pv(a), pv(b), c);
        }
    }
    r.ball(pv(f.balls[0].0), 0.025, MINT);
    let axis = vec3(0.115, -0.317, 0.);
    r.line(axis, axis + 0.863 * Y, WHITE);
    r.line(axis, axis + 0.732 * X, WHITE);
    for j in 0..=5 {
        let at = pv([0.1 + 0.125 * j as f64, -0.45, 0.]);
        r.line(at, at + Y * 0.031, WHITE);
    }
    r.rack(-0.391, "横格 0.025 m³ · 纵格 100 kPa", WHITE);
    for j in 0..=6 {
        let at = pv([0.1, -0.45 + 0.16 * j as f64, 0.]);
        r.line(at, at + X * 0.028, WHITE);
    }
    r.label(
        vec3(0.49, 0.567, 0.143),
        0.846,
        "压强 / Pa · 体积 / m³",
        WHITE,
    );
    for (j, c) in [PINK, BLUE, GOLD].into_iter().enumerate() {
        let amount = f.readings[j + 2].1 as f32 * if j == 1 { -1. } else { 1. };
        let start = vec3(0.41, -0.387 - j as f32 * 0.09, 0.);
        bar(r, start, X * amount * 0.00006, 0.032, c);
        r.label(start - X * 0.408, 0.21, ["吸热", "放热", "做功"][j], c);
    }
    r.rack(
        0.211,
        if !connected {
            "手动接源或播放自动循环"
        } else if phase % 2 == 1 {
            "绝热段 · 热流为零"
        } else {
            "等温段 · 热量补偿功"
        },
        WHITE,
    );
}

fn expansion(r: &mut Rig, f: &Frame, p: &[f32], t: f32, g: &Gallery) {
    cage(r, Vec3::ZERO, vec3(0.811, 0.415, 0.238));
    for &(a, b, c) in &f.lines {
        if c == BLUE {
            r.line(point(a) - Z * 0.22, point(b) - Z * 0.22, BLUE);
            r.line(point(a) - Z * 0.22, point(a) + Z * 0.22, BLUE);
        }
    }
    if t == 0. {
        r.block(Vec3::ZERO, vec3(0.021, 0.82, 0.484), COPPER);
    }
    if t == 0. {
        r.block(vec3(0., 0.461, 0.), vec3(0.217, 0.043, 0.472), GOLD);
        r.socket(vec3(0., 0.461, 0.310), Panel::Run, GOLD);
    } else {
        let j = match g.probe {
            2 => 0,
            3 => 1,
            _ => -1,
        };
        let x = 0.344 * j as f32;
        let origin = vec3(x, 0., 0.248);
        r.line(origin - Y * 0.419, origin + Y * 0.419, GOLD);
        let n = f.balls.iter().filter(|(p, _, _)| p[0] < x as f64).count();
        let k = match j {
            -1 => 2,
            0 => 3,
            _ => 0,
        };
        r.socket(origin + Y * 0.448 + Z * 0.054, Panel::Probe(k), GOLD);
        r.label(
            vec3(0.524, 0.454, 0.276),
            0.60,
            format!("切面左 {n}/100"),
            GOLD,
        );
    }
    particles(r, f, Vec3::ZERO, 1.);
    r.dial(vec3(-0.64, -0.497, 0.234), 0, p[0] / 32. * TAU, BLUE);
    r.dial(vec3(0.64, -0.497, 0.234), 1, p[1] / 2000. * TAU, MINT);
    r.label(
        vec3(0., 0.605, 0.17),
        1.63,
        format!(
            "左 {}    /    右 {}     显示前 100 粒",
            f.readings[2].1, f.readings[3].1
        ),
        WHITE,
    );
    r.label(
        vec3(0., -0.503, 0.11),
        0.952,
        if t == 0. {
            "金环抽板 · 左分格右粒数"
        } else {
            "分箱熵允许短时下降"
        },
        GOLD,
    );
    r.rack(0.29, format!("分箱熵 {:.3e} J/K", f.readings[4].1), MINT);
    r.rack(0.14, "平衡熵差仅比较初末态", WHITE);
}

fn entropy_window(r: &mut Rig, recipe: &model::lab::Recipe, tick: u64) {
    // The full recorded prefix stays visible when the cursor moves. Expand
    // the measured range after 2 seconds, excluding the initial expansion.
    let end = recipe.tick;
    if end < 630 {
        r.rack(-0.431, "需录到 2.1 s 以上", WHITE);
        return;
    }
    let trace = (600..=end)
        .step_by(30)
        .chain((end % 30 != 0).then_some(end))
        .filter_map(|i| recipe.frame(i).ok().map(|f| (i, f.readings[4].1)))
        .collect::<Vec<_>>();
    let min = trace.iter().map(|v| v.1).fold(f64::INFINITY, f64::min);
    let max = trace.iter().map(|v| v.1).fold(f64::NEG_INFINITY, f64::max);
    let at = |(i, h): (u64, f64)| {
        vec3(
            0.601 + (i - 600) as f32 * 0.88 / (end - 600) as f32,
            -0.307 + 0.149 * ((h - min) / (max - min).max(1e-32)) as f32,
            0.135,
        )
    };
    let mut decline = (0., 0);
    for pair in trace.windows(2) {
        let diff = pair[0].1 - pair[1].1;
        r.b.lines.push((
            at(pair[0]),
            at(pair[1]),
            if diff > 0. { PINK } else { MINT },
        ));
        if diff > decline.0 {
            decline = (diff, pair[1].0);
        }
    }
    if tick >= 600 {
        let x = at((tick, min));
        r.b.lines.push((x - Y * 0.012, x + Y * 0.161, WHITE));
    }
    r.rack(
        -0.105,
        format!("2–{:.2} s · 跨度 {:.2e} J/K", end as f64 / 300., max - min),
        WHITE,
    );
    if decline.0 > 0. {
        super::tile(
            r.b,
            1.08,
            -0.431,
            1.08,
            format!("回到 {:.2} s 熵降", decline.1 as f64 / 300.),
            Some(Panel::Locate(decline.1)),
            PINK,
        );
    } else {
        r.rack(-0.431, "已录前缀未见 2 s 后熵降", WHITE);
    }
}

fn cloud(r: &mut Rig, f: &Frame, p: &[f32], g: &Gallery) {
    let focus = g.probe == 1;
    let center = vec3(-0.284, 0.043, 0.);
    let n = 0.712;
    let yaw = glam::Quat::from_rotation_x(0.37) * glam::Quat::from_rotation_y(-0.57);
    let transform = |q: Vec3| center + n * (yaw * q);

    for (i, col) in [MINT, GOLD, PINK].into_iter().enumerate() {
        let axis = yaw * [X, Y, Z][i];
        r.arrow(center - axis * 0.476, center + axis * 0.492, 0.006, col);
    }
    for &(pt, _, c) in &f.balls {
        r.b.beads.push((r.map(transform(point(pt))), 0.008, c));
    }
    let width = |j: usize| {
        if p[1] as usize == j {
            0.
        } else {
            n * 0.52 * (2. * f.readings[j].1.sqrt() as f32).tanh()
        }
    };
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        let point = |u: usize| {
            let a = u as f32 * TAU / 48.;
            center
                + yaw
                    * ([X, Y, Z][i] * width(i + 1) * a.cos()
                        + [X, Y, Z][j] * width(j + 1) * a.sin())
        };
        for n in 0..48 {
            r.line(point(n), point(n + 1), WHITE);
        }
    }
    let chart = |a| {
        let v = point(a);
        vec3(
            0.328 + (v.x - 0.5) * 1.44,
            -0.383 + (v.y + 0.45) * 0.46,
            0.05,
        )
    };
    for chunk in f.lines.chunks_exact(4) {
        let (a, b, c) = chunk[0];
        let (a, b) = (transform(point(a)), transform(point(b)));
        if g.probe == 2 {
            r.rod(a, b, 0.0049, c);
        } else {
            r.line(a, b, c);
        }
        let mut total = [Vec3::ZERO; 2];
        for &(a, b, c) in &chunk[1..] {
            r.line(chart(a), chart(b), c);
            for (entry, pt) in total.iter_mut().zip([a, b]) {
                let uv = chart(pt);
                entry.x = uv.x;
                entry.y += uv.y + 0.383;
                entry.z = 0.106;
            }
        }
        r.line(total[0] - Y * 0.383, total[1] - Y * 0.383, WHITE);
    }
    let at = transform(point(f.balls[0].0));
    if focus && p[1] == 0. {
        // Keep the measurements and projection selector visible below the tray.
        for (i, j, x, lab) in [(0, 1, -0.50, "xy"), (1, 2, -0.20, "yz"), (0, 2, 0.10, "xz")] {
            let at = vec3(x, -0.344, 0.256);
            r.block(at, vec3(0.277, 0.244, 0.014), 0x10243b);
            for k in &f.balls {
                let proj = vec3(k.0[i] as f32, k.0[j] as f32, 0.) * 0.211;
                r.b.beads.push((r.map(at + proj + Z * 0.017), 0.004, MINT));
            }
            r.label(at + vec3(0., 0.152, 0.018), 0.192, lab, WHITE);
        }
    }
    r.ball(at, 0.022, GOLD);
    if g.runs[&36].tick > 0 && !focus {
        let track = vec3(-0.657, 0.277, 0.318);
        r.line(at, track, GOLD);
        r.socket(track, Panel::Probe(2), GOLD);
        let edge = center + yaw * X * width(1);
        let grip = vec3(-0.092, 0.346, 0.329);
        r.line(edge, grip, WHITE);
        r.socket(grip, Panel::Probe(4000), WHITE);
    }
    r.rack(
        -0.281,
        if g.probe == 2 {
            "金色为首条示踪轨迹"
        } else {
            "金圈选轨 · 拖白圈看椭球"
        },
        GOLD,
    );
    // At t=0 every tracer and the z axis coincide. Keep the release
    // aperture on its own forward control arm, clear of the projected cloud.
    let nozzle = vec3(-0.74, -0.477, 0.294);
    r.rod(nozzle - Z * 0.058, center, 0.009, COPPER);
    r.dial(nozzle, 0, p[0] / 0.03 * TAU, GOLD);
    r.label(vec3(-0.493, -0.59, 0.19), 0.645, "扩散率", GOLD);
    r.dial(vec3(0.301, -0.523, 0.041), 1, p[1] * TAU / 4., BLUE);
    r.label(
        vec3(-0.23, 0.612, 0.068),
        1.29,
        "单轨与均方位移 · 96 / 10000",
        WHITE,
    );
    r.label(
        vec3(0.614, -0.525, 0.09),
        0.44,
        ["三维", "投影 yz", "投影 xz", "投影 xy"][p[1] as usize],
        BLUE,
    );
    r.rack(0.28, "白线为三轴之和 / m²", WHITE);
    for j in 0..3 {
        r.rack(
            0.134 - j as f32 * 0.141,
            format!("{}  {:.6} m²", ["x", "y", "z"][j], f.readings[j + 1].1),
            [MINT, GOLD, PINK][j],
        );
    }
}

fn conduction(r: &mut Rig, f: &Frame, p: &[f32], t: f32, focus: bool) {
    let shift = -X * 0.261;
    r.tube(shift - 0.068 * Z, shift - 0.038 * Z, 0.39, 0.371, STEEL);
    for &(a, b, c) in &f.lines {
        let a = point(a) + shift;
        let b = point(b) + shift;
        if c == WHITE {
            r.arrow(a + 0.053 * Z, b + 0.053 * Z, 0.006, MINT);
        } else {
            let weight = (((a - shift).length() - 0.38).abs() / 0.12).min(1.);
            let mut rgb = c.to_be_bytes();
            for component in &mut rgb[1..] {
                *component = (150. + (*component as f32 - 150.) * weight) as u8;
            }
            r.rod(a, b, 0.016, u32::from_be_bytes(rgb));
        }
    }
    let needle = point(f.handles[0].0) + shift;
    if !focus {
        r.rod(needle, needle + Z * 0.162, 0.014, GOLD);
        r.handle(needle + Z * 0.175, 2, GOLD);
    }
    r.dial(vec3(0.587, -0.419, 0.175), 1, p[1] / 0.035 * TAU, MINT);
    r.dial(vec3(0.587, 0.439, 0.175), 0, p[0] * TAU / 3., GOLD);
    let log = f.readings[3].1 as f32;
    let start = vec3(0.407, 0.208, 0.);
    r.line(start, start + X * 0.464, STEEL);
    r.line(start, start - Y * 0.441, STEEL);
    r.line(start, start + X * (0.464 * t / 8.) + Y * log * 0.011, GOLD);
    let decay = 1. / (p[1] * (TAU * p[0]).powi(2));
    if decay <= t {
        super::tile(
            r.b,
            1.08,
            -0.238,
            1.08,
            format!("1/e  {:.3} s", decay),
            Some(Panel::Locate((decay * 150.).ceil() as u64)),
            GOLD,
        );
    } else {
        r.rack(-0.238, format!("预计 1/e  {decay:.3} s"), WHITE);
    }
    if focus {
        let at = |u: f32| {
            vec3(
                -0.732 + u * 0.946,
                -0.003 + 0.007 * f.readings[0].1 as f32 * (u * TAU * p[0]).sin(),
                0.275,
            )
        };
        r.block(vec3(-0.257, 0., 0.227), vec3(0.965, 0.518, 0.028), 0x10243b);
        for i in 0..96 {
            r.line(at(i as f32 / 96.), at((i + 1) as f32 / 96.), MINT);
        }
        r.line(at(0.), at(1.), WHITE);
        let mark = at(p[2] / TAU);
        r.ball(mark, 0.017, GOLD);
        r.handle(mark + Z * 0.054, 2, GOLD);
        r.line(mark, vec3(mark.x, 0., mark.z), GOLD);
        r.rack(-0.081, "环长 1 m · 300 ±30 K", MINT);
    }
    r.label(
        vec3(-0.292, 0.609, 0.14),
        1.105,
        "拖测温针 · 箭头指向低温",
        WHITE,
    );
    r.label(vec3(0.596, 0.308, 0.177), 0.536, "模态", GOLD);
    r.label(vec3(0.596, -0.568, 0.177), 0.58, "热扩散率", MINT);
    r.rack(0.21, format!("对数幅比 {:.3}", log), GOLD);
}

fn contact(r: &mut Rig, f: &Frame, p: &[f32], t: f32, g: &Gallery) {
    let focus = g.probe == 1;
    let apart = t == 0. && g.probe == 2;
    for (j, sign) in [-1., 1.].into_iter().enumerate() {
        let temperature = f.readings[j].1 as f32;
        let k = ((temperature - 300.) / 200.).clamp(0., 1.);
        let metal = u32::from_be_bytes([0, (54. + 201. * k) as u8, 134, (235. - 178. * k) as u8]);
        let block = vec3(sign * (if apart { 0.354 } else { 0.268 }), -0.249, 0.);
        r.block(block, vec3(0.535, 0.39, 0.362), metal);
        for a in [-0.157, 0.157] {
            r.rod(
                block + vec3(a, -0.08, 0.181),
                block + vec3(a, -0.08, 0.207),
                0.018,
                WHITE,
            );
        }
        r.label(
            block + vec3(0., 0.082, 0.21),
            0.48,
            format!("{temperature:.1} K"),
            WHITE,
        );
        let origin = vec3(0.734 * sign, 0., 0.);
        let ds = f.readings[3 + j].1 as f32;
        bar(
            r,
            origin,
            Y * ds * 0.011,
            0.079,
            if j == 0 { PINK } else { BLUE },
        );
        r.line(origin - 0.087 * X, origin + 0.087 * X, WHITE);
    }
    for &(a, b, c) in &f.lines {
        if a[1] > 0. {
            let stamp = |q| {
                let v = point(q);
                vec3(
                    -0.8 + (v.x + 0.8) * t / 60.,
                    v.y + if focus {
                        if c == PINK { 0.043 } else { -0.043 }
                    } else {
                        0.
                    },
                    0.,
                )
            };
            r.line(stamp(a), stamp(b), c);
        }
    }
    r.block(vec3(0., -0.482, 0.), vec3(1.235, 0.067, 0.414), SLATE);
    if !apart {
        r.line(vec3(0., -0.421, 0.193), vec3(0., -0.069, 0.193), WHITE);
    }
    if t == 0. {
        let handle = vec3(if apart { 0.411 } else { 0.294 }, -0.334, 0.255);
        r.socket(handle, Panel::Probe(if apart { 0 } else { 2 }), MINT);
    }
    for j in 0..=6 {
        let a = vec3(-0.8 + j as f32 * 1.6 / 6., 0.064, 0.06);
        r.line(a, a + Y * 0.023, WHITE);
    }
    r.rack(0.155, "0–60 s · 每格 10 s", WHITE);
    r.rack(
        0.009,
        format!("温差 {:.4} K", f.readings[0].1 - f.readings[1].1),
        WHITE,
    );
    let flux = if apart { 0. } else { f.readings[2].1 as f32 };
    r.arrow(
        vec3(-0.224, -0.012, 0.192),
        vec3(-0.224 + flux * 0.0001, -0.012, 0.192),
        0.013,
        GOLD,
    );
    r.dial(vec3(0., -0.336, 0.251), 0, p[0] * TAU / 30., GOLD);
    r.handle(vec3(-0.423, -0.34, 0.254), 1, PINK);
    r.label(
        vec3(0., 0.594, 0.08),
        1.59,
        "冷热端温度 / K     两侧熵变 / J/K",
        WHITE,
    );
    r.label(
        vec3(0., -0.595, 0.13),
        1.6,
        if apart {
            "点右块青环贴合 · 读数为接触初值"
        } else if t == 0. {
            "调热导 · 右块青环分离再贴合"
        } else {
            "拖中央接触热导 · 调左块初温"
        },
        GOLD,
    );
    r.rack(0.312, format!("总熵变 {:.4} J/K", f.readings[5].1), MINT);
}

fn melt(r: &mut Rig, f: &Frame, p: &[f32], t: f32, recorded: u64) {
    let center = vec3(-0.52, 0., 0.);
    let fraction = f.readings[1].1 as f32;
    let h = fraction * 0.9;
    let depth = 0.06 + 0.379 * p[2];
    cage(r, center, vec3(0.271, 0.46, 0.234));
    for (start, height, col) in [(0., h, MINT), (h, 0.90 - h, BLUE)] {
        if height > 0.0001 {
            r.block(
                center + vec3(0., start + 0.5 * height - 0.45, 0.5 * depth - 0.22),
                vec3(0.483, height, depth),
                col,
            );
        }
    }
    let front = center + vec3(0., h - 0.45, 0.245);
    r.line(front - X * 0.271, front + X * 0.271, GOLD);
    let latch = center + vec3(0.27, 0.416, 0.297);
    r.handle(latch, 0, GOLD);
    r.rod(latch - Z * 0.064, latch - Z * 0.031, 0.029, GOLD);
    let transition = 300000. * p[0] / p[1];
    let tick = (transition / 0.6).ceil() as u64;
    if tick <= recorded {
        super::tile(
            r.b,
            1.08,
            -0.077,
            1.08,
            format!("定位平台终点 {transition:.1} s"),
            Some(Panel::Locate(tick)),
            GOLD,
        );
    }
    r.handle(center + vec3(-0.27, 0.418, 0.294), 2, WHITE);
    r.block(center - Y * 0.513, vec3(0.65, 0.078, 0.489), COPPER);
    r.dial(
        center + vec3(0.213, -0.489, 0.266),
        1,
        p[1] / 200. * TAU,
        PINK,
    );
    for &(a, b, c) in &f.lines {
        if a[0] >= 0. {
            let graph = |u| {
                let p = point(u);
                vec3(
                    p.x,
                    -0.42 + (p.y + 0.42) * if c == PINK { 0.89 } else { 1. },
                    p.z,
                )
            };
            r.line(graph(a), graph(b), c);
        }
    }
    let x = 0.05 + t * 0.0011;
    r.line(vec3(x, -0.46, 0.017), vec3(x, 0.47, 0.017), WHITE);
    if recorded > 0 {
        r.socket(vec3(x, 0.444, 0.127), Panel::Probe(4000), GOLD);
    }
    r.label(vec3(-0.507, 0.602, 0.136), 0.814, "剖面仅示意质量比", WHITE);
    r.label(vec3(0.427, 0.6, 0.133), 0.887, "液相分数 0–1", MINT);
    r.label(
        vec3(0.427, -0.528, 0.133),
        0.887,
        "温度 / K · 0–720 s",
        PINK,
    );
    r.rack(0.23, format!("升温 {:.1} J", f.readings[3].1), PINK);
    r.rack(0.089, "金环调质量 · 左上拖剖面", GOLD);
}
