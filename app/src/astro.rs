//! Instruments for the synthetic sky. Model points retain their date and handedness.
use super::{rig::*, *};
use glam::Quat;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    if g.index < 88 {
        return false;
    }
    let mut r = Rig::new(b, g.spin);
    let run = &g.runs[&g.index];
    let f = &g.frame;
    let p = &run.params;
    let at = |x, y| vec3(x, y, 0.);
    let prev = g
        .comparisons
        .get(&g.index)
        .filter(|a| a.tick >= g.cursor.unwrap_or(run.tick))
        .and_then(|a| a.frame(g.cursor.unwrap_or(run.tick)).ok());
    let origin = at(-0.49, 0.);
    let polar = |a: f32| Quat::from_rotation_z(a) * X;
    let pi = std::f32::consts::PI;
    // Calibrated right-hand instrument well and sample track.
    r.block(vec3(0.49, 0., -0.15), vec3(0.95, 1.14, 0.07), SLATE);
    r.block(vec3(0.49, 0., -0.10), vec3(0.92, 1.10, 0.035), INK);
    for j in 0..=20 {
        let x = 0.07 + 0.042 * j as f32;
        r.line(
            at(x, -0.535),
            at(x, if j % 5 == 0 { -0.49 } else { -0.52 }),
            STEEL,
        )
    }
    let mut balls = true;
    let tick = g.cursor.unwrap_or(run.tick);
    let pin = |r: &mut Rig, pos: Vec3, time: u64, c: u32| {
        if run.tick >= time {
            r.b.tiles.push(Tile {
                at: r.map(pos),
                width: 0.105,
                height: 0.105,
                text: String::new(),
                action: Some(Locate(time)),
                color: c,
            });
        }
    };
    // The same affine scale applies to both sectors including their common focus.
    let sector = |p| vec3(0.49, -0.08, 0.) + (point(p) - X * 0.13) * 0.49;
    // Convert the solver's peak-relative samples to a fixed physical axis.
    let spectrum = |p| {
        let mut u = point(p);
        if matches!(g.index, 92 | 95) && u.x > 0. {
            let lambda = (0.15 + 4. * (u.x - 0.06) / 0.84) * sample(f, "峰波长").unwrap() as f32;
            u.x = 0.06 + 0.84 * lambda / if g.index == 92 { 4.1e-6 } else { 0.025 };
            u.y = -0.4 + 0.82 * ((u.y + 0.4).max(0.) / 0.82).sqrt();
        }
        u
    };
    match g.index {
        88 => {
            let pivot = at(-0.51, 0.);
            // Peaks and unresolved quadratures refer to actual acquired dates.
            for j in [0u64, 20, 40, 60, 80, 100, 120, 140] {
                let t = (j * run.clock.1).div_ceil(160);
                let at = vec3(0.08, -0.53 + j as f32 * 0.0066, 0.094);
                pin(&mut r, at, t, if j % 40 == 0 { MINT } else { GOLD });
            }
            if let Some(m) = sample(f, "总质量") {
                r.rack(-0.395, format!("总质量 {m:.3e} kg"), WHITE);
            }
            r.block(vec3(-0.5, 0.5, -0.065), vec3(0.9, 0.17, 0.06), STEEL);
            r.block(vec3(-0.5, 0.5, -0.02), vec3(0.84, 0.14, 0.02), INK);
            r.tube(pivot - Z * 0.04, pivot, 0.40, 0.385, COPPER);
            r.rod(pivot - X * 0.415, pivot + X * 0.415, 0.009, STEEL);
            r.dial(
                vec3(-0.83, -0.41, 0.17),
                0,
                if p[2] > 0.5 { p[0] as f32 } else { 0. },
                GOLD,
            );
            r.dial(
                vec3(-0.17, -0.41, 0.17),
                1,
                if p[2] > 0.5 {
                    (p[1] / 6000.) as f32
                } else {
                    0.
                },
                BLUE,
            );
            r.handle(pivot + Z * 0.08, 2, WHITE);
            r.label(
                at(-0.5, -0.52),
                0.94,
                "倾角   /   拖中心揭示   /   轨速",
                WHITE,
            );
            r.rack(0.067, "500 nm · 纵轴日期向上", BLUE);
            r.rack(
                -0.08,
                if p[2] < 0.5 {
                    "先预测质量比再揭开轨道"
                } else {
                    "轨道半径同尺，星体放大"
                },
                GOLD,
            );
            r.line(at(0.48, -0.53), at(0.48, 0.53), STEEL);
            for &(a, b, c) in &f.lines {
                let u = point(a);
                let v = point(b);
                if a[1] == 0.43 && b[1] == 0.57 {
                    r.rod(u, v, 0.007, WHITE)
                } else if c == WHITE {
                    r.tube(u - Z * 0.005, u, 0.013, 0.009, WHITE)
                } else if a[0] == b[0] && a[1] == b[1] {
                    r.arrow(u, v, 0.006, c)
                } else {
                    r.line(u, v, c)
                }
            }
            if let Some(a) = g
                .comparisons
                .get(&88)
                .filter(|a| p[2] > 0.5 && tick <= a.tick)
                .and_then(|a| {
                    let mut revealed = a.clone();
                    revealed.params[2] = 1.;
                    revealed.frame(tick).ok()
                })
            {
                if let Some((ma, mb)) = sample(&a, "总质量").zip(sample(f, "总质量")) {
                    r.rack(-0.49, format!("总质量比 A/B {:.3}", ma / mb), WHITE);
                }
                for &(u, v, c) in &a.lines {
                    if u[0] < 0. && v[0] < 0. && u[1] < 0.41 && v[1] < 0.41 {
                        r.line(point(u), point(v), if c == MINT { PINK } else { STEEL })
                    }
                }
                r.rack(-0.24, "A 轨道 · 粉灰叠合", PINK);
            }
        }
        89 => {
            balls = false;
            // Orthographic detector plane. Disk overlap is independent of head pose.
            let star = point(f.balls[0].0);
            r.rod(star - Z * 0.08, star, 0.30, GOLD);
            let planet = point(f.balls[1].0).with_z(0.009);
            r.rod(planet, planet + Z * 0.009, f.balls[1].1 as f32, INK);
            let lens = vec3(-0.53, -0.41, 0.12);
            r.tube(lens - Z * 0.2, lens, 0.084, 0.059, STEEL);
            r.tube(lens, lens + Z * 0.035, 0.079, 0.061, COPPER);
            r.rod(at(-0.88, -0.51), at(-0.14, -0.51), 0.012, STEEL);
            r.handle(lens + Z * 0.05, 0, MINT);
            r.handle(point(f.handles[1].0) + Z * 0.07, 1, WHITE);
            r.ball(point(f.balls[2].0), 0.021, MINT);
            let low = point(f.handles[1].0);
            let marker = low + Y * 0.15 + Z * 0.07;
            r.line(marker, low, BLUE);
            pin(&mut r, marker, run.clock.1 / 2, GOLD);
            r.rack(-0.04, "点金环回看光变谷", GOLD);
            r.rack(0.26, "投影盘 · 左右拖相机改掠距", WHITE);
            r.rack(0.12, "右图 · 归一通量 / 时间", BLUE);
        }
        90 => {
            let star = point(f.handles[0].0);
            for j in 0..12 {
                let p = at(-0.47, 0.) + polar(j as f32 * pi / 6.) * 0.401 + Z * 0.336;
                pin(
                    &mut r,
                    p,
                    run.clock.1 * j / 12,
                    if j == 0 || j == 6 { GOLD } else { MINT },
                );
            }
            r.rack(-0.22, "轨道外圈选月 · 对径差为全幅", WHITE);
            r.tube(origin + Z * 0.25, origin + Z * 0.27, 0.336, 0.32, STEEL);
            r.rod(star - Y * 0.45, star, 0.016, STEEL);
            r.handle(star + Z * 0.07, 0, GOLD);
            r.handle(point(f.handles[1].0) + Z * 0.05, 1, MINT);
            for j in 0..8 {
                r.ball(
                    at(0.49, 0.) + polar(j as f32 * pi / 4.) * 0.40,
                    0.009,
                    WHITE,
                )
            }
            r.label(at(-0.48, -0.51), 0.96, "半年基线 · 距离示意", WHITE);
            r.rack(0.25, "远星固定 · 角偏移放大", BLUE);
            let day = g.cursor.unwrap_or(run.tick) as f64 / run.clock.1 as f64;
            r.rack(0.10, format!("轨道相位 {:.2} 月", day * 12.), GOLD);
            for (j, m) in [day * 12., (day * 12. + 6.) % 12.].into_iter().enumerate() {
                r.label(
                    point(f.balls[j + 3].0) + Y * (0.14 - 0.28 * j as f32) + Z * 0.08,
                    0.28,
                    format!("{m:.1}月"),
                    WHITE,
                );
            }
            r.rack(
                -0.06,
                format!("半年对径 {:.3} arcsec", 2. * sample(f, "年视差").unwrap()),
                MINT,
            );
        }
        91 => {
            let focus = point(f.balls[0].0);
            r.rod(focus - Z * 0.19, focus, 0.022, COPPER);
            r.tube(
                at(-0.41, 0.) - Z * 0.18,
                at(-0.41, 0.) - Z * 0.14,
                0.44,
                0.42,
                STEEL,
            );
            r.handle(point(f.handles[0].0) + Z * 0.064, 0, GOLD);
            for &(u, v, c) in &f.lines {
                if matches!(c, GOLD | MINT) {
                    let shift = if c == MINT { Z * 0.015 } else { Vec3::ZERO };
                    r.line(sector(u) + shift, sector(v) + shift, c);
                    r.face(
                        [
                            sector([0.13, 0., 0.]) + shift,
                            sector(u) + shift,
                            sector(v) + shift,
                        ],
                        if c == MINT { 0x186c71 } else { 0x946027 },
                    );
                }
            }
            r.dial(vec3(0.83, 0.4, 0.13), 1, p[1] as f32 * pi / 12., MINT);
            r.dial(vec3(0.19, 0.4, 0.13), 2, p[2] as f32 * pi, GOLD);
            r.rack(0.12, "左盘等时分割 · 右盘叠放", WHITE);
            pin(&mut r, vec3(0.13, -0.36, 0.12), 50, MINT);
            pin(&mut r, vec3(0.82, -0.36, 0.12), 600, GOLD);
            r.label(vec3(0.48, -0.50, 0.1), 0.72, "首片 / 半周末片", WHITE);
            let n = (tick * 24 / run.clock.1) as usize;
            if n > 0 {
                // Chord sum is a lower estimate for the actual arc; the model
                // exports exact sector areas separately.
                for (j, which) in [(0, (p[1] as usize).min(n - 1)), (1, n - 1)] {
                    let a = which as f64 / 24.;
                    let b = (1. - p[0].powi(2)).sqrt();
                    let at = |k: usize| {
                        let e = model::lab::ast::anomaly(p[0], a + k as f64 / (24. * 20.));
                        glam::DVec2::new(e.cos(), b * e.sin())
                    };
                    let au: f64 = (0..20).map(|k| at(k).distance(at(k + 1))).sum();
                    r.rack(
                        -0.04 - j as f32 * 0.13,
                        format!("扇面 {} 弧长约 {au:.4} au", which + 1),
                        if j == 0 { MINT } else { GOLD },
                    );
                }
            }
        }
        92 => {
            let (a, d, _) = f.balls[0];
            let o = point(a);
            r.tube(o - Z * 0.05, o, d as f32 + 0.021, d as f32 + 0.008, COPPER);
            r.handle(o + X * (d as f32 + 0.015) + Z * 0.06, 1, GOLD);
            r.handle(point(f.handles[1].0) + Z * 0.05, 0, MINT);
            r.rod(at(-0.9, -0.54), at(-0.9, -0.1), 0.008, STEEL);
            r.rack(0.13, "赫罗图 · 向右降温", MINT);
            r.rack(
                -0.30,
                format!("光度 {:.3e} W", sample(f, "光度").unwrap()),
                GOLD,
            );
            r.label(
                vec3(-0.46, -0.61, 0.),
                0.86,
                "12000 K     →     3000 K",
                WHITE,
            );
            r.rack(-0.02, "星色示意 · 峰值见金标", WHITE);
            r.rack(
                -0.17,
                if p[2] > 0.5 {
                    "曝光锁定"
                } else {
                    "曝光归一"
                },
                GOLD,
            );
        }
        93 => {
            let axis = vec3(0., -0.16, 0.32).normalize();
            let radius = 0.39 * p[1] as f32;
            let o = at(-0.5, 0.);
            r.tube(o - axis * 0.012, o, radius + 0.011, radius, STEEL);
            r.ball(o, 0.041, COPPER);
            r.handle(point(f.handles[1].0) + Z * 0.07, 0, GOLD);
            r.handle(o - X * radius + Z * 0.035, 1, WHITE);
            if let Some(a) = prev.as_ref() {
                for &(u, v, c) in &a.lines {
                    if c == BLUE {
                        r.line(point(u) - Z * 0.006, point(v) - Z * 0.006, PINK)
                    }
                }
            }
            if let Some(reference) = g.comparisons.get(&93).filter(|a| a.tick >= tick) {
                let mut same_radius = reference.clone();
                same_radius.params[1] = p[1];
                if let Ok(value) = same_radius.frame(tick) {
                    r.rack(
                        -0.14,
                        format!(
                            "A 模型同半径 {:.1} km/s",
                            sample(&value, "圆周速度").unwrap() / 1000.
                        ),
                        PINK,
                    );
                }
            }
            r.rack(0.23, "青 · 速度    金 · 包围质量", MINT);
            r.rack(0.08, "圆环测速 · 粉色对照短弧", PINK);
        }
        94 => {
            for &(v, _, c) in &f.balls {
                if c == GOLD || c == MINT {
                    let o = point(v);
                    r.tube(o - Z * 0.035, o, 0.028, 0.019, c)
                }
            }
            r.handle(point(f.handles[0].0) + Z * 0.055, 0, GOLD);
            r.dial(vec3(-0.05, -0.48, 0.16), 1, p[1] as f32 * pi, BLUE);
            for (j, key) in ["右上共动", "右上固有"].into_iter().enumerate() {
                if let Some(v) = sample(f, key) {
                    r.rack(-0.08 - 0.13 * j as f32, format!("{key} {v:.3} Mpc"), WHITE);
                }
            }
            if let Some(a) = prev.as_ref() {
                for &(v, d, _) in &a.balls {
                    if v[0] > 0. {
                        r.ball(point(v), d as f32, PINK)
                    }
                }
            }
            r.rack(0.21, "原点金环 · 同时空间切片", GOLD);
            r.rack(0.07, "右图 · 退行速度 / 固有距离", WHITE);
        }
        95 => {
            for j in -2..=2 {
                let o = at(-0.50, j as f32 * 0.2);
                r.rod(
                    o - X * 0.43 - Z * 0.07,
                    o + X * 0.43 - Z * 0.07,
                    0.004,
                    SLATE,
                );
            }
            for &(a, b, c) in &f.lines {
                if c == BLUE && a[0] < 0. {
                    r.rod(point(a) - Z * 0.04, point(b) - Z * 0.04, 0.005, c)
                }
            }
            r.dial(vec3(-0.78, -0.32, 0.10), 0, p[0] as f32, GOLD);
            r.dial(vec3(-0.20, -0.32, 0.10), 1, p[1] as f32, BLUE);
            for k in 0..=8 {
                let pt = vec3(-0.90 + 0.1 * k as f32, 0.53, 0.07);
                pin(&mut r, pt, run.clock.1 * k / 8, WHITE);
            }
            for j in 0..=48 {
                let band = j as f32 / 48.;
                let c = ((band * 218.) as u32) << 16 | 0x004e00 | ((1. - band) * 232.) as u32;
                r.block(
                    vec3(0.06 + 0.84 * band, -0.48, 0.02),
                    vec3(0.0176, 0.045, 0.01),
                    c,
                );
            }
            let lambda = sample(f, "峰波长").unwrap() * 1000.;
            r.rack(-0.04, format!("峰波长 {lambda:.3} mm"), GOLD);
            r.rack(-0.18, "上轨选接收时刻 · 发射在左端", WHITE);
            r.rack(0.25, "合成背景 · 波长伪彩", MINT);
            r.rack(0.11, "金标峰值 · 青标扫谱", GOLD);
        }
        _ => unreachable!(),
    }
    if matches!(g.index, 92 | 95) {
        let scale = if g.index == 92 {
            "0–4100 nm"
        } else {
            "0–25 mm"
        };
        r.label(
            vec3(0.48, 0.51, 0.04),
            0.92,
            format!("波长 {scale} · 根号强度"),
            WHITE,
        );
        if let Some(old) = prev.as_ref() {
            let peak = sample(old, "峰波长").unwrap();
            let x = 0.06 + 0.84 * (peak as f32) / if g.index == 92 { 4.1e-6 } else { 0.025 };
            r.line(at(x, -0.40), at(x, 0.41), PINK);
            let factor = peak / sample(f, "峰波长").unwrap();
            for &(a, b, c) in &old.lines {
                if c == BLUE && a[0] >= 0. && b[0] >= 0. {
                    let convert = |mut v: [f64; 3]| {
                        v[0] =
                            0.06 + 0.84 * (((v[0] - 0.06) * 4. / 0.84 + 0.15) * factor - 0.15) / 4.;
                        if v[0] < 0. {
                            None
                        } else {
                            Some(spectrum(v) - Z * 0.008)
                        }
                    };
                    if let Some((q, w)) = convert(a).zip(convert(b)) {
                        r.line(q, w, PINK);
                    }
                }
            }
        }
    }
    if g.index != 88 {
        for &(a, b, c) in &f.lines {
            if g.index == 91 && matches!(c, GOLD | MINT) {
                continue;
            }
            r.line(spectrum(a), spectrum(b), c)
        }
    }
    if balls {
        for &(a, d, c) in &f.balls {
            r.ball(spectrum(a), d as f32, c)
        }
    }
    true
}
