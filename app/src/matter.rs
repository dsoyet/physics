//! Condensed matter. Direct and reciprocal coordinates use separate scales.
use super::{rig::*, *};
use glam::Quat;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    let mut r = Rig::new(b, g.spin);
    match g.index {
        72 => bragg(g, &mut r),
        73 => structure(g, &mut r),
        74 | 75 => chain(g, &mut r),
        76 => band(g, &mut r),
        77 => hall(g, &mut r),
        78 => ssh(g, &mut r),
        79 => haldane(g, &mut r),
        _ => return false,
    }
    true
}

fn bragg(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&72].params;
    let center = -X * 0.53;
    let pose = Quat::from_rotation_z(p[2] as f32);
    r.rod(center - Y * 0.437, center - Y * 0.204, 0.026, STEEL);
    r.block(center - Y * 0.462, vec3(0.39, 0.057, 0.271), SLATE);
    r.tube(center - Z * 0.208, center - Z * 0.184, 0.269, 0.247, STEEL);
    for &(a, b, c) in &f.lines {
        if a[0] < 0. && c == BLUE {
            r.rod(point(a), point(b), 0.005, STEEL);
        } else if a[0] > 0. && c == GOLD {
            r.arrow(point(a), point(b), 0.006, GOLD);
        } else {
            r.line(point(a), point(b), c);
        }
    }
    for &(q, rad, c) in &f.balls {
        if c == WHITE {
            r.b.beads.push((r.map(point(q)), 0.012, WHITE));
        } else {
            r.ball(point(q), rad as f32, c);
        }
    }
    let marker = point(f.handles[0].0);
    r.handle(marker + Z * 0.045, 0, MINT);
    let lever = center + pose * X * 0.295;
    r.rod(lever - Z * 0.19, lever + Z * 0.104, 0.012, COPPER);
    r.handle(lever + Z * 0.138, 2, GOLD);
    let end = point(f.handles[2].0);
    r.handle(end + Z * 0.168, 1, WHITE);
    r.label(vec3(-0.49, 0.542, 0.), 0.86, "晶体  /  正空间", MINT);
    r.label(vec3(0.443, 0.542, 0.), 0.8, "倒点阵与球面", BLUE);
    r.rack(0.205, "拖绿色晶面或转动铜柄", WHITE);
    r.rack(0.071, format!("面距 {:.3} nm", p[0] * 1e9), MINT);
    let residual = sample(f, "布拉格残差").unwrap();
    r.rack(-0.073, format!("布拉格残差 {residual:+.4}"), GOLD);
    r.rack(
        -0.217,
        if residual.abs() < 1e-8 {
            "探测屏命中一级亮斑"
        } else {
            "未满足一级衍射条件"
        },
        WHITE,
    );
}

fn structure(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&73].params;
    let center = point(f.handles[0].0);
    let pose = Quat::from_rotation_x(-0.24) * Quat::from_rotation_y(0.36);
    let at = |q| center + pose * (point(q) - center);
    for &(a, b, c) in &f.lines {
        if a[0] < 0. {
            r.rod(at(a), at(b), 0.006, STEEL);
        } else if a[1] == -0.57 {
            r.rod(point(a), point(b), 0.033, c);
        } else {
            r.arrow(point(a), point(b), 0.008, c);
        }
    }
    for &(q, rad, c) in &f.balls {
        r.ball(if q[0] < 0. { at(q) } else { point(q) }, rad as f32, c);
    }
    r.handle(center + Z * 0.108, 0, GOLD);
    r.handle(point(f.handles[1].0) + Z * 0.084, 1, WHITE);
    r.label(center - Y * 0.47, 0.814, "拖中心改变散射因子", GOLD);
    r.label(vec3(0.38, 0.536, 0.), 0.87, "复振幅 · 粉色合量", PINK);
    r.rack(
        0.329,
        if p[1] == 0. {
            "100 · 反向叠加"
        } else {
            "110 · 同向叠加"
        },
        WHITE,
    );
    r.rack(0.18, "拖相量端切换反射", WHITE);
    r.rack(
        0.031,
        if p[0] == 1. {
            "同种原子，100 峰消失"
        } else {
            "因子不同，100 峰可恢复"
        },
        MINT,
    );
    r.rack(-0.119, "双柱  左 100 / 右 110", BLUE);
}

// Pair the solver's actual neighboring displacements with a continuous coil.
fn spring(r: &mut Rig, a: Vec3, b: Vec3, radius: f32) {
    let axis = (b - a).normalize();
    let v = axis.cross(Z);
    let at = |t: f32| {
        let (s, c) = (t * 4. * std::f32::consts::TAU).sin_cos();
        a.lerp(b, t) + (Z * s + v * c) * radius
    };
    for k in 0..24 {
        r.line(at(k as f32 / 24.), at((k + 1) as f32 / 24.), STEEL);
    }
}

fn chain(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let two = g.index == 75;
    let count = if two { 16 } else { 48 };
    for pair in f.balls[..count].windows(2) {
        spring(
            r,
            point(pair[0].0),
            point(pair[1].0),
            if two { 0.011 } else { 0.005 },
        );
    }
    for (j, &(p, rad, c)) in f.balls.iter().enumerate() {
        if !two && j < count && c == MINT {
            r.b.beads.push((r.map(point(p)), rad as f32 * 0.88, c));
        } else {
            r.ball(point(p), rad as f32, c);
        }
    }
    for &(a, b, c) in &f.lines {
        if two && a[1] == 0.32 {
            r.arrow(point(a), point(b), 0.004, c);
        } else {
            r.line(point(a), point(b), c);
        }
    }
    for &(q, j) in &f.handles {
        if two && j == 2 {
            continue;
        }
        if !two && j == 1 {
            // The phase crest and selected atom coincide at release. The
            // suspended probe must remain independently grabbable.
            let tip = point(q) + Z * 0.127;
            r.rod(point(q), tip, 0.005, GOLD);
            r.handle(tip + Z * 0.018, j, WHITE);
        } else {
            r.handle(point(q) + Z * 0.056, j, if j == 0 { GOLD } else { WHITE });
        }
    }
    r.block(vec3(0., -0.241, -0.047), vec3(1.76, 0.637, 0.027), INK);
    r.line(vec3(-0.8, -0.52, 0.), vec3(0.8, -0.52, 0.), STEEL);
    r.line(vec3(-0.8, -0.52, 0.), vec3(-0.8, 0.07, 0.), STEEL);
    r.label(
        vec3(0.02, -0.636, 0.),
        1.341,
        "波矢 k  /  0 至 π rad/m",
        BLUE,
    );
    if two {
        let p = &g.runs[&75].params;
        r.dial(vec3(0.75, 0.504, 0.), 2, p[2] as f32 * 1.57, BLUE);
        let com = -0.9 + 0.12 * (p[0] / (p[0] + 1.) + f.readings[2].1);
        r.rod(
            vec3(com as f32, 0.137, 0.),
            vec3(com as f32, 0.188, 0.),
            0.006,
            WHITE,
        );
        r.label(
            vec3(-0.218, 0.525, 0.),
            1.25,
            "拖黄色原子调质量 · 拨盘换支",
            WHITE,
        );
        r.rack(0.21, format!("光学支 {:.3} rad/s", f.readings[3].1), GOLD);
        r.rack(0.06, format!("声学支 {:.3} rad/s", f.readings[4].1), BLUE);
        r.rack(-0.09, "白线标首胞质心", WHITE);
        r.rack(-0.24, "区中心光学模质心不动", MINT);
    } else {
        r.label(
            vec3(0., 0.547, 0.),
            1.601,
            "拖格点取样 · 拖色散游标调波矢",
            WHITE,
        );
        r.rack(0.323, "金标包络中心，粉标波峰", WHITE);
        r.rack(0.17, format!("探针位移  {:.4} m", f.readings[3].1), GOLD);
        r.rack(0.014, "切线斜率表示群速", BLUE);
        r.rack(-0.14, "区边界包络停，原子仍振动", MINT);
    }
}

fn band(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    r.tube(
        vec3(-0.51, 0., -0.05),
        vec3(-0.51, 0., -0.029),
        0.343,
        0.301,
        SLATE,
    );
    for &(p, rad, c) in &f.balls {
        r.b.beads.push((r.map(point(p)), rad as f32 * 0.88, c));
    }
    for &(a, b, c) in &f.lines {
        if c == PINK {
            r.rod(point(a), point(b), 0.011, c);
        } else if a[0] < 0. && b[0] < 0. {
            r.arrow(point(a), point(b), 0.004, c);
        } else {
            r.line(point(a), point(b), c);
        }
    }
    let p = &g.runs[&76].params;
    r.dial(vec3(-0.53, -0.502, 0.), 0, p[0] as f32 * 4.71, GOLD);
    r.handle(point(f.handles[0].0) + Z * 0.114, 4, WHITE);
    let window = point(f.handles[2].0);
    r.block(
        window - Z * 0.021,
        vec3(0.68, p[3] as f32 * 0.44, 0.019),
        SLATE,
    );
    r.handle(window + Z * 0.047, 2, MINT);
    r.label(vec3(-0.52, 0.53, 0.), 0.921, "格点相位 · 下方调跃迁", GOLD);
    r.label(vec3(0.44, 0.566, 0.), 0.80, "能窗 / 态密度", MINT);
    r.rack(-0.043, "拖格点选态，右拖动能窗", WHITE);
    r.rack(-0.18, format!("窗态密度 {:.3} /eV", f.readings[3].1), MINT);
    r.rack(-0.32, "每箱 0.2 eV · 积分归一", PINK);
}

fn hall(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&77].params;
    let pose = Quat::from_rotation_x(-0.46);
    let at = |v| pose * point(v);
    r.oriented(
        -X * 0.475 - pose * Z * 0.02,
        X * 0.443,
        pose * Y * 0.258,
        pose * Z * 0.014,
        SLATE,
    );
    for &(a, b, c) in &f.lines {
        match c {
            WHITE => r.arrow(at(a), at(b), 0.005, c),
            GOLD => r.arrow(at(a), at(b), 0.009, c),
            BLUE => r.line(at(a), at(b), c),
            _ => r.line(point(a), point(b), c),
        }
    }
    for &(q, rad, c) in &f.balls {
        if c == WHITE {
            r.ball(point(q), rad as f32, c);
        } else {
            r.b.beads.push((r.map(at(q)), rad as f32 * 0.88, c));
        }
    }
    for side in [-1., 1.] {
        let probe = pose * Y * 0.26 * side - X * 0.413;
        let meter = vec3(-0.389, side * 0.413, 0.116);
        r.rod(probe, meter, 0.011, COPPER);
        r.block(meter, vec3(0.08, 0.041, 0.076), STEEL);
    }
    r.dial(vec3(-0.761, 0.467, 0.), 0, p[0] as f32 * 2.35, GOLD);
    r.handle(at(f.handles[1].0) + Z * 0.093, 2, BLUE);
    r.label(vec3(0.493, 0.514, 0.), 0.928, "电压 V / 磁场 T", MINT);
    r.rack(0.09, "拖金盘转磁场 · 拖蓝柄换载流子", WHITE);
    r.rack(
        -0.043,
        if p[2] == 0. {
            "电子运动与电流反向"
        } else {
            "空穴表示缺占态"
        },
        BLUE,
    );
    r.rack(-0.178, format!("接线零偏  {:.1} μV", p[3] * 1e6), GOLD);
    r.rack(-0.315, "青线当前，粉线反号对照", MINT);
}

fn weights(r: &mut Rig, a: Vec3, b: Vec3) {
    if b.y > a.y {
        r.block((a + b) * 0.5, vec3(0.044, b.y - a.y, 0.067), GOLD);
    }
    r.line(a - Z * 0.051, a + Z * 0.051, WHITE);
}

fn ssh(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&78].params;
    for &(q, rad, c) in &f.balls {
        r.b.beads.push((r.map(point(q)), rad as f32 * 0.95, c));
    }
    for &(a, b, c) in &f.lines {
        if a[1] == -0.57 {
            weights(r, point(a), point(b));
        } else if a[0] < 0. && b[0] < 0. && point(a).distance(point(b)) > 0.065 {
            r.rod(
                point(a),
                point(b),
                if c == MINT {
                    0.007
                } else {
                    0.007 * p[0] as f32
                },
                c,
            );
        } else if a[0] == 0.77 {
            r.rod(point(a), point(b), if c == GOLD { 0.009 } else { 0.003 }, c);
            if c == GOLD {
                r.handle(point(a) + X * 0.06 + Z * 0.021, 2, WHITE);
            }
        } else {
            r.line(point(a), point(b), c);
        }
    }
    r.handle(point(f.handles[0].0) - Y * 0.04 + Z * 0.057, 1, WHITE);
    r.handle(point(f.handles[1].0) + Y * 0.04 + Z * 0.057, 0, GOLD);
    r.label(vec3(-0.536, 0.573, 0.), 0.847, "下剪上调 · 胞间金键", GOLD);
    r.label(vec3(0.235, 0.557, 0.), 0.729, "复平面 q(k)", MINT);
    r.rack(0.178, "拖谱线选态 · 下方格点权重", WHITE);
    r.rack(
        0.026,
        format!("边界权重 {:.4}", sample(f, "边界权重").unwrap()),
        GOLD,
    );
    r.rack(
        -0.123,
        if sample(f, "绕数").is_none() {
            "绕数未定义 · 体隙闭合"
        } else if p[0] > 1. {
            "轨迹包围原点"
        } else {
            "轨迹不包围原点"
        },
        PINK,
    );
    r.rack(-0.275, "手征对称，端接固定", BLUE);
}

fn haldane(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&79].params;
    let pose = Quat::from_rotation_x(0.78);
    let at = |v| pose * point(v) + Y * 0.128;
    let side = 0.73 / p[2] as f32;
    r.oriented(
        at([-0.50, 0.1, -0.027]),
        X * 0.451,
        pose * Y * 0.003,
        pose * Z * 0.467,
        SLATE,
    );
    for &(a, b, c) in &f.lines {
        if a[1] == -0.57 {
            weights(r, point(a), point(b));
        } else if a[0] < 0. {
            let d = b[1] as f32 - 0.1;
            r.oriented(
                (at(a) + at(b)) * 0.5,
                X * side * 0.5,
                pose * Y * (0.003 + d.abs() * 0.5),
                pose * Z * side * 0.5,
                c,
            );
        } else {
            r.line(point(a), point(b), c);
        }
    }
    for &(q, rad, c) in &f.balls {
        if c == BLUE {
            r.b.beads.push((r.map(at(q)), 0.009, c));
        } else {
            r.ball(if c == MINT { point(q) } else { at(q) }, rad as f32, c);
        }
    }
    r.dial(vec3(-0.47, -0.265, 0.131), 0, p[0] as f32, GOLD);
    r.handle(point(f.handles[1].0) + Z * 0.067, 3, MINT);
    r.dial(vec3(0.784, -0.287, 0.), 4, p[4] as f32 * 0.327, GOLD);
    r.label(
        vec3(-0.474, 0.611, 0.),
        0.93,
        "面元通量 ±0.35 rad 限幅",
        BLUE,
    );
    r.label(vec3(0.485, 0.595, 0.), 0.879, "条带谱 · 边界态金色", GOLD);
    r.rack(-0.04, "左盘改相位，右盘选条带态", WHITE);
    r.rack(
        -0.18,
        format!("边界权重 {:.4}", sample(f, "边界权重").unwrap()),
        MINT,
    );
    r.rack(
        -0.314,
        if let Some(v) = sample(f, "陈数") {
            format!("下带陈数  {v:+.3}")
        } else {
            "谷点闭隙 · 陈数未定义".into()
        },
        GOLD,
    );
}
