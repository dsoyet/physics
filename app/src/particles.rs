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
            r.block(vec3(-0.88, 0., -0.09), vec3(0.06, 1.08, 0.12), STEEL);
            r.block(vec3(0.48, 0., -0.09), vec3(0.87, 0.64, 0.08), SLATE);
            r.block(vec3(0.48, 0., -0.041), vec3(0.83, 0.56, 0.035), INK);
            for &(a, b, c) in &f.lines {
                let u = point(a);
                let v = point(b);
                if a[0] > 0. {
                    r.rod(u, v, if c == GOLD { 0.009 } else { 0.003 }, c)
                } else if a[1] == b[1] && a[2] == 0. {
                    r.block((u + v) * 0.5, vec3(v.x - u.x, 0.008, 0.08), c)
                } else {
                    r.line(u, v, c)
                }
            }
            for &(a, j) in &f.handles {
                let grip = point(a) + X * (if j == 0 { -0.19 } else { 0.19 }) + Z * 0.085;
                r.block(grip, vec3(0.124, 0.046, 0.06), COPPER);
                r.handle(grip + Z * 0.04, j, GOLD);
                r.label(
                    grip + Y * 0.106 + Z * 0.06,
                    0.24,
                    format!("n={}", p[j]),
                    WHITE,
                )
            }
            for j in 0..=20 {
                let a = at(0.10 + 0.0385 * j as f32, -0.27);
                r.line(a, a + Y * if j % 5 == 0 { 0.04 } else { 0.016 }, WHITE)
            }
            r.label(
                at(0.48, -0.39),
                0.86,
                format!("发射窗  {:.1} nm", sample(f, "真空波长").unwrap()),
                GOLD,
            );
            let wavelength = |n: f64| 1240. / (13.6 * (1. / p[1].powi(2) - 1. / n.powi(2)));
            for n in [12., 3.] {
                r.label(
                    at(if n == 12. { 0.16 } else { 0.82 }, 0.345),
                    0.38,
                    format!("{:.1} nm", wavelength(n)),
                    WHITE,
                );
            }
            r.rack(0.25, "横轴 · 真空波长向右增大", BLUE);
            r.rack(
                0.11,
                if p[1] == 1. {
                    "紫外区 · 伪彩"
                } else {
                    "高阶线向短波聚集"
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
            r.block(vec3(0.47, -0.16, -0.05), vec3(0.94, 0.54, 0.045), INK);
            trace(&mut r);
            for k in -1..=1 {
                let y = 0.36 + k as f32 * sample(f, "频移").unwrap() as f32 * 3.6e-11;
                r.rod(
                    at(0.19, y),
                    at(0.74, y),
                    0.011,
                    if k == 0 { MINT } else { GOLD },
                );
            }
            r.label(at(0.47, -0.5), 0.97, "频偏 −5.5 至 +5.5 GHz", WHITE);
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
                r.rack(-0.36, format!("斜率 {:.3e} /s", v), MINT);
            }
            r.rack(0.24, "存活率  /  时间 0–6 μs", MINT);
            r.rack(0.10, "蓝线 95% 近似区间", BLUE);
            r.rack(-0.04, "金线为指数模型", GOLD);
        }
        83 | 84 => {
            let hist = g.index == 84;
            let o = if hist { at(-0.49, 0.) } else { Vec3::ZERO };
            for d in [X, Y, Z] {
                r.rod(o - d * 0.39, o + d * 0.39, 0.004, STEEL)
            }
            r.tube(o - Z * 0.07, o - Z * 0.04, 0.413, 0.4, SLATE);
            r.ball(o, 0.035, WHITE);
            for &(a, b, c) in &f.lines {
                let u = point(a);
                let v = point(b);
                if u == o {
                    r.arrow(u, v, 0.011, c);
                    if hist {
                        r.label(
                            v + Y * 0.055,
                            0.13,
                            if c == GOLD { "μ+" } else { "μ−" },
                            WHITE,
                        )
                    }
                } else if hist && v.y > u.y {
                    let count = ((v.y - u.y) * sample(f, "总数").unwrap() as f32).round();
                    let h = count * 0.033;
                    let bin = 1 + (((u.x - 0.09) / 0.8) * p[1] as f32).floor() as u16;
                    r.block(
                        u + Y * (h / 2.),
                        vec3(0.70 / p[1] as f32, h, 0.11),
                        if g.probe == bin { GOLD } else { c },
                    );
                    let at = r.map(u + Y * (h * 0.52) + Z * 0.075);
                    let width = 0.68 / p[1] as f32;
                    r.b.tiles.push(Tile {
                        at,
                        width,
                        height: 0.105,
                        text: String::new(),
                        action: Some(Probe(bin)),
                        color: WHITE,
                    });
                    r.label(
                        u + Y * (h + 0.06) + Z * 0.061,
                        0.12,
                        format!("{count}"),
                        WHITE,
                    );
                }
            }
            if hist {
                r.block(vec3(0.49, 0., -0.12), vec3(0.90, 1.0, 0.06), INK);
                r.handle(vec3(0.49, -0.56, 0.13), 1, BLUE);
                r.rack(-0.45, "选柱查事例，重复选取轮换", MINT);
                r.dial(vec3(-0.86, 0.44, 0.13), 0, p[0] as f32 * 3., MINT);
                r.dial(vec3(-0.15, 0.44, 0.13), 3, p[3] as f32 * 0.2, GOLD);
                r.label(at(0.49, 0.56), 0.87, "合成事例 70–110 GeV", WHITE);
                for k in 0..=4 {
                    r.label(
                        at(0.09 + k as f32 * 0.2, 0.36),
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
                    r.handle(point(f.handles[1].0) + Z * 0.06, 2, MINT);
                    let mut x = -0.52;
                    for (name, c) in [("能量一", GOLD), ("能量二", MINT)] {
                        let w = sample(f, name).unwrap() as f32 * 0.085;
                        r.block(at(x + w / 2., -0.51), vec3(w, 0.065, 0.09), c);
                        x += w;
                    }
                }
                r.label(at(0., 0.53), 1.2, "动量空间  /  下方为两子能量", WHITE);
            }
        }
        85 => {
            for z in [-0.32, 0.32] {
                for x in [-0.94, 0.10] {
                    r.rod(vec3(x, -0.44, z), vec3(x, 0.49, z), 0.013, STEEL)
                }
                r.rod(vec3(-0.94, -0.44, z), vec3(0.10, -0.44, z), 0.015, STEEL)
            }
            for &(a, b, c) in &f.lines {
                if a[1] == 0.28 {
                    r.rod(point(a), point(b), 0.009, c)
                } else {
                    r.line(point(a), point(b), c)
                }
            }
            for &(a, d, c) in &f.balls {
                r.ball(point(a), d as f32, c)
            }
            r.dial(vec3(-0.78, -0.27, 0.36), 0, p[0] as f32 * 2., GOLD);
            r.handle(vec3(-0.42, 0., 0.38), 2, MINT);
            r.handle(point(f.handles[0].0) + Z * 0.05, 1, WHITE);
            r.label(at(0.54, 0.57), 0.8, "±波矢 · 自然单位", WHITE);
            r.rack(0.13, "左 · 周期截面平行复制", BLUE);
            r.rack(-0.02, "右下 · 模振幅相图", MINT);
        }
        86 => {
            r.rod(-X * 0.92, X * 0.92, 0.018, SLATE);
            for &(a, b, c) in &f.lines {
                if c == WHITE {
                    r.rod(point(a), point(b), 0.011, c)
                } else if c == GOLD {
                    r.arrow(point(a), point(b), 0.007, c)
                } else {
                    r.rod(point(a), point(b), 0.005, c);
                    r.ball(point(b), 0.009, c)
                }
            }
            r.dial(vec3(-0.82, 0.4, 0.24), 0, p[0] as f32, MINT);
            for &(u, j) in f.handles.iter().take(2) {
                r.handle(point(u) + Z * 0.08, j, GOLD)
            }
            r.rack(0.15, "框内青针 · 复场相位", MINT);
            r.rack(0.01, "下方金箭头 · 边界流量", GOLD);
        }
        87 => {
            let tilt = Quat::from_rotation_x(1.02);
            let map = |a| tilt * point(a);
            for (j, &(a, b, c)) in f.lines.iter().enumerate() {
                if a[2] > 0.14 && a[0].abs() < 0.31 {
                    continue;
                }
                let [u, v] = if j < 44 {
                    let z = vec3(0., a[1] as f32, 0.);
                    [tilt * z, tilt * z]
                } else {
                    let (m, n, _) = f.lines[j - 44];
                    [map(m), map(n)]
                };
                r.quad(
                    [u, map(a), map(b), v],
                    if j % 2 == 0 { SLATE } else { STEEL },
                );
                r.line(map(a) + Y * 0.006, map(b) + Y * 0.006, c)
            }
            let probe = map(f.balls[0].0);
            r.rod(probe, probe + Y * 0.30, 0.014, COPPER);
            r.ball(probe, 0.036, GOLD);
            r.handle(probe + Y * 0.30 + Z * 0.05, 3, WHITE);
            r.dial(vec3(-0.78, 0.24, 0.14), 0, p[0] as f32 * 2., GOLD);
            r.dial(vec3(0.79, 0.24, 0.14), 2, p[2] as f32 * 1.57, BLUE);
            r.rack(0.02, "场分量平面 · 高度为势能密度", MINT);
        }
        _ => unreachable!(),
    }
    true
}
