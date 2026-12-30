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
    r.handle(car - Y * 0.064 + Z * 0.103, 0, GOLD);
    let mut prev = at(0., 0.);
    for (j, p) in [
        prev,
        at(f.readings[7].1 as f32, 2.),
        at(f.readings[8].1 as f32, 0.),
    ]
    .into_iter()
    .enumerate()
    {
        r.line(prev + Z * 0.051, p + Z * 0.051, GOLD);
        r.tube(p + Z * 0.051, p + Z * 0.056, 0.023, 0.018, WHITE);
        if travel > 0.1 {
            r.label(p + Z * 0.065 + Y * 0.062, 0.1, format!("{}", j + 1), WHITE);
        }
        prev = p;
    }
    r.ball(at(x, h) + Z * 0.06, 0.023, MINT);
    let cabin = vec3(-0.78, -0.493, 0.);
    r.rod(cabin, cabin + Y * 0.294, 0.004, GOLD);
    for y in [0., 0.294] {
        r.block(cabin + Y * y, vec3(0.133, 0.021, 0.079), BLUE);
    }
    r.ball(cabin + Y * (h * 0.147) + Z * 0.048, 0.022, MINT);
    watch(
        r,
        vec3(-0.53, -0.343, 0.),
        f.readings[2].1 as f32 * TAU / 4.,
        MINT,
    );
    r.label(
        vec3(-0.341, -0.533, 0.),
        0.819,
        format!("车载钟 {:.3} ns", f.readings[2].1),
        MINT,
    );
    // Time-slice and reception overlays retain their original event coordinates.
    for &(a, b, c) in &f.lines {
        if a[0] > 0. && b[0] > 0. {
            r.line(point(a), point(b), c);
        }
    }
    for &(q, rad, c) in &f.balls[2..] {
        r.ball(point(q), rad as f32, c);
    }
    let rail = point(f.handles[1].0);
    r.handle(rail + Z * 0.147, 2, BLUE);
    let cam = point(f.handles[2].0);
    r.rod(cam, cam - Y * 0.192, 0.009, PINK);
    camera(r, cam - Y * 0.192 + Z * 0.072);
    r.label(vec3(0.48, -0.55, 0.), 0.87, "x  /  ct  (光纳秒)", WHITE);
    r.rack(0.087, "拖车厢改速 · 拖粉色相机", WHITE);
    r.rack(
        -0.051,
        format!("车内双闪差  {:+.3} ns", f.readings[4].1 - f.readings[3].1),
        BLUE,
    );
    r.rack(
        -0.186,
        format!(
            "左收 {:.2}  右收 {:.2} ns",
            f.readings[5].1, f.readings[6].1
        ),
        GOLD,
    );
    r.rack(-0.322, "实心发射 / 空环接收", WHITE);
}

fn exposure(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    // A uniform zoom fits both past light rays and simultaneous stamps.
    let far = f
        .balls
        .iter()
        .map(|(q, _, _)| q[0].abs() as f32)
        .fold(0., f32::max);
    let scale = (0.794 / far.max(0.01)).min(8.);
    let at = |v| point(v) * vec3(scale, 1., 1.) - Y * 0.075;
    let camera_pos = at(f.balls[0].0);
    camera(r, camera_pos);
    for &(a, b, col) in &f.lines {
        if col == MINT {
            r.rod(at(a), at(b), 0.022, col);
        } else {
            r.line(at(a), at(b), col);
        }
    }
    for j in [1, 3] {
        let flash = at(f.balls[j].0);
        let stamp = at(f.balls[j + 1].0);
        r.ball(flash, 0.029, GOLD);
        r.rod(stamp, stamp + Y * 0.091, 0.017, STEEL);
        r.block(stamp + Y * 0.106, vec3(0.068, 0.03, 0.12), MINT);
    }
    r.handle(at(f.balls[4].0) + Y * 0.106 + Z * 0.075, 0, MINT);
    r.block(Y * 0.286 - Z * 0.057, vec3(1.87, 0.043, 0.124), SLATE);
    r.label(
        vec3(0., -0.537, 0.),
        1.56,
        "拖镜头改变曝光 · 青色等时尺",
        WHITE,
    );
    r.rack(0.347, format!("曝光角宽  {:.4} rad", f.readings[3].1), GOLD);
    r.rack(0.197, "金点为不同发射时刻", GOLD);
    r.rack(0.047, "两枚印章记录同一时刻", MINT);
    r.rack(-0.122, "移动相机不改变坐标长度", BLUE);
}

fn pulses(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let beta = g.runs[&66].params[0] as f32;
    for &(a, b, c) in &f.lines {
        if c == GOLD {
            r.rod(point(a), point(b), 0.008, GOLD);
        } else {
            r.line(point(a), point(b), c);
        }
    }
    let source = point(f.balls[0].0);
    let receiver = point(f.balls[1].0);
    r.rod(source - X * 0.124, source, 0.044, STEEL);
    r.tube(source - X * 0.014, source, 0.08, 0.061, GOLD);
    r.ball(source, 0.026, GOLD);
    r.rod(receiver - Y * 0.19, receiver + Y * 0.19, 0.011, STEEL);
    r.block(receiver - Y * 0.19, vec3(0.165, 0.04, 0.105), SLATE);
    r.ball(receiver, 0.036, MINT);
    let end = receiver + Y * 0.192 + X * (0.3 * beta);
    r.arrow(receiver + Y * 0.192, end, 0.009, MINT);
    r.handle(end + Z * 0.044, 0, MINT);
    r.block(vec3(0., -0.512, -0.031), vec3(1.63, 0.1, 0.039), SLATE);
    for j in 0..=10 {
        let q = vec3(-0.74 + 0.16 * j as f32, -0.543, 0.);
        r.line(q, q + Y * 0.036, WHITE);
    }
    r.label(
        vec3(-0.02, 0.541, 0.),
        1.66,
        "拖接收站速度箭头 · 蓝色波前",
        BLUE,
    );
    r.rack(0.44, format!("已接收 {:.0} 个波峰", f.readings[4].1), GOLD);
    r.rack(0.299, "接收钟每格 1 ns", WHITE);
    r.rack(0.158, "反向验证 · 波源频率不变", BLUE);
}

fn twins(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    for &(a, b, c) in &f.lines {
        r.rod(
            point(a),
            point(b),
            if c == MINT || c == GOLD { 0.011 } else { 0.005 },
            c,
        );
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
    let t = f.readings[4].1 as f32;
    let traveller = point(f.balls[f.balls.len() - 2].0);
    let assigned = vec3(-0.5, -0.55 + 0.11 * t, 0.);
    r.line(assigned, traveller, WHITE);
    r.label(vec3(-0.747, 0.421, 0.), 0.327, "ct / 光年", WHITE);
    r.rack(0.43, "拖折点改速度 · 钟面单位年", WHITE);
    r.rack(0.28, format!("收到地球  {:.3} 年", f.readings[2].1), BLUE);
    r.rack(0.13, format!("收到旅行  {:.3} 年", f.readings[3].1), PINK);
    r.rack(-0.02, format!("远处赋时  {t:.3} 年"), WHITE);
    r.rack(-0.17, "折点赋时跳变，固有钟连续", GOLD);
}

fn tides(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let pose = glam::Quat::from_rotation_x(-0.33) * glam::Quat::from_rotation_y(0.50);
    let at = |p| pose * point(p);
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
    for d in [X, Y, Z] {
        r.rod(pose * d * (-0.41), pose * d * 0.41, 0.003, STEEL);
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
            q.with_y(-0.51) - Z * 0.12,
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
        1.295,
        "视界 1 rs · 仅限外部静止钟",
        PINK,
    );
    let ratio = f.readings[0].1 as f32;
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
    shelf.rack(0.063, "拖两只钟交换位置核对倒数", MINT);
}

fn lens(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let pose = glam::Quat::from_rotation_y(0.81);
    let at = |v| pose * point(v) * 0.82 - X * 0.15;
    for &(a, b, c) in &f.lines {
        r.line(at(a), at(b), c);
    }
    for &(q, rad, c) in &f.balls {
        r.ball(at(q), rad as f32, c);
    }
    let zero = at([0.; 3]);
    let n = pose * Z;
    r.tube(zero - n * 0.007, zero + n * 0.007, 0.294, 0.282, STEEL);
    let source = at(f.balls[1].0);
    r.rod(source, source - Y * 0.22, 0.01, STEEL);
    r.handle(source - Y * 0.22 + Z * 0.038, 0, WHITE);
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
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        r.rod(a, b, 0.009, c);
        let orth = (a - b).cross(Z).normalize();
        for j in 1..=10 {
            let q = a.lerp(b, j as f32 / 10.);
            r.line(q - orth * 0.02, q + orth * 0.02, WHITE);
        }
        r.block(b, vec3(0.044, 0.044, 0.044), c);
    }
    r.handle(point(f.handles[0].0) + Z * 0.034, 0, GOLD);
    let p = &g.runs[&71].params;
    r.dial(vec3(-0.74, 0.35, 0.), 1, p[1] as f32 * TAU / 8., BLUE);
    r.label(vec3(-0.74, 0.51, 0.), 0.31, "偏振", BLUE);
    r.rack(0.216, format!("形变放大 {:.2e} 倍", p[2]), GOLD);
    r.rack(0.069, "拖金臂旋转正交尺", WHITE);
    r.rack(-0.082, "加偏振下转 45° 差分归零", BLUE);
}
