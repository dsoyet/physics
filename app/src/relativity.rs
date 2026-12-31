//! Instruments live in the student's bench space. Frame changes never move their eyes.
use super::{rig::*, *};
use std::f32::consts::TAU;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    let mut r = Rig::new(b, g.spin);
    match g.index {
        64 => clock(g, &mut r),
        65 => exposure(g, &mut r),
        66 => pulses(g, &mut r),
        67 => twins(g, &mut r),
        68 => tides(g, &mut r),
        69 => redshift(g, &mut r),
        70 => lens(g, &mut r),
        71 => strain(g, &mut r),
        _ => return false,
    }
    true
}

fn camera(r: &mut Rig, q: Vec3) {
    r.block(q, vec3(0.135, 0.085, 0.07), STEEL);
    r.rod(q, q + Z * 0.058, 0.031, INK);
    r.tube(q + Z * 0.056, q + Z * 0.061, 0.026, 0.021, PINK);
    r.handle(q + Z * 0.067, 1, PINK);
}
fn watch(r: &mut Rig, q: Vec3, phase: f32, c: u32) {
    r.rod(q - Z * 0.044, q, 0.092, SLATE);
    r.tube(q, q + Z * 0.006, 0.092, 0.081, c);
    for j in 0..12 {
        let (s, k) = (j as f32 * TAU / 12.).sin_cos();
        let d = X * k + Y * s;
        r.line(q + Z * 0.004 + d * 0.064, q + Z * 0.004 + d * 0.08, c);
    }
    let (s, k) = phase.sin_cos();
    r.rod(
        q + Z * 0.011,
        q + Z * 0.011 + 0.065 * (X * s + Y * k),
        0.006,
        WHITE,
    );
}

fn clock(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&64];
    let elevated = g.probe == 1;
    let loose = g.mounted & 2 != 0 || g.fitting.is_some_and(|(id, _)| id == 1);
    let x = f.readings[9].1 as f32;
    let h = f.readings[10].1 as f32;
    // Use the physical event positions and a matching bench scale on both axes.
    let travel = f.readings[8].1.abs() as f32;
    let zoom = (0.776 / travel.max(1.)).min(0.15);
    let at = |x: f32, y: f32| {
        vec3(
            -0.49 + zoom * (x - f.readings[8].1 as f32 * 0.5),
            0.17 + zoom * y,
            0.,
        )
    };
    let car = at(x, 0.);
    let centre = vec3(-0.48, 0.034, 0.);
    r.block(centre, vec3(1., 0.034, 0.182), SLATE);
    for j in -5..=5 {
        let t = centre + X * (0.092 * j as f32);
        r.block(t, vec3(0.017, 0.041, 0.204), STEEL);
    }
    r.block(car - Y * 0.055, vec3(0.223, 0.048, 0.152), COPPER);
    for j in [-1., 1.] {
        let q = car + X * 0.072 * j - Y * 0.092;
        r.rod(q - Z * 0.071, q + Z * 0.075, 0.027, STEEL);
    }
    r.rod(car - Z * 0.053, at(x, 2.) - Z * 0.053, 0.009, STEEL);
    for y in [0., 2.] {
        r.block(at(x, y) - Z * 0.015, vec3(0.145, 0.022, 0.097), BLUE);
    }
    r.handle(car - Y * 0.096 + Z * 0.103, 0, GOLD);
    let mut prev = at(0., 0.);
    for (j, p) in [
        prev,
        at(f.readings[7].1 as f32, 2.),
        at(f.readings[8].1 as f32, 0.),
    ]
    .into_iter()
    .enumerate()
    {
        let tick = (f.readings[0].1 * j as f64 * 120.).round() as u64;
        if tick <= g.runs[&64].tick && (travel > 0.1 || j == 1) {
            r.socket(
                p + Z * 0.103,
                Locate(tick),
                if tick == g.moment() { MINT } else { GOLD },
            );
        }
        r.line(prev + Z * 0.051, p + Z * 0.051, GOLD);
        r.tube(p + Z * 0.051, p + Z * 0.056, 0.023, 0.018, WHITE);
        if travel > 0.1 {
            let offset = if j == 1 {
                X * 0.153 + Y * 0.049
            } else {
                Y * 0.133
            };
            r.label(p + Z * 0.102 + offset, 0.1, format!("{}", j + 1), WHITE);
        }
        prev = p;
    }
    if !loose {
        r.ball(at(x, h) + Z * 0.06, 0.023, MINT);
    }
    let cabin = vec3(-0.78, -0.493, 0.);
    r.rod(cabin, cabin + Y * 0.294, 0.004, GOLD);
    for y in [0., 0.294] {
        r.block(cabin + Y * y, vec3(0.133, 0.021, 0.079), BLUE);
    }
    if run.tick == 0 && !g.playing {
        let tray = cabin + X * 0.235;
        r.block(tray - Y * 0.025, vec3(0.135, 0.024, 0.113), STEEL);
        r.tube(tray + Z * 0.049, tray + Z * 0.054, 0.039, 0.032, MINT);
        let grip = r.slide(g, 1, cabin + Z * 0.10, tray + Z * 0.10, MINT);
        r.ball(grip - Z * 0.052, 0.022, MINT);
        if !loose {
            r.socket(cabin + Y * 0.147 + Z * 0.089, Run, GOLD);
            r.label(cabin + Y * 0.147 - X * 0.146, 0.125, "发射", GOLD);
        }
        r.label(
            cabin - Y * 0.115,
            0.244,
            if loose { "插回" } else { "取光点" },
            MINT,
        );
    } else {
        r.ball(cabin + Y * (h * 0.147) + Z * 0.048, 0.022, MINT);
        // Move the existing event cursor; never create a second copy of this pulse.
        if run.tick > 0 {
            r.socket(cabin + Y * (h * 0.147) + Z * 0.123, Probe(4000), MINT);
        }
        r.label(cabin - Y * 0.107, 0.294, "拖光点", MINT);
    }
    for (pos, name) in [(0., "1/3"), (0.294, "2")] {
        r.tube(
            cabin + Y * pos + Z * 0.047,
            cabin + Y * pos + Z * 0.052,
            0.039,
            0.032,
            WHITE,
        );
        r.label(cabin + Y * pos - X * 0.185 + Z * 0.112, 0.15, name, WHITE);
    }
    watch(
        r,
        vec3(-0.53, -0.343, 0.),
        f.readings[2].1 as f32 * TAU / 4.,
        MINT,
    );
    r.label(
        vec3(-0.344, -0.607, 0.),
        0.586,
        format!("车载钟 {:.3} ns", f.readings[2].1),
        MINT,
    );
    // Pivot the space-time plane around the rail, preserving x and ct on the ruler.
    let chart = |a| {
        let u = point(a);
        let pivot = vec3(0.5, -0.22, 0.);
        pivot + glam::Quat::from_rotation_x(if elevated { 0. } else { -0.242 }) * (u - pivot)
    };
    for &(a, b, c) in &f.lines {
        if a[0] > 0. && b[0] > 0. {
            r.line(chart(a), chart(b), c);
        }
    }
    if let Some(old) = g.reference_at_cursor() {
        for &(a, b, c) in &old.lines {
            if a[0] > 0. && c == BLUE && a[2] == 0. {
                for j in 0..10 {
                    let pos = |n: f32| chart(a).lerp(chart(b), n * 0.05) - Z * 0.018;
                    r.line(pos(2. * j as f32), pos(2. * j as f32 + 1.), WHITE);
                }
            }
        }
    }
    let time = g.moment() as f32 / 120.;
    // The rack pivots on the upper shaft. Its three synchronized hands
    // rotate in the dial plane, including while the rack is being held.
    let hinge = vec3(-0.25, -0.104, -0.137);
    let grip = r.slide(
        g,
        0,
        vec3(-0.25, -0.464, 0.039),
        vec3(-0.25, -0.232, 0.291),
        GOLD,
    );
    let u = ((grip.y + 0.464) / 0.232).clamp(0., 1.);
    let pose = glam::Quat::from_rotation_x(-1.148 * u);
    let n = pose * Z;
    let up = pose * Y;
    let base = hinge - up * 0.36;
    r.rod(hinge - X * 0.089, hinge + X * 0.089, 0.018, COPPER);
    r.rod(hinge - Z * 0.034, base - Z * 0.034, 0.017, SLATE);
    r.rod(base - Z * 0.034, grip - Z * 0.025, 0.009, COPPER);
    for i in 0..3 {
        let pos = hinge - up * (0.059 + i as f32 * 0.117);
        r.tube(pos - n * 0.021, pos, 0.05, 0.04, STEEL);
        let (s, c) = (time * TAU / 10.).sin_cos();
        r.rod(pos, pos + 0.042 * (X * s + up * c), 0.005, GOLD);
        if u < 0.24 {
            r.label(pos + X * 0.135, 0.121, format!("S{}", i + 1), WHITE);
        }
    }
    r.label(
        vec3(-0.111, -0.474, 0.021),
        0.139,
        if u < 0.5 { "折起" } else { "展开" },
        GOLD,
    );
    for (j, name) in ["左闪", "右闪"].into_iter().enumerate() {
        let q = chart(f.balls[2 + j * if run.params[3] > 0.5 { 3 } else { 2 }].0);
        let on = g.probe == 2 + j as u16;
        let color = if on { GOLD } else { MINT };
        let at = q + X * if j == 0 { -0.095 } else { 0.095 } + Z * 0.145;
        r.line(q, at, color);
        r.socket(at, Probe(2 + j as u16), color);
        let badge = vec3(if j == 0 { 0.158 } else { 0.812 }, -0.557, 0.236);
        r.block(badge - Z * 0.018, vec3(0.292, 0.092, 0.019), INK);
        r.label(badge, 0.281, format!("{name} {}", j + 1), color);
    }
    for &(q, rad, c) in &f.balls[2..] {
        r.ball(chart(q), rad as f32, c);
    }
    let rail = chart(f.handles[1].0);
    r.handle(rail + Z * 0.147, 2, BLUE);
    let hinge = vec3(0.153, 0.575, 0.161);
    r.socket(hinge, Probe(u16::from(!elevated)), GOLD);
    r.label(
        hinge + X * 0.268,
        0.354,
        if elevated {
            "放下时空板"
        } else {
            "抬轨展板"
        },
        GOLD,
    );
    let cam = chart(f.handles[2].0);
    r.rod(cam, cam - Y * 0.192, 0.009, PINK);
    camera(r, cam - Y * 0.171 + Z * 0.135);
    let receiver = vec3(0.911, 0.575, 0.161);
    r.handle(receiver, 3, PINK);
    r.label(
        receiver - X * 0.174,
        0.166,
        if run.params[3] > 0.5 {
            "收开"
        } else {
            "收关"
        },
        PINK,
    );
    r.rack(
        -0.441,
        format!("站台 {:.2} ns · 竖直每格 1 光ns", time),
        WHITE,
    );
    r.rack(
        0.087,
        format!(
            "车内闪  左 {:+.2}  右 {:+.2} ns",
            f.readings[3].1, f.readings[4].1
        ),
        MINT,
    );
    r.rack(
        -0.051,
        format!("车内双闪差  {:+.3} ns", f.readings[4].1 - f.readings[3].1),
        BLUE,
    );
    r.rack(
        -0.186,
        if (2..=3).contains(&g.probe) {
            let j = g.probe as usize - 2;
            format!("选闪{} 站台 0 · 车内 {:+.2} ns", j + 1, f.readings[3 + j].1)
        } else if run.params[3] > 0.5 {
            format!(
                "左收 {:.2}  右收 {:.2} ns",
                f.readings[5].1, f.readings[6].1
            )
        } else {
            "接收层关闭 · 选左右发射点".to_owned()
        },
        GOLD,
    );
    if time + 1e-6 >= f.readings[0].1 as f32 {
        let ratio = 2_f64.hypot(f.readings[7].1) / f.readings[0].1;
        let car_time = f.readings[0].1 * (1. - run.params[0].powi(2)).sqrt();
        r.rack(
            -0.322,
            format!("光速 站 {ratio:.3} / 车 {:.3} c", 2. / car_time),
            WHITE,
        );
    } else {
        r.rack(
            -0.322,
            if loose {
                "插回光脉冲再发射"
            } else {
                "横 x 纵 ct · 实心发射 / 空环接收"
            },
            WHITE,
        );
    }
}

fn exposure(g: &Gallery, r: &mut Rig) {
    // All simultaneous coordinates are metres on a fixed scale. Draw the
    // optical rays separately as a pinhole angular projection: only directions
    // belong in that inset, not a rescaled version of the simultaneous rod.
    let f = &g.frame;
    let run = &g.runs[&65];
    let xcam = run.params[1] as f32;
    let camera_pos = vec3(xcam * 0.063, -0.369, 0.);
    camera(r, camera_pos);
    let at = |x: f32| vec3(x * 0.070, 0.311, 0.);
    let ct = 8. * g.moment() as f32 / 1200.;
    let beta = run.params[0] as f32;
    let half = 0.5 * f.readings[0].1 as f32;
    let stamped = g.probe == 1;
    let root = at(ct * beta);
    r.rod(root - X * half * 0.07, root + X * half * 0.07, 0.021, MINT);
    r.block(vec3(0., 0.207, -0.07), vec3(1.81, 0.102, 0.09), SLATE);
    for j in -12..=12 {
        let q = at(j as f32) - Y * 0.069;
        r.line(q, q - Y * if j % 5 == 0 { 0.067 } else { 0.03 }, WHITE);
        if j % 5 == 0 {
            r.label(q - Y * 0.121, 0.21, format!("{j}"), WHITE);
        }
    }
    for (j, sign) in [-1., 1.].into_iter().enumerate() {
        let stamp = at(beta * ct + sign * half);
        r.rod(stamp, stamp + Y * 0.10, 0.016, STEEL);
        r.block(stamp + Y * 0.102, vec3(0.068, 0.031, 0.081), MINT);
        if stamped {
            r.rod(stamp, stamp - Y * 0.129, 0.006, MINT);
            r.block(stamp - Y * 0.129, vec3(0.049, 0.021, 0.042), MINT);
        }
        let source = f.readings[j + 1].1 as f32 * beta + sign * half;
        let incident = vec3(source - xcam, 5., 0.).normalize();
        let emit = camera_pos + incident * 0.383;
        r.arrow(emit, camera_pos + incident * 0.067, 0.006, GOLD);
        r.ball(emit, 0.019, GOLD);
    }
    r.handle(root + X * (half * 0.07) + Y * 0.102 + Z * 0.068, 0, MINT);
    let latch = vec3(-0.783, 0.477, 0.133);
    r.socket(latch, Probe(u16::from(!stamped)), MINT);
    r.label(
        latch + X * 0.258,
        0.343,
        if stamped { "松开" } else { "双印同盖" },
        MINT,
    );
    r.label(
        vec3(0., -0.537, 0.),
        1.56,
        "下方投影仅示入射方向 · 拖针孔",
        WHITE,
    );
    r.rack(0.343, format!("曝光角宽  {:.4} rad", f.readings[3].1), GOLD);
    r.rack(0.205, "上尺每格 1 m · 等时坐标", MINT);
    r.rack(
        0.065,
        if stamped {
            format!("左右同刻 ct={ct:.2} m")
        } else {
            "选左上青圈同步盖章".into()
        },
        WHITE,
    );
    if let Some(old) = g.reference_at_cursor() {
        let center = ct * g.comparisons[&65].params[0] as f32;
        let h = 0.5 * old.readings[0].1 as f32;
        for sign in [-1., 1.] {
            let p = at(center + sign * h);
            r.line(p - X * 0.017 - Y * 0.035, p + X * 0.017 - Y * 0.035, PINK);
        }
        r.rack(
            -0.093,
            format!("A 粉印 · 角宽 {:.4} rad", old.readings[3].1),
            PINK,
        );
    }
    r.rack(-0.237, "移动针孔不改变坐标长度", BLUE);
}

fn pulses(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let beta = g.runs[&66].params[0];
    let separation = (2.4 + beta * g.moment() as f64 / 120.) > 1e-8;
    let group = f.readings[4].1 as usize;
    let run = &g.runs[&66];
    let archive = g.cursor.and_then(|_| run.frame(run.tick).ok());
    let recorded = archive.as_ref().unwrap_or(f);
    for (j, &(a, b, c)) in recorded.lines.iter().filter(|v| v.2 == GOLD).enumerate() {
        if c == GOLD {
            let group = j + 1;
            let tick = (((2.4 + group as f64 - 1.) / (1. - beta)) * 120. - 1e-8).ceil() as u64;
            let shade = if tick <= g.moment() { GOLD } else { STEEL };
            r.rod(point(a), point(b), 0.008, shade);
            if tick <= g.runs[&66].tick {
                let hot = point(b)
                    + Z * (0.1 + 0.009 * group as f32)
                    + Y * (0.041 + 0.091 * (group % 2) as f32);
                r.line(point(b), hot, shade);
                r.b.tiles.push(Tile {
                    at: r.map(hot),
                    width: 0.072,
                    height: 0.075,
                    text: format!("{group}"),
                    action: Some(Locate(tick)),
                    color: shade,
                });
            }
        }
    }
    for &(a, b, c) in &f.lines {
        if c != GOLD {
            r.line(point(a), point(b), c);
        }
    }
    let source = point(f.balls[0].0);
    let receiver = point(f.balls[1].0);
    r.rod(source - X * 0.124, source, 0.044, STEEL);
    r.tube(source - X * 0.014, source, 0.08, 0.061, GOLD);
    r.ball(source, 0.026, GOLD);
    r.rod(receiver - Y * 0.157, receiver + Y * 0.19, 0.011, STEEL);
    r.block(receiver - Y * 0.157, vec3(0.164, 0.036, 0.105), SLATE);
    r.ball(receiver, 0.036, MINT);
    let end = receiver + Y * 0.192 + X * (0.3 * beta as f32);
    r.arrow(receiver + Y * 0.192, end, 0.009, MINT);
    r.handle(end + Z * 0.044, 0, MINT);
    r.block(vec3(0.052, -0.512, -0.031), vec3(1.73, 0.1, 0.039), SLATE);
    for j in 0..=10 {
        let q = vec3(-0.74 + 0.16 * j as f32, -0.543, 0.);
        r.line(q, q + Y * 0.036, WHITE);
    }
    let time = (g.moment() as f64 / 120.).min(if beta < 0. { -2.4 / beta } else { 10. });
    for j in 0..=time.floor() as usize {
        let x = -0.58 + 0.12 * (time as f32 - j as f32);
        r.label(
            vec3(x, 0.336 + 0.086 * (j % 2) as f32, 0.276),
            0.116,
            format!("{}", j + 1),
            WHITE,
        );
    }
    r.label(
        vec3(-0.02, 0.542, 0.),
        1.66,
        "拖速度箭头 · 点金色收峰号回看",
        BLUE,
    );
    r.rack(0.441, format!("已接收 {group} 个波峰"), GOLD);
    r.rack(0.314, format!("发射钟 {:.3} ns", time), WHITE);
    r.rack(
        0.185,
        format!("接收钟 {:.3} ns", time * (1. - beta * beta).sqrt()),
        MINT,
    );
    r.rack(
        0.061,
        if separation {
            "接收钟尺 · 每格 1 ns"
        } else {
            "已相遇 · 运动与接收计数截止"
        },
        if separation { WHITE } else { PINK },
    );
    r.rack(
        -0.09,
        if group < 2 {
            "频率比为预测 · 等待第二峰"
        } else {
            "已锁存相邻波峰"
        },
        GOLD,
    );
    if group >= 2 {
        let shelf = vec3(1.321, -0.407, 0.072);
        let mut rack = Rig::new(r.b, 0.);
        rack.line(shelf, shelf + X * 0.91, WHITE);
        for k in 0..=4 {
            let q = shelf + X * 0.2275 * k as f32;
            rack.line(q - Y * 0.021, q + Y * 0.021, WHITE);
        }
        let marker = shelf + X * (0.455 * f.readings[1].1 as f32);
        rack.rod(marker - Y * 0.062, marker + Y * 0.062, 0.008, MINT);
        rack.rack(-0.41, "频率比谱尺 0 至 2", WHITE);
    }
}

fn twins(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let old = g.reference_at_cursor();
    if let Some(a) = old.as_ref() {
        for &(start, stop, c) in &a.lines[..3] {
            if c == GOLD {
                for j in 0..12 {
                    let q = |x: f32| point(start).lerp(point(stop), x / 24.) - Z * 0.017;
                    r.line(q(2. * j as f32), q(2. * j as f32 + 1.), WHITE);
                }
            }
        }
        r.rack(
            -0.34,
            format!("虚线 A · 钟差 {:.3} 年", a.readings[0].1 - a.readings[1].1),
            WHITE,
        );
    }
    for &(a, b, c) in &f.lines {
        if c == BLUE || c == PINK {
            let (src, dst) = if c == PINK {
                (point(b), point(a))
            } else {
                (point(a), point(b))
            };
            // Separate coincident segments in depth. Endpoints remain linked
            // to their actual emission and reception events by short stems.
            let lift = Z * if c == PINK { 0.126 } else { 0.203 };
            r.line(src, src + lift, c);
            r.line(dst, dst + lift, c);
            r.arrow(src + lift, dst + lift, 0.008, c);
            r.ball(src + lift, 0.015, c);
            r.tube(dst + lift, dst + lift + Z * 0.006, 0.029, 0.023, c);
        } else {
            r.rod(point(a), point(b), 0.011, c);
        }
    }
    for &(q, rad, c) in &f.balls {
        r.ball(point(q), rad as f32, c);
    }
    let turn = point(f.handles[0].0);
    r.block(turn, vec3(0.069, 0.064, 0.05), COPPER);
    r.handle(turn + Z * 0.038, 0, GOLD);
    for (j, c) in [MINT, GOLD].into_iter().enumerate() {
        let q = vec3(0.737, 0.27 - j as f32 * 0.483, 0.);
        let (label, t, _) = f.readings[j];
        watch(r, q, t as f32 * TAU / 10., c);
        r.label(q - Y * 0.159, 0.435, format!("{label} {t:.2}"), c);
    }
    for t in (0..=g.runs[&67].tick).step_by(240) {
        let q = vec3(-0.655, -0.55 + 0.11 * t as f32 / 120., 0.119);
        r.b.tiles.push(Tile {
            at: r.map(q),
            width: 0.109,
            height: 0.074,
            text: format!("{}", t / 120),
            action: Some(Locate(t)),
            color: BLUE,
        });
    }
    let t = f.readings[4].1 as f32;
    let traveller = point(f.balls[f.balls.len() - 2].0);
    if g.runs[&67].tick > 0 {
        r.socket(traveller + X * 0.116 + Z * 0.193, Probe(4000), WHITE);
        r.line(traveller, traveller + X * 0.116 + Z * 0.193, WHITE);
    }
    let assigned = vec3(-0.5, -0.55 + 0.11 * t, 0.);
    r.line(assigned, traveller, WHITE);
    r.label(vec3(-0.851, 0.061, 0.), 0.249, "ct 光年", WHITE);
    r.rack(0.43, "拖折点改速度 · 钟面单位年", WHITE);
    r.rack(0.28, format!("地→旅  收到 {:.3} 年", f.readings[2].1), BLUE);
    r.rack(0.13, format!("旅→地  收到 {:.3} 年", f.readings[3].1), PINK);
    r.rack(-0.02, format!("远处赋时  {t:.3} 年"), WHITE);
    r.rack(
        -0.17,
        format!("两钟差  {:.3} 年", f.readings[0].1 - f.readings[1].1),
        GOLD,
    );
    r.rack(-0.465, "点左列选收信年 · 拖白环回看", WHITE);
}

fn tides(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let pose = glam::Quat::from_rotation_x(-0.33) * glam::Quat::from_rotation_y(0.50);
    let radius = g.runs[&68].params[0];
    let old = g.reference_at_cursor();
    let a_radius = g.comparisons.get(&68).map_or(radius, |a| a.params[0]);
    let span = radius.max(a_radius).max(0.05);
    let at = |p| pose * point(p) * (radius / span) as f32;
    if let Some(a) = old.as_ref() {
        for (i, &(q, _, _)) in a.balls.iter().enumerate() {
            if i % 12 == 0 || (12..72).contains(&i) {
                r.b.beads.push((
                    r.map(pose * point(q) * (a_radius / span) as f32),
                    0.007,
                    WHITE,
                ));
            }
        }
        r.label(
            vec3(0., -0.571, 0.122),
            1.015,
            format!("同尺白点 A · 初半径 {:.2} mm", a_radius * 1000.),
            WHITE,
        );
    }
    for (j, &(a, b, c)) in f.lines.iter().enumerate() {
        if (j < 12 || j >= 72) && j % 12 != 0 {
            continue;
        }
        let q = at(a);
        r.b.beads.push((r.map(q), 0.014, MINT));
        if j % 3 == 0 {
            r.arrow(q, at(b), 0.004, c);
        }
    }
    r.ball(Vec3::ZERO, 0.034, WHITE);
    let colors = [PINK, BLUE, MINT];
    for (j, (a, b)) in [(0, 72), (36, 42), (39, 45)].into_iter().enumerate() {
        let u = at(f.balls[a].0);
        let v = at(f.balls[b].0);
        r.rod(u, v, 0.004, colors[j]);
        let name = ["径", "横", "深"][j];
        let tag = [
            vec3(0.493, -0.236, 0.16),
            vec3(-0.365, 0.368, 0.18),
            vec3(0.384, 0.371, 0.19),
        ][j];
        r.line(u, tag - Y * 0.047, colors[j]);
        r.label(tag, 0.15, name, colors[j]);
        let length = u.distance(v) as f64 * span / 0.38;
        let delta = 2. * radius * f.readings[j].1;
        r.rack(
            -0.109 - j as f32 * 0.137,
            format!("{name} {:.2} mm  {delta:+.3e} m/s²", length * 1000.),
            colors[j],
        );
    }
    for sign in [-1., 1.] {
        let q = X * 0.59 * sign;
        r.block(q, vec3(0.03, 0.99, 0.13), STEEL);
        r.block(q - Y * 0.508, vec3(0.209, 0.066, 0.28), SLATE);
        r.block(Y * 0.47 * sign, vec3(1.17, 0.019, 0.107), SLATE);
    }
    let p = &g.runs[&68].params;
    r.dial(X * 0.76, 0, p[0] as f32 * TAU * 10., GOLD);
    r.dial(X * (-0.76), 1, p[1] as f32 * TAU / 4., BLUE);
    r.label(vec3(0.76, 0.173, 0.), 0.30, "缩放", GOLD);
    r.label(vec3(-0.76, 0.173, 0.), 0.30, "场型", BLUE);
    r.rack(0.345, "白球锁定 · 金色相对加速度", WHITE);
    r.rack(
        0.195,
        if p[1] == 0. {
            "均匀场 · 相对加速度为零"
        } else {
            "点质量 · 径向拉伸"
        },
        GOLD,
    );
    if p[1] != 0. {
        r.rack(
            0.045,
            format!("径向 / 横向  {:.4}", f.readings[0].1 / f.readings[1].1),
            MINT,
        );
    }
}

fn redshift(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    for (j, &(q, name)) in f.handles.iter().enumerate() {
        let q = point(q);
        let c = [GOLD, MINT][j];
        r.rod(
            q.with_y(-0.33) - Z * 0.12,
            q.with_y(0.565) - Z * 0.12,
            0.02,
            STEEL,
        );
        r.block(q - Y * 0.116, vec3(0.312, 0.026, 0.213), SLATE);
        watch(r, q, f.readings[2 + j].1 as f32 * TAU, c);
        r.handle(q + Z * 0.033, name, c);
        r.label(
            q + X * if j == 0 { -0.264 } else { 0.264 },
            0.236,
            if j == 0 { "发射" } else { "接收" },
            c,
        );
    }
    for &(q, rad, col) in &f.balls {
        r.b.beads.push((r.map(point(q)), rad as f32, col));
    }
    let y = -0.39;
    r.line(vec3(-0.79, y, 0.), vec3(0.79, y, 0.), PINK);
    r.label(
        vec3(0., -0.53, 0.),
        1.635,
        "视界 1 rs · 到下限 1.25 rs 间距放大",
        PINK,
    );
    let ratio = f.readings[0].1 as f32;
    let below = g.runs[&69].params.iter().any(|&v| v <= 1.25);
    // Consecutive crest intervals in local proper seconds for a unit-frequency
    // emitter. The shared zero is a phase origin, not a quoted time of flight.
    for (j, period) in [1., f.readings[1].1].into_iter().enumerate() {
        let origin = vec3(-0.815 + j as f32 * 0.914, -0.603, 0.036);
        r.line(origin, origin + X * 0.724, STEEL);
        let span = f.readings[j + 2].1;
        for i in 0..=(span / period).floor() as i32 {
            let q = origin + X * 0.12 * (i as f64 * period) as f32;
            r.line(q - Y * 0.016, q + Y * 0.017, [GOLD, MINT][j]);
        }
    }
    let mut shelf = Rig::new(r.b, 0.);
    let spec = |k: f32| vec3(1.31 + 0.36 * k, 0.214, 0.069);
    shelf.block(spec(1.12), vec3(1.11, 0.158, 0.033), SLATE);
    for (v, c) in [(1., WHITE), (ratio, if ratio > 1. { BLUE } else { PINK })] {
        let p = spec(v) + Z * 0.025;
        shelf.rod(p - Y * 0.064, p + Y * 0.064, 0.009, c);
    }
    if let Some(old) = g.comparisons.get(&69).and_then(|a| a.frame(0).ok()) {
        let p = spec(old.readings[0].1 as f32) + Z * 0.031;
        for i in -2..=2 {
            let q = p + Y * i as f32 * 0.028;
            shelf.line(q - Y * 0.01, q + Y * 0.01, GOLD);
        }
    }
    shelf.rack(0.413, "谱线  白为本地，虚线为 A", WHITE);
    for j in 0..=4 {
        let q = spec(j as f32 * 0.5) + Z * 0.024;
        shelf.line(q - Y * 0.057, q - Y * 0.019, WHITE);
    }
    shelf.rack(0.063, "频率比向右增大 · 每格 0.5", MINT);
    shelf.rack(
        -0.079,
        format!("发射峰隔 1 s · 接收 {:.4} s", f.readings[1].1),
        BLUE,
    );
    shelf.rack(
        -0.22,
        if below {
            "已到安全下限 1.25 rs · 禁入视界"
        } else {
            "下方相位尺 · 各地固有秒"
        },
        if below { PINK } else { WHITE },
    );
    if below {
        shelf.rack(-0.365, "1 rs 处不存在悬停钟 · 已拦截", PINK);
    }
}

fn lens(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let pose = glam::Quat::from_rotation_x(-0.54) * glam::Quat::from_rotation_y(0.81);
    let at = |v| pose * point(v) * 0.82 - X * 0.15;
    for &(a, b, c) in &f.lines {
        if matches!(g.probe, 1 | 2) && c == if g.probe == 1 { MINT } else { PINK } {
            r.rod(at(a), at(b), 0.008, c);
        } else {
            r.line(at(a), at(b), c);
        }
    }
    for &(q, rad, c) in &f.balls {
        r.ball(at(q), rad as f32, c);
    }
    let zero = at([0.; 3]);
    let n = pose * Z;
    r.tube(zero - n * 0.007, zero + n * 0.007, 0.294, 0.282, STEEL);
    let source = at(f.balls[1].0);
    let lever = source - X * 0.135 - Y * 0.118;
    r.rod(source, lever, 0.01, STEEL);
    r.handle(lever + Z * 0.061, 0, WHITE);
    let observer = at([0., 0., 0.51]);
    r.label(observer + Y * 0.09, 0.24, "观测点", WHITE);
    r.tube(
        observer - Z * 0.014,
        observer + Z * 0.014,
        0.044,
        0.028,
        STEEL,
    );
    let sky = vec3(0.654, 0.194, if g.probe == 3 { 0.336 } else { 0.048 });
    let lift = vec3(0.445, -0.195, 0.181);
    r.socket(lift, Probe(if g.probe == 3 { 0 } else { 3 }), BLUE);
    r.label(lift - Y * 0.138, 0.239, "托起", BLUE);
    if let Some(old) = g.reference_at_cursor() {
        let phi = g.comparisons[&70].params[1] as f32;
        let axis = glam::Quat::from_rotation_z(phi) * X;
        if old.readings.len() == 1 {
            r.tube(sky - Z * 0.036, sky - Z * 0.029, 0.124, 0.116, WHITE);
        } else {
            for &(_, value, _) in &old.readings {
                let center = sky + axis * value as f32 * 0.12;
                r.tube(center - Z * 0.017, center - Z * 0.009, 0.038, 0.031, WHITE);
            }
        }
        r.rack(-0.194, "像面白环为 A 同刻参照", WHITE);
    }
    r.tube(sky - Z * 0.008, sky, 0.125, 0.118, STEEL);
    let az = g.runs[&70].params[1] as f32;
    let unit = glam::Quat::from_rotation_z(az) * X;
    for j in -2..=2 {
        let q = sky + unit * j as f32 * 0.12;
        r.line(q - Y * 0.019, q + Y * 0.019, STEEL);
    }
    r.line(sky - unit * 0.25, sky + unit * 0.25, STEEL);
    if f.readings.len() == 1 {
        r.tube(sky, sky + Z * 0.009, 0.124, 0.116, MINT);
    } else {
        for j in 0..2 {
            let q = sky + unit * 0.12 * f.readings[j].1 as f32;
            let c = [MINT, PINK][j];
            r.ball(q, 0.02, c);
            r.socket(q + Z * 0.035, Probe(j as u16 + 1), c);
        }
    }
    r.rack(-0.041, "点像斑选光束 · 每格 1 θE", WHITE);
    r.dial(
        vec3(0.676, -0.24, 0.),
        1,
        g.runs[&70].params[1] as f32,
        GOLD,
    );
    r.label(vec3(0.674, -0.4, 0.), 0.348, "转像面", GOLD);
    r.label(
        vec3(-0.16, 0.566, 0.),
        1.40,
        "拖背景星下端 · 镜面光路示意",
        WHITE,
    );
    if f.readings.len() == 1 {
        r.rack(0.287, "轴上成环 · 线宽不代表亮度", MINT);
    } else {
        r.rack(
            0.287,
            format!("两像坐标积  {:.3}", f.readings[0].1 * f.readings[1].1),
            MINT,
        );
        r.rack(
            0.14,
            format!("和  {:.3} θE", f.readings[0].1 + f.readings[1].1),
            GOLD,
        );
    }
}

fn strain(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    for &(q, rad, col) in &f.balls {
        r.b.beads.push((r.map(point(q)), rad as f32, col));
    }
    r.ball(Vec3::ZERO, 0.033, STEEL);
    let lift = Z * if g.probe == 1 { 0.142 } else { 0. };
    for (i, &(a, b, c)) in f.lines.iter().enumerate() {
        let (a, b) = (point(a) + lift, point(b) + lift);
        if g.probe == 1 {
            r.line(b, b - lift, WHITE);
        }
        let orth = (a - b).cross(Z).normalize();
        r.label(
            a.lerp(b, 0.58) + Z * 0.041 + orth * 0.098,
            0.121,
            if i == 0 { "一" } else { "二" },
            c,
        );
        r.rod(a, b, 0.009, c);
        for j in 1..=10 {
            let q = a.lerp(b, j as f32 / 10.);
            r.line(q - orth * 0.02, q + orth * 0.02, WHITE);
        }
        r.block(b, vec3(0.044, 0.044, 0.044), c);
    }
    r.handle(point(f.handles[0].0) + Z * 0.034 + lift, 0, GOLD);
    r.socket(lift + Z * 0.067, Probe(u16::from(g.probe != 1)), WHITE);
    let p = &g.runs[&71].params;
    r.dial(vec3(-0.74, 0.35, 0.), 1, p[1] as f32 * TAU / 8., BLUE);
    r.label(
        vec3(-0.74, 0.51, 0.),
        0.33,
        if p[1] == 0. { "加偏振" } else { "叉偏振" },
        BLUE,
    );
    r.rack(0.216, format!("形变放大 {:.2e} 倍", p[2]), GOLD);
    r.rack(0.069, "点中心拾尺，拖金臂旋转", WHITE);
    r.rack(-0.082, "原始差分 ±1e-21  /  0–20 ms", BLUE);
    if let Some(old) = g.reference_at_cursor() {
        for &(a, b, _) in &old.lines {
            for j in 0..5 {
                let part = |k: f32| point(a).lerp(point(b), k / 10.) - Z * 0.011;
                r.line(part(2. * j as f32), part(2. * j as f32 + 1.), WHITE);
            }
        }
    }
    let mut rack = Rig::new(r.b, 0.);
    let origin = vec3(1.23, -0.418, 0.082);
    rack.line(origin, origin + X * 1.014, STEEL);
    let plot = |u: f32| {
        origin + X * u + Y * 0.134 * (model::lab::rel::difference(p, u as f64 * 0.02) * 1e21) as f32
    };
    for i in 0..100 {
        rack.line(plot(i as f32 * 0.01), plot((i + 1) as f32 * 0.01), MINT);
    }
    rack.ball(plot(g.moment() as f32 / 1200.), 0.015, GOLD);
}
