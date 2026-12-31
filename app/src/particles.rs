//! Spectrometer, decay counters and classical field instruments.
//! Lines and markers are sampled in model space. The rack only supplies
//! supports and scales, and never generates its own stochastic events.
use super::{rig::*, *};
use glam::Quat;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    if !(80..88).contains(&g.index) {
        return false;
    }
    let mut r = Rig::new(b, g.spin);
    let f = &g.frame;
    let run = &g.runs[&g.index];
    let p = &run.params;
    let at = |x, y| vec3(x, y, 0.);
    let trace = |r: &mut Rig| {
        for &(a, b, c) in &f.lines {
            r.line(point(a), point(b), c)
        }
        for &(a, d, c) in &f.balls {
            r.ball(point(a), d as f32, c)
        }
    };
    match g.index {
        80 => {
            let time = g.moment();
            let ready = time == run.clock.1;
            let u = time as f32 / run.clock.1 as f32;
            r.block(vec3(-0.88, 0., -0.09), vec3(0.06, 1.08, 0.12), STEEL);
            r.block(vec3(0.48, 0., -0.09), vec3(0.87, 0.61, 0.08), SLATE);
            r.block(vec3(0.48, 0., -0.041), vec3(0.83, 0.56, 0.035), INK);
            let inspector = (3..=12).contains(&g.probe).then_some(g.probe);
            let mut n = 2;
            for &(a, b, c) in &f.lines {
                let (a, b) = (point(a), point(b));
                if a.x > 0. {
                    n += 1;
                    let lit = ready && c == GOLD;
                    r.rod(
                        a,
                        b,
                        if lit { 0.009 } else { 0.003 },
                        if lit { GOLD } else { BLUE },
                    );
                    if inspector == Some(n) {
                        r.line(a - Z * 0.02, b - Z * 0.02, WHITE);
                        r.tube(b + Z * 0.013, b + Z * 0.018, 0.022, 0.015, WHITE);
                    }
                } else if a.y == b.y && a.z == 0. {
                    r.block((a + b) * 0.5, vec3(b.x - a.x, 0.008, 0.08), c);
                } else {
                    r.line(a + Z * 0.022, b + Z * 0.022, c);
                }
            }
            for &(a, j) in &f.handles {
                let grip = point(a) + X * (if j == 0 { -0.162 } else { 0.187 }) + Z * 0.085;
                r.block(grip, vec3(0.117, 0.046, 0.060), COPPER);
                r.handle(grip + Z * 0.04, j, GOLD);
                let label = grip + X * (if j == 0 { -0.179 } else { 0.199 }) + Z * 0.092;
                r.block(label - Z * 0.01, vec3(0.193, 0.073, 0.012), INK);
                r.label(label, 0.19, format!("n={}", p[j]), WHITE);
            }
            r.rod(
                vec3(-0.864, -0.295, 0.078),
                vec3(-0.053, -0.295, 0.078),
                0.011,
                STEEL,
            );
            let aperture = vec3(-0.016, -0.195, 0.083);
            r.tube(
                aperture - X * 0.02,
                aperture + X * 0.054,
                0.048,
                0.031,
                if ready { GOLD } else { STEEL },
            );
            let scope = vec3(-0.713 + 0.568 * u, -0.195, 0.083);
            r.tube(
                scope - X * 0.123,
                scope + X * 0.111,
                0.059,
                0.043,
                if ready { MINT } else { COPPER },
            );
            r.rod(scope, scope - Y * 0.105, 0.016, STEEL);
            if run.tick > 0 {
                r.socket(scope + Z * 0.082, Probe(4000), MINT);
            }
            r.label(
                vec3(-0.467, -0.403, 0.111),
                0.803,
                if ready {
                    "已对准 · 左拖离窗"
                } else {
                    "播放移镜 · 回看时可拖"
                },
                MINT,
            );
            for j in 0..=20 {
                let a = at(0.1 + 0.0385 * j as f32, -0.27);
                r.line(a, a + Y * if j % 5 == 0 { 0.04 } else { 0.016 }, WHITE);
            }
            let wavelength = |n: f64| model::lab::hep::hydrogen_nm(n, p[1]);
            for i in [3., 12.] {
                r.label(
                    at(if i == 12. { 0.16 } else { 0.82 }, 0.342),
                    0.378,
                    format!("{:.1} nm", wavelength(i)),
                    WHITE,
                );
            }
            for i in 3..=12 {
                let pos = vec3(
                    0.151 + ((i - 3) % 5) as f32 * 0.165,
                    -0.406 - 0.108 * ((i - 3) / 5) as f32,
                    0.043,
                );
                r.b.tiles.push(Tile {
                    at: r.map(pos),
                    width: 0.132,
                    height: 0.086,
                    text: i.to_string(),
                    action: Some(Probe(i)),
                    color: if Some(i) == inspector { MINT } else { WHITE },
                });
            }
            r.rack(0.263, "横轴 · 真空波长向右增大", BLUE);
            r.rack(
                0.13,
                if p[1] == 1. {
                    "紫外区 · 伪彩"
                } else {
                    "高阶线向短波聚集"
                },
                WHITE,
            );
            r.rack(
                -0.007,
                format!("模型线 {:.2} nm", sample(f, "真空波长").unwrap()),
                GOLD,
            );
            r.rack(
                -0.152,
                if let Some(i) = inspector {
                    format!("核对 {i}→{}  {:.2} nm", p[1], wavelength(i as f64))
                } else {
                    "选窗下级号定位参考线".to_owned()
                },
                WHITE,
            );
        }
        81 => {
            let o = at(-0.51, 0.);
            for s in [-1., 1.] {
                let a = o + Y * s * 0.19;
                r.rod(
                    a - Z * 0.17,
                    a - Z * 0.085,
                    0.112,
                    if s < 0. { PINK } else { BLUE },
                );
                r.block(a - Z * 0.19, vec3(0.39, 0.11, 0.06), STEEL)
            }
            r.block(o - X * 0.18 - Z * 0.19, vec3(0.06, 0.49, 0.07), STEEL);
            r.tube(o - Z * 0.02, o + Z * 0.02, 0.405, 0.389, STEEL);
            r.ball(o, 0.066, GOLD);
            let lens = point(f.handles[1].0) + Z * 0.11;
            let axis = (lens - o - Z * 0.11).normalize();
            r.tube(lens - axis * 0.1, lens + axis * 0.04, 0.059, 0.036, COPPER);
            r.handle(lens + Z * 0.07, 1, MINT);
            r.dial(vec3(-0.84, -0.43, 0.12), 0, p[0] as f32 * 10., GOLD);
            r.label(vec3(-0.45, -0.46, 0.12), 0.48, "磁场 / 转镜筒", GOLD);
            r.rack(0.13, "中央 π · 两侧 σ 分量", WHITE);
            r.rod(lens, lens + axis * 0.114, 0.013, STEEL);
            let phase = g.moment() as f64 * run.clock.0 / run.clock.1 as f64;
            let mut other = p.clone();
            other[1] = if p[1] < std::f64::consts::FRAC_PI_4 {
                std::f64::consts::FRAC_PI_2
            } else {
                0.
            };
            let comparison = model::lab::hep::solve(2, &other, phase, run.seed);
            for (row, data) in [f, &comparison].into_iter().enumerate() {
                let base = 0.027 - row as f32 * 0.31;
                let map = |a| {
                    let point = point(a);
                    vec3(point.x, base + (point.y + 0.4) * 0.476, 0.)
                };
                r.block(
                    vec3(0.47, base + 0.087, -0.05),
                    vec3(0.95, 0.225, 0.045),
                    INK,
                );
                for &(a, b, c) in &data.lines {
                    if c == BLUE {
                        r.line(map(a), map(b), if row == 0 { MINT } else { PINK });
                    } else if row == 0 {
                        r.line(point(a), point(b), c);
                    }
                }
                r.ball(map(data.balls[1].0), 0.012, GOLD);
            }
            for k in -1..=1 {
                let y = 0.40 + k as f32 * sample(f, "频移").unwrap() as f32 * 3.1e-11;
                r.rod(
                    at(0.19, y),
                    at(0.74, y),
                    0.011,
                    if k == 0 { MINT } else { GOLD },
                );
            }
            r.handle(vec3(0.817, -0.473, 0.119), 2, WHITE);
            r.label(at(0.388, -0.467), 0.731, "±5.5 GHz   拖环调宽", WHITE);
            r.rack(
                -0.027,
                format!(
                    "上窗  {:.0}°   下窗对照  {:.0}°",
                    p[1].to_degrees(),
                    other[1].to_degrees()
                ),
                MINT,
            );
            r.rack(-0.174, "同磁场、同谱宽 · 峰强示意", PINK);
        }
        82 => {
            r.block(vec3(-0.53, 0., -0.05), vec3(0.86, 0.85, 0.07), SLATE);
            for k in 0..=16 {
                let d = k as f32 * 0.05;
                r.line(at(-0.935 + d, -0.395), at(-0.935 + d, 0.405), STEEL);
                r.line(at(-0.935, -0.395 + d), at(-0.135, 0.405 - 0.8 + d), STEEL)
            }
            r.block(vec3(0.50, 0., -0.07), vec3(0.92, 1.05, 0.05), INK);
            trace(&mut r);
            r.dial(vec3(-0.84, -0.53, 0.1), 0, p[0] as f32, GOLD);
            r.handle(vec3(0.09, 0.5, 0.07), 1, MINT);
            r.label(at(-0.53, 0.51), 0.9, "阵列示例 256 / 4096", WHITE);
            if let Some(t) = sample(f, "首个寿命") {
                r.rack(-0.20, format!("阵列 1 号 {:.3} μs", t * 1e6), GOLD);
                let at = (t * run.clock.1 as f64 / run.clock.0).ceil() as u64;
                r.socket(vec3(-0.91, 0.38, 0.08), Locate(at), GOLD);
            } else {
                r.rack(-0.20, "阵列 1 号尚未衰变", WHITE);
            }
            if let Some(v) = sample(f, "半对数斜率") {
                r.rack(-0.36, format!("半对数斜率 {:.3e} /s", v), MINT);
            }
            r.rack(0.24, "存活率  /  时间 0–6 μs", MINT);
            r.rack(0.10, "蓝线 95% 近似区间", BLUE);
            r.rack(-0.04, "金线为指数模型", GOLD);
            r.rack(
                0.377,
                if p[1] == 0. {
                    "固有时钟 · 阵列共用种子"
                } else {
                    "实验室钟 · 同组寿命样本"
                },
                WHITE,
            );
        }
        83 | 84 => {
            let hist = g.index == 84;
            let o = if hist { at(-0.49, 0.) } else { Vec3::ZERO };
            if hist {
                for d in [X, Y, Z] {
                    r.rod(o - d * 0.39, o + d * 0.39, 0.004, STEEL)
                }
            } else {
                // This display is a px-pz plane. Put the reference axes on
                // its backplate and leave the origin clear for short arrows.
                for d in [X, -X, Y, -Y] {
                    let back = o - Z * 0.057;
                    r.rod(back + d * 0.104, back + d * 0.39, 0.003, STEEL);
                }
            }
            r.tube(o - Z * 0.07, o - Z * 0.04, 0.413, 0.4, SLATE);
            r.ball(o, if hist { 0.013 } else { 0.009 }, WHITE);
            // The parent moves along +x. In the two-body exercise the
            // transverse component is z. Show the x-z plane face-on.
            let vectors = if hist {
                Quat::IDENTITY
            } else {
                Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
            };
            let split = hist && g.probe == 31;
            // Only occupied bins have selectors. Distribute them over two
            // rows below the chart, independently of the physical bin width.
            let occupied = f
                .lines
                .iter()
                .filter(|(a, b, _)| a[0] > 0. && b[1] > a[1])
                .count();
            let mut slot_id = 0;
            let vertical = if p[1] <= 5. { 0.0105 } else { 0.021 };
            for &(a, b, c) in &f.lines {
                let u = point(a);
                let v = point(b);
                if u == o {
                    let sign = if c == GOLD { 1. } else { -1. };
                    let start = if split { o + Y * 0.19 * sign } else { o };
                    let end = start + vectors * (v - o) * if split { 0.47 } else { 1. };
                    r.arrow(start, end, if hist { 0.009 } else { 0.007 }, c);
                    if hist {
                        let label = vec3(-0.49, 0.392 * sign, 0.219);
                        r.line(end, label - Y * sign * 0.053, c);
                        r.label(label, 0.179, if c == GOLD { "μ+" } else { "μ−" }, WHITE)
                    }
                } else if hist && v.y > u.y {
                    let count = ((v.y - u.y) * sample(f, "总数").unwrap() as f32).round();
                    let h = count * vertical;
                    let u = u.with_y(-0.19);
                    let bin = 1 + (((u.x - 0.09) / 0.8) * p[1] as f32).floor() as u16;
                    r.block(
                        u + Y * (h / 2.),
                        vec3(0.70 / p[1] as f32, h, 0.11),
                        if g.probe == bin { GOLD } else { c },
                    );
                    let offset = if occupied <= 1 {
                        0.5
                    } else {
                        slot_id as f32 / (occupied - 1) as f32
                    };
                    let slot = vec3(
                        0.172 + 0.649 * offset,
                        -0.329 - 0.144 * (slot_id % 2) as f32,
                        0.091,
                    );
                    r.line(u + Z * 0.041, slot - Z * 0.034, STEEL);
                    let at = r.map(slot);
                    r.b.tiles.push(Tile {
                        at,
                        width: 0.112,
                        height: 0.086,
                        text: format!("{bin}"),
                        action: Some(Probe(bin)),
                        color: if g.probe == bin { GOLD } else { WHITE },
                    });
                    let label = u + Y * (h + 0.057) + Z * 0.068;
                    r.label(label, 0.12, format!("{count}"), WHITE);
                    slot_id += 1;
                }
            }
            if hist {
                let shelf = vec3(-0.492, -0.551, 0.134);
                r.block(shelf, vec3(0.738, 0.073, 0.088), SLATE);
                for j in 0..5 {
                    let record = shelf + X * (0.113 * (j as f32 - 2.));
                    r.block(record + Y * 0.04, vec3(0.096, 0.08, 0.023), STEEL);
                    for side in [-1., 1.] {
                        let q = record + X * side * 0.023 + Y * 0.049 + Z * 0.021;
                        r.line(
                            q - Y * 0.014,
                            q + Y * 0.014,
                            if side > 0. { MINT } else { GOLD },
                        );
                    }
                }
                if sample(f, "重建质量").is_some() {
                    r.socket(shelf + Z * 0.089, Probe(if split { 32 } else { 31 }), GOLD);
                }
                r.block(vec3(0.49, 0., -0.12), vec3(0.90, 1.0, 0.06), INK);
                r.line(at(0.072, -0.194), at(0.91, -0.194), STEEL);
                r.handle(vec3(0.486, -0.605, 0.092), 1, BLUE);
                r.label(vec3(0.747, -0.594, 0.066), 0.29, "分箱", BLUE);
                r.rack(
                    -0.45,
                    if g.moment() == 0 {
                        "先按单步载入一对"
                    } else if sample(f, "重建质量").is_none() {
                        "点柱下箱号选择已入选事例"
                    } else if split {
                        "再点架上金圈合并 · 只对准动量"
                    } else {
                        "点架上金圈取对 · 点箱号轮换"
                    },
                    MINT,
                );
                r.dial(vec3(-0.86, 0.44, 0.13), 0, p[0] as f32 * 3., MINT);
                r.dial(vec3(-0.15, 0.44, 0.13), 3, p[3] as f32 * 0.2, GOLD);
                r.label(at(0.49, 0.56), 0.87, "合成事例 70–110 GeV", WHITE);
                for k in 0..=4 {
                    r.label(
                        at(0.09 + k as f32 * 0.2, 0.418),
                        0.178,
                        format!("{}", 70 + 10 * k),
                        WHITE,
                    );
                }
                if let Some(m) = sample(f, "重建质量") {
                    r.rack(0.10, format!("事例 {:.0}   质量 {m:.2} GeV", p[3]), WHITE);
                    for (j, who) in ["一", "二"].iter().enumerate() {
                        let a = ["能量", "横向", "竖向", "纵向"]
                            .map(|k| sample(f, &format!("{k}{who}")).unwrap());
                        r.rack(
                            -0.04 - 0.134 * j as f32,
                            format!(
                                "{}  {:.1}  {:.1}  {:.1}  {:.1}",
                                if j == 0 { "μ+" } else { "μ−" },
                                a[0],
                                a[1],
                                a[2],
                                a[3]
                            ),
                            if j == 0 { GOLD } else { MINT },
                        );
                    }
                    r.rack(-0.33, "E  /  px  /  py  /  pz   GeV", WHITE);
                }
            } else {
                r.label(at(-0.79, 0.18), 0.32, "母质量", GOLD);
                r.label(at(0.79, 0.18), 0.32, "换系", BLUE);
                if let Some(m) = sample(f, "重建质量") {
                    r.rack(0.15, format!("重建质量 {m:.3} GeV"), WHITE);
                    let e = sample(f, "能量一").unwrap() + sample(f, "能量二").unwrap();
                    r.rack(0., format!("总能量 {e:.3} GeV"), MINT);
                    let mut y = -0.14;
                    for k in ["横向", "竖向", "纵向"] {
                        let total = sample(f, &format!("{k}一")).unwrap()
                            + sample(f, &format!("{k}二")).unwrap();
                        r.rack(y, format!("{k}和 {total:+.3} GeV"), GOLD);
                        y -= 0.124;
                    }
                }
                r.dial(at(-0.79, 0.), 0, p[0] as f32, GOLD);
                r.dial(at(0.79, 0.), 1, p[1] as f32 * 3., BLUE);
                if f.handles.len() > 1 {
                    let target = vectors * point(f.handles[1].0);
                    r.handle(target + Z * 0.066, 2, MINT);
                    let (u, v) = (vectors * point(f.lines[0].1), vectors * point(f.lines[1].1));
                    if u.length() > 0.00001 && v.length() > 0.00001 {
                        r.rack(
                            -0.491,
                            format!("动量夹角 {:.2}°", u.angle_between(v).to_degrees()),
                            MINT,
                        );
                    }
                    let mut x = -0.52;
                    for (name, c) in [("能量一", GOLD), ("能量二", MINT)] {
                        let w = sample(f, name).unwrap() as f32 * 0.085;
                        r.block(at(x + w / 2., -0.51), vec3(w, 0.065, 0.09), c);
                        x += w;
                    }
                }
                r.label(at(0., 0.53), 1.43, "右 +px / 上 +pz · 下方两子能量", WHITE);
            }
        }
        85 => {
            let cut = g.probe == 1;
            for z in [-0.32, 0.32] {
                for x in [-0.94, 0.10] {
                    r.rod(vec3(x, -0.44, z), vec3(x, 0.49, z), 0.013, STEEL)
                }
                r.rod(vec3(-0.94, -0.44, z), vec3(0.10, -0.44, z), 0.015, STEEL)
            }
            for &(a, b, c) in &f.lines {
                if a[1] == 0.28 && a[0] > 0.1 {
                    r.rod(point(a), point(b), 0.009, c);
                    if c == GOLD {
                        r.ball(point(b), 0.012, GOLD);
                    }
                } else if a[0] <= 0.11 && a[2] == b[2] && a[0] != b[0] {
                    if !cut || a[2] <= 0. {
                        let tilt = Quat::from_rotation_x(0.255);
                        r.line(
                            tilt * point(a),
                            tilt * point(b),
                            if a[2] == 0. { MINT } else { 0x345680 },
                        );
                    }
                } else {
                    r.line(point(a), point(b), c)
                }
            }
            for &(a, d, c) in &f.balls {
                r.ball(point(a), d as f32, c)
            }
            r.dial(vec3(-0.78, -0.27, 0.36), 0, p[0] as f32 * 2., GOLD);
            let packet = f.lines[2 * 64 + 32].0;
            let knob = vec3(-0.42, 0.29 * packet[1] as f32, 0.379);
            r.rod(point(packet), knob, 0.006, STEEL);
            r.handle(knob + Z * 0.036, 2, MINT);
            let mode = point(f.handles[0].0).with_y(0.052) + Z * 0.103;
            r.line(mode, point(f.handles[0].0), STEEL);
            r.handle(mode, 1, WHITE);
            r.socket(vec3(-0.128, -0.269, 0.386), Probe(u16::from(!cut)), GOLD);
            r.label(
                at(0.54, 0.583),
                0.81,
                format!("k = ±{}  /  截断 {}", p[1], p[2]),
                WHITE,
            );
            let origin = at(0.54, -0.26);
            r.line(origin - X * 0.27, origin + X * 0.27, STEEL);
            r.line(origin - Y * 0.247, origin + Y * 0.241, STEEL);
            r.label(origin + X * 0.328, 0.122, "q", WHITE);
            r.label(origin - Y * 0.29, 0.32, "q′/ω", WHITE);
            r.rack(0.196, "青环调扰动带宽 · 金环切面", MINT);
            r.rack(
                0.053,
                if cut {
                    "已移开前层 · 中央为实场"
                } else {
                    "周期盒 · 各深度为平行截面"
                },
                BLUE,
            );
            r.rack(-0.105, "白环选模 · 金柱为正负伙伴", GOLD);
            r.rack(-0.27, "相图横轴振幅，纵轴导数 / ω", WHITE);
            r.rack(
                -0.412,
                if p[1] > p[2] {
                    "所选模式在重构截止之外"
                } else {
                    "经典振幅平方不代表概率"
                },
                BLUE,
            );
        }
        86 => {
            r.rod(-X * 0.92, X * 0.92, 0.018, SLATE);
            for &(a, b, c) in &f.lines {
                if c == WHITE {
                    r.rod(point(a), point(b), 0.011, c)
                } else if c == GOLD {
                    r.arrow(point(a), point(b), 0.007, c);
                } else {
                    r.rod(point(a), point(b), if c == PINK { 0.006 } else { 0.004 }, c);
                    r.b.beads.push((r.map(point(b)), 0.009, c));
                }
            }
            r.dial(vec3(-0.82, 0.4, 0.24), 0, p[0] as f32, MINT);
            for &(u, j) in f.handles.iter().take(2) {
                r.handle(point(u) + Z * 0.08, j, GOLD)
            }
            let t = g.moment() as f64 / 150.;
            // The measured length above remains linear in current. These
            // separate fixed glyphs encode direction only, including tiny J.
            for (j, key) in ["左流", "右流"].into_iter().enumerate() {
                let value = sample(f, key).unwrap();
                let direction = if value == 0. {
                    "0"
                } else if value > 0. {
                    "→"
                } else {
                    "←"
                };
                let label = if j == 0 { "左" } else { "右" };
                let x = f.handles[j].0[0] as f32 + if j == 0 { -0.084 } else { 0.084 };
                r.label(
                    vec3(x, -0.583, 0.044),
                    0.212,
                    format!("{label} {direction}"),
                    GOLD,
                );
            }
            let [q0, ..] = model::lab::hep::charge_window(p, 0.);
            let delta = sample(f, "局域荷").unwrap() - q0;
            // Integrate the two physical currents independently of Q(t).
            let mut integral = 0.;
            let at_t =
                |u: f64, q: f64| vec3(1.235 + u as f32 * 0.126, -0.51 + 0.016 * q as f32, 0.061);
            let mut prev = at_t(0., q0);
            for j in 0..96 {
                let (u, v) = (t * (j as f64 + 0.5) / 96., t * (j + 1) as f64 / 96.);
                let [_, left, right] = model::lab::hep::charge_window(p, u);
                integral += (left - right) * t / 96.;
                let pos = at_t(v, model::lab::hep::charge_window(p, v)[0]);
                r.b.lines.push((r.map(prev), r.map(pos), MINT));
                prev = pos;
            }
            r.line(at_t(0., 0.), at_t(8., 0.), STEEL);
            r.rack(0.204, "青色复场 · 粉色时间导数", MINT);
            r.rack(
                0.071,
                format!(
                    "左入 {:+.4}  右出 {:+.4}",
                    sample(f, "左流").unwrap(),
                    sample(f, "右流").unwrap()
                ),
                GOLD,
            );
            r.rack(-0.055, format!("净流入积分 {integral:+.4}"), WHITE);
            r.rack(-0.178, format!("局域荷变化 {delta:+.4}"), MINT);
            r.rack(-0.466, "局域荷 / 自然时间 0–8", BLUE);
        }
        87 => {
            let tilt = Quat::from_rotation_x(1.02);
            let map = |a| tilt * (point(a) * vec3(0.84, 0.87, 0.42 / 0.38)) + Y * 0.105;
            for (j, &(a, b, c)) in f.lines.iter().enumerate() {
                if a[2] > 0.14 && a[0].abs() < 0.31 {
                    continue;
                }
                let [u, v] = if j < 44 {
                    let z = map(f.handles[1].0);
                    [z, z]
                } else {
                    let (m, n, _) = f.lines[j - 44];
                    [map(m), map(n)]
                };
                r.quad(
                    [u, map(a), map(b), v],
                    if j % 2 == 0 { SLATE } else { STEEL },
                );
                r.line(
                    map(a) + Y * 0.006,
                    map(b) + Y * 0.006,
                    if p[0] == 1. { c } else { BLUE },
                )
            }
            let (s, c) = (p[3] as f32).sin_cos();
            let base = tilt * vec3(0., -0.38 * 0.87, 0.) + Y * 0.105;
            let radial = tilt * vec3(c, 0., s);
            let tangent = tilt * vec3(-s, 0., c);
            let foot = base + radial * (p[0].max(0.).sqrt() as f32 * 0.42);
            let mut conjugate = p.clone();
            conjugate[2] = 1. - p[2];
            let other = model::lab::hep::solve(8, &conjugate, g.moment() as f64 / 200., run.seed);
            let probes = if p[2] > 0.5 { [f, &other] } else { [&other, f] };
            for (j, probe) in probes.iter().enumerate() {
                let tip = map(probe.balls[0].0);
                let c = [GOLD, MINT][j];
                let dir = [radial, tangent][j];
                r.arrow(foot + Z * 0.065, foot + dir * 0.195 + Z * 0.065, 0.007, c);
                r.rod(tip, tip + Z * 0.112, 0.008, c);
                r.ball(tip + Z * 0.112, 0.021, c);
                r.rack(
                    -0.139 - j as f32 * 0.13,
                    format!(
                        "{} ΔV {:.6}",
                        ["径向", "切向"][j],
                        sample(probe, "势能增量").unwrap()
                    ),
                    c,
                );
            }
            let cap = foot.with_z(0.478) + Y * 0.073;
            r.rod(foot, cap, 0.008, COPPER);
            r.handle(cap + Z * 0.039, 3, WHITE);
            let origin = vec3(-0.746, -0.36, 0.131);
            for (axis, name) in [(X, "x"), (-Z, "y"), (Y, "V")] {
                let d = tilt * axis;
                r.arrow(origin, origin + d * 0.157, 0.005, WHITE);
                r.label(origin + d * 0.226, 0.116, name, WHITE);
            }
            r.dial(vec3(-0.78, 0.24, 0.14), 0, p[0] as f32 * 2., GOLD);
            r.dial(vec3(0.79, 0.24, 0.14), 2, p[2] as f32 * 1.57, BLUE);
            r.rack(
                0.01,
                format!(
                    "二次系数 {:+.3} · {}",
                    -2. * p[0] * p[1],
                    if p[0] > 0. { "环谷" } else { "单碗" }
                ),
                WHITE,
            );
            r.rack(-0.41, "x、y 为场分量 · V 势能密度", BLUE);
        }
        _ => unreachable!(),
    }
    true
}
