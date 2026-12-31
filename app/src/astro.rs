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
    let mut prev = g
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
    if g.index != 88 {
        for j in 0..=20 {
            let x = 0.07 + 0.042 * j as f32;
            r.line(
                at(x, -0.535),
                at(x, if j % 5 == 0 { -0.49 } else { -0.52 }),
                STEEL,
            )
        }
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
            balls = false;
            let reveal = p[2] == 1.;
            let pivot = at(-0.51, 0.);
            let mut first = None;
            if reveal && let Some(a) = g.comparisons.get(&88).filter(|a| tick <= a.tick) {
                let mut visible = a.clone();
                visible.params[2] = 1.;
                first = visible.frame(tick).ok();
            }
            // Clock and spectrometer have separate calibrated axes. The
            // vertical coordinate always refers to the same acquisition date.
            let plot = |v: [f64; 3]| {
                vec3(
                    0.536 + (v[0] as f32 - 0.48) * 0.875,
                    v[1] as f32 * 0.717,
                    0.013,
                )
            };
            let on_second = g.probe == 2;
            let wavelength_mark = |w: f64| plot([0.48 + 3.9 * (w - 500.), 0., 0.]).x;
            let mut chart = |data: &Frame, is_a: bool| {
                for &(a, b, c) in &data.lines {
                    if a[0] <= 0. || b[0] <= 0. {
                        continue;
                    }
                    let (u, v) = (plot(a), plot(b));
                    if c == WHITE && !is_a {
                        r.tube(u - Z * 0.006, u, 0.012, 0.008, WHITE);
                    } else if is_a && c != WHITE {
                        // Keep the centre of A on the same axis as B, with
                        // a broad pink stroke visible on either side of B.
                        let d = (v - u).cross(Z).normalize_or_zero() * 0.0105;
                        r.quad([u - d, v - d, v + d, u + d].map(|p| p - Z * 0.003), PINK);
                    } else {
                        r.line(u, v, c);
                    }
                }
            };
            if let Some(old) = first.as_ref() {
                chart(old, true);
            }
            chart(f, false);
            let axis = |v: f64| {
                vec3(
                    wavelength_mark(500. * (1. + v * 1000. / 299792458.)),
                    -0.446,
                    0.013,
                )
            };
            r.line(axis(-60.), axis(60.), STEEL);
            for v in [-60, -30, 0, 30, 60] {
                let q = axis(v as f64);
                r.line(q, q + Y * 0.026, WHITE);
                if v % 60 == 0 {
                    r.label(
                        q - Y * 0.063,
                        0.156,
                        if v == 0 { "0".into() } else { format!("{v:+}") },
                        WHITE,
                    );
                }
            }
            let zero = axis(0.);
            r.line(zero, zero + Y * 0.861, STEEL);
            let day = sample(f, "日期").unwrap();
            for j in [0u64, 20, 40, 60, 80, 100, 120, 140] {
                let t = (j * run.clock.1).div_ceil(160);
                let [left, right] = model::lab::ast::wavelengths(p, j as usize);
                let y = -0.53 + j as f64 * 0.0066;
                let mut lines = [left, right];
                if p[3] == 1. && left < right {
                    lines.swap(0, 1);
                }
                let x = 0.48 + 3.9 * (lines[usize::from(on_second)] - 500.);
                let spot = plot([x, y, 0.]) + Z * 0.065;
                if run.tick >= t {
                    let mixed = (left - right).abs() < 1e-10;
                    pin(
                        &mut r,
                        spot,
                        t,
                        if t > tick {
                            STEEL
                        } else if mixed {
                            WHITE
                        } else if on_second {
                            GOLD
                        } else {
                            MINT
                        },
                    );
                    if !mixed && j % 40 == 0 {
                        let other =
                            plot([0.48 + 3.9 * (lines[usize::from(!on_second)] - 500.), y, 0.]);
                        r.line(
                            other - Y * 0.029,
                            other + Y * 0.029,
                            if on_second { MINT } else { GOLD },
                        );
                    }
                }
                if j % 40 == 0 {
                    r.label(
                        vec3(0.091, spot.y, 0.036),
                        0.128,
                        format!("{}", j / 8),
                        WHITE,
                    );
                }
            }
            for &(q, _, col) in &f.balls {
                if q[0] > 0. {
                    r.ball(plot(q), 0.015, col);
                }
            }
            r.label(
                vec3(0.50, 0.515, 0.044),
                0.86,
                format!("日期 ↑  {day:.3} d  /  视速 km/s"),
                WHITE,
            );
            r.block(vec3(-0.50, 0.501, -0.044), vec3(0.90, 0.148, 0.064), STEEL);
            let clamp = r.slide(
                g,
                0,
                vec3(-0.923, 0.625, 0.111),
                vec3(-0.5, 0.625, 0.111),
                WHITE,
            );
            r.rod(
                clamp - Z * 0.017,
                clamp - Y * 0.060 - Z * 0.017,
                0.006,
                STEEL,
            );
            for i in -4..=4 {
                let q = vec3(-0.5 + i as f32 * 0.0975, 0.572, 0.);
                r.line(q, q + Y * 0.023, WHITE);
            }
            if g.mounted & 1 != 0 {
                // Dashed zero point beside (never overdraw) the absorption line.
                for j in 0..4 {
                    let q = vec3(-0.487, 0.433 + 0.035 * j as f32, 0.005);
                    r.line(q, q + Y * 0.016, WHITE);
                }
            }
            // The dark strokes are absorption features. Never split the
            // unresolved half-cycle into separately tagged emission channels.
            for &(a, b, _) in &f.lines {
                if a[1] == 0.43 && b[1] == 0.57 {
                    r.rod(point(a), point(b), 0.009, INK);
                }
            }
            if !reveal && run.tick > 0 && !g.previewing {
                let key = if on_second { "波长二" } else { "波长一" };
                let line = sample(f, key).unwrap_or(500.);
                let q = vec3(-0.5 + 3.9 * (line - 500.) as f32, 0.485, 0.067);
                r.socket(q, Probe(4000), if on_second { GOLD } else { MINT });
            }
            let tilt = Quat::from_rotation_x(0.89);
            let show_orbit = |r: &mut Rig, data: &Frame, offset: Vec3, name: &str| {
                // Same field of view and spatial scale for the two discs.
                let anchor = |v| offset + tilt * (point(v) - pivot) * 0.537;
                for &(a, b, c) in &data.lines {
                    if a[0] >= 0. || b[0] >= 0. || a[1] == 0.43 {
                        continue;
                    }
                    let (q, w) = (anchor(a), anchor(b));
                    let lift = Z * 0.029;
                    if c == BLUE {
                        r.arrow(q + lift, w + lift, 0.0044, BLUE);
                    } else if c == PINK {
                        r.line(q + lift, w + lift, STEEL);
                    } else if a[0] == b[0] && a[1] == b[1] {
                        if (b[2] - a[2]).abs() > 1e-8 {
                            let away = b[2] < a[2];
                            let origin = offset
                                + X * (if c == MINT { -0.069 } else { 0.069 })
                                + Y * 0.268
                                + Z * 0.085;
                            let tip = origin + (w - q) * 1.12;
                            r.ball(origin, 0.009, c);
                            r.arrow(origin, tip, 0.005, if away { PINK } else { WHITE });
                            let stamp = origin + X * (if c == MINT { -0.069 } else { 0.069 });
                            r.block(stamp, vec3(0.098, 0.09, 0.022), INK);
                            r.label(stamp + Z * 0.026, 0.09, if away { "+" } else { "−" }, c);
                        }
                    } else {
                        r.line(q, w, c);
                    }
                }
                for &(q, _, col) in &data.balls {
                    if q[0] < 0. {
                        r.ball(anchor(q), if col == WHITE { 0.011 } else { 0.021 }, col);
                    }
                }
                r.label(offset - Y * 0.244, 0.389, name, WHITE);
                let arrow = offset - X * 0.167 - Y * 0.068;
                r.arrow(arrow, arrow - tilt * Z * 0.184, 0.005, WHITE);
            };
            if reveal {
                if let Some(a) = first.as_ref() {
                    show_orbit(&mut r, a, at(-0.741, 0.048), "A 参考");
                }
                show_orbit(&mut r, f, at(-0.262, 0.048), "B 当前");
            } else {
                r.ball(pivot, 0.027, WHITE);
                for (j, text) in ["夹线一", "夹线二"].into_iter().enumerate() {
                    r.b.tiles.push(Tile {
                        at: r.map(vec3(-0.704 + 0.412 * j as f32, 0.152, 0.058)),
                        width: 0.283,
                        height: 0.091,
                        text: text.into(),
                        action: Some(Probe(1 + j as u16)),
                        color: if j == 0 { MINT } else { GOLD },
                    });
                }
                for (j, caption) in ["0.5", "1", "2"].into_iter().enumerate() {
                    let code = 101 + j as u16;
                    r.b.tiles.push(Tile {
                        at: r.map(vec3(-0.759 + j as f32 * 0.25, -0.183, 0.056)),
                        width: 0.178,
                        height: 0.098,
                        text: caption.into(),
                        action: Some(Probe(code)),
                        color: if g.probe == code { GOLD } else { WHITE },
                    });
                }
            }
            r.dial(
                vec3(-0.829, -0.401, 0.146),
                0,
                if reveal { p[0] as f32 } else { 0. },
                GOLD,
            );
            r.dial(
                vec3(-0.164, -0.401, 0.146),
                1,
                if reveal { (p[1] / 6000.) as f32 } else { 0. },
                BLUE,
            );
            let knob = vec3(-0.49, -0.379, 0.093);
            r.handle(knob, 2, WHITE);
            for (x, name) in [(-0.806, "倾角"), (-0.49, "揭开"), (-0.167, "轨速")] {
                r.label(vec3(x, -0.582, 0.037), 0.284, name, WHITE);
            }
            let predicted = match g.probe {
                101 => "预测 0.5",
                102 => "预测 1",
                103 => "预测 2",
                _ => "500 nm",
            };
            r.label(
                vec3(-0.501, 0.339, 0.068),
                0.924,
                if reveal {
                    format!("{predicted} · 视向箭头 + 远离")
                } else {
                    format!("{predicted} · 每格 0.025 nm")
                },
                BLUE,
            );
            r.rack(
                0.088,
                if reveal {
                    "粉边 A · 青金 B · 蓝箭头速度"
                } else {
                    "拖白圈放零点 · 拖暗线回看"
                },
                WHITE,
            );
            if let (Some(k1), Some(k2), Some(period)) =
                (sample(f, "半幅一"), sample(f, "半幅二"), sample(f, "周期"))
            {
                r.rack(
                    -0.032,
                    format!("半幅 {:.2} / {:.2} km/s", k1 / 1000., k2 / 1000.),
                    GOLD,
                );
                r.rack(
                    -0.145,
                    if reveal {
                        format!(
                            "周期 {:.2} d · 质量比 {}",
                            period / 86400.,
                            sample(f, "质量比").map_or("待定".to_owned(), |v| format!("{v:.3}"))
                        )
                    } else {
                        format!("周期 {:.2} d · 先选 M2 / M1", period / 86400.)
                    },
                    MINT,
                );
            } else {
                r.rack(-0.071, "点谱峰回看 · 满一周方可反演", WHITE);
            }
            if let Some(mass) = sample(f, "总质量") {
                r.rack(-0.259, format!("B 总质量 {mass:.3e} kg"), WHITE);
                if let Some(ma) = first.as_ref().and_then(|a| sample(a, "总质量")) {
                    r.rack(-0.365, format!("总质量比 A/B {:.3}", ma / mass), PINK);
                }
                r.rack(-0.478, "同尺轨道 · 90° 给出质量下界", GOLD);
            } else {
                r.rack(-0.256, "实线一 · 虚线二 · 空心为混合", WHITE);
                if !reveal {
                    let key = if on_second { "波长二" } else { "波长一" };
                    r.rack(
                        -0.38,
                        sample(f, key).map_or_else(
                            || "未分辨 · 不指认来源".into(),
                            |v| format!("{key}   Δλ {:+.5} nm", v - 500.),
                        ),
                        if on_second { GOLD } else { MINT },
                    );
                }
            }
        }
        89 => {
            balls = false;
            // Orthographic detector plane. Disk overlap is independent of head pose.
            let star = point(f.balls[0].0);
            r.rod(star - Z * 0.08, star, 0.30, GOLD);
            let planet = point(f.balls[1].0).with_z(0.009);
            let radius = f.balls[1].1 as f32;
            r.rod(planet, planet + Z * 0.009, radius, INK);
            // Put a contrast rim inside the occulting disk. Do not enlarge
            // the measured radius or fill the luminous stellar limb.
            if sample(f, "中心距").is_some_and(|d| d >= 1. + p[1]) {
                r.tube(
                    planet + Z * 0.010,
                    planet + Z * 0.013,
                    radius,
                    (radius - 0.007).max(0.),
                    BLUE,
                );
            }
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
                let p = at(-0.47, 0.) + polar(j as f32 * pi / 6.) * 0.449 + Z * 0.336;
                pin(
                    &mut r,
                    p,
                    run.clock.1 * j / 12,
                    if j == 0 || j == 6 { GOLD } else { MINT },
                );
            }
            r.rack(-0.22, "外圈选月 · 青球拖动回看", WHITE);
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
            if run.tick > 0 {
                r.socket(point(f.balls[0].0) + Z * 0.075, Probe(4000), MINT);
            }
            r.rack(-0.36, "半年基线 · 轨道与星距示意", WHITE);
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
            r.label(vec3(0.19, 0.564, 0.075), 0.265, "叠放", GOLD);
            r.label(vec3(0.83, 0.564, 0.075), 0.265, "选片", MINT);
            // Both labels and leaders stay outside the complete swept disk,
            // including the moving planet and handle at each apsis.
            for (sign, name) in [(-1., "远日点"), (1., "近日点")] {
                let end = at(-0.41 + 0.42 * sign, 0.);
                let title = vec3(-0.41 + 0.302 * sign, 0.539, 0.038);
                let shoulder = end + X * sign * 0.058 + Y * 0.401;
                r.label(title, 0.257, name, WHITE);
                r.line(title - Y * 0.052, shoulder, WHITE);
                r.arrow(shoulder, end + Y * 0.089, 0.0039, WHITE);
            }
            r.rack(0.12, "每片 1/24 年 · 沿曲边计算", WHITE);
            pin(&mut r, vec3(0.13, -0.36, 0.12), 50, MINT);
            pin(&mut r, vec3(0.82, -0.36, 0.12), 600, GOLD);
            r.label(vec3(0.48, -0.50, 0.1), 0.72, "首片 / 半周末片", WHITE);
            let n = (tick * 24 / run.clock.1) as usize;
            if n > 0 {
                let seal = vec3(0.473, 0.401, 0.079);
                let stamped = g.probe == n as u16 + 100;
                r.rod(
                    seal - Z * 0.049,
                    seal,
                    0.067,
                    if stamped { MINT } else { COPPER },
                );
                r.socket(seal + Z * 0.028, Probe(n as u16 + 100), GOLD);
                r.label(
                    seal - Y * 0.145,
                    0.326,
                    if stamped { "已取片" } else { "盖章" },
                    WHITE,
                );
                if stamped {
                    let e = p[0];
                    let pt = |k: f64| {
                        let u = model::lab::ast::anomaly(e, k / 24.);
                        vec3(
                            0.42 * u.cos() as f32 - 0.41,
                            0.42 * ((1. - e * e).sqrt() * u.sin()) as f32,
                            0.008,
                        )
                    };
                    for j in 0..20 {
                        let a = n as f64 - 1. + j as f64 / 20.;
                        r.face([focus, pt(a), pt(a + 0.05)], 0x8a682e);
                    }
                    r.rack(
                        -0.307,
                        format!("第 {n} 片  Δt {:.3} d", run.clock.0 / 86400. / 24.),
                        GOLD,
                    );
                }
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
            balls = false;
            let radius = 0.39 * p[1] as f32;
            let o = at(-0.5, 0.);
            let orbit =
                |t: f32| o + p[1] as f32 * vec3(0.39 * t.cos(), 0.32 * t.sin(), 0.16 * t.sin());
            for j in 0..64 {
                let u = std::f32::consts::TAU / 64.;
                r.rod(orbit(u * j as f32), orbit(u * (j + 1) as f32), 0.005, WHITE);
                if p[0] > 0.5 && j % 2 == 0 {
                    for a in [0., 1.047, 2.095] {
                        let m = Quat::from_rotation_y(a);
                        let shell = |i: f32| o + m * polar(i * u) * 0.39;
                        r.line(shell(j as f32), shell((j + 1) as f32), 0x466481);
                    }
                }
            }
            r.ball(o, 0.041, COPPER);
            r.handle(point(f.handles[1].0) + Z * 0.07, 0, GOLD);
            r.handle(o - X * radius + Z * 0.062, 1, WHITE);
            let graph = |q: [f64; 3], c: u32| {
                let speed = c == MINT;
                let frac = (q[1] as f32 + 0.46) / if speed { 1. } else { 0.9 };
                vec3(
                    0.082 + (q[0] as f32 - 0.05) * 0.91,
                    if speed { 0.054 } else { -0.443 } + 0.335 * frac,
                    0.,
                )
            };
            for (data, old) in std::iter::once((f, false)).chain(prev.as_ref().map(|a| (a, true))) {
                for (j, &(a, b, c)) in data.lines.iter().enumerate() {
                    if c == BLUE {
                        if !old {
                            r.line(point(a), point(b), c);
                        }
                    } else if !old || j % 2 == 0 {
                        let z = if old { -Z * 0.017 } else { Vec3::ZERO };
                        r.line(graph(a, c) + z, graph(b, c) + z, if old { PINK } else { c });
                    }
                }
            }
            for &(q, d, c) in &f.balls {
                if c == WHITE {
                    r.ball(graph(q, MINT), d as f32, c);
                } else {
                    r.ball(point(q), d as f32, c);
                }
            }
            let mass_fraction = if p[0] > 0.5 { p[1] } else { 1. };
            r.ball(
                graph([0.05 + 0.87 * p[1], 0.9 * mass_fraction - 0.46, 0.], GOLD),
                0.017,
                GOLD,
            );
            for (y, key, c) in [
                (0.054, "速率 0–500 km/s", MINT),
                (-0.443, "包围质量 0–1.85e41 kg", GOLD),
            ] {
                let q = at(0.08, y);
                r.line(q, q + X * 0.806, STEEL);
                r.line(q, q + Y * 0.333, STEEL);
                for j in 0..=5 {
                    let u = q + X * 0.158 * j as f32;
                    r.line(u, u + Y * 0.019, WHITE);
                }
                r.label(q + vec3(0.392, 0.409, 0.034), 0.826, key, c);
            }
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
            r.rack(-0.024, "横轴半径 0–10 kpc", WHITE);
            r.rack(
                -0.284,
                if p[0] > 0.5 {
                    "虚线球壳 · 延展质量假设"
                } else {
                    "中心点 · 集中质量假设"
                },
                BLUE,
            );
        }
        94 => {
            for &(v, _, c) in &f.balls {
                if v[0] < 0. && (c == GOLD || c == MINT) {
                    let o = point(v);
                    r.tube(o - Z * 0.035, o, 0.028, 0.019, c)
                }
            }
            let observer = point(f.handles[0].0);
            // Keep the origin lever off the grid. Even the current origin
            // must remain independently measurable (distance exactly zero).
            let lever = observer + Y * 0.443 + Z * 0.084;
            r.rod(lever - Z * 0.045, lever, 0.033, COPPER);
            r.handle(lever + Z * 0.014, 0, GOLD);
            r.label(lever - X * 0.212, 0.257, "换原点", GOLD);
            r.dial(vec3(-0.05, -0.48, 0.16), 1, p[1] as f32 * pi, BLUE);
            // Each pair in the frame holds the same galaxy and its v(D)
            // point. Select a galaxy, then highlight that point, not its colour.
            let choice = if g.probe == 0 { 1 } else { g.probe };
            for index in 0..25 {
                // Preserve the original four corner selectors.
                let (code, label) = match index {
                    24 => (1, "右上".to_owned()),
                    4 => (2, "左上".to_owned()),
                    0 => (3, "左下".to_owned()),
                    20 => (4, "右下".to_owned()),
                    _ => (
                        10 + index as u16,
                        format!("({},{})", index as i32 / 5 - 2, index as i32 % 5 - 2),
                    ),
                };
                let target = point(f.balls[index * 2].0);
                let selected = code == choice;
                let shift = (target - observer).normalize_or_zero();
                r.b.tiles.push(Tile {
                    at: r.map(target + Z * 0.049),
                    width: 0.087,
                    height: 0.087,
                    text: String::new(),
                    action: Some(Probe(code)),
                    color: if selected {
                        MINT
                    } else if target == observer {
                        GOLD
                    } else {
                        0x3f6381
                    },
                });
                if selected {
                    let raw = f.balls[index * 2 + 1].0;
                    let q = point(raw);
                    let d = (raw[0] - 0.08) * 5.;
                    let comoving = d / sample(f, "尺度因子").unwrap();
                    let velocity = (raw[1] + 0.44) * 400.;
                    let normal = shift.cross(Z) * 0.019;
                    let lift = Z * 0.037 + normal * 1.35;
                    if d > 0. {
                        r.rod(observer + lift, target + lift, 0.005, MINT);
                        for n in 0..=d.floor() as usize {
                            let mark = observer.lerp(target, (n as f64 / d) as f32) + lift;
                            r.line(mark - normal, mark + normal, WHITE);
                        }
                    }
                    r.tube(q + Z * 0.012, q + Z * 0.019, 0.034, 0.027, MINT);
                    r.rack(-0.077, format!("{label}共动 {comoving:.3} Mpc"), WHITE);
                    r.rack(-0.215, format!("{label}固有 {d:.3} Mpc"), MINT);
                    r.rack(-0.339, format!("退行速度 {velocity:.2} km/s"), GOLD);
                }
            }
            for j in 0..=4 {
                let mark = at(0.08 + j as f32 * 0.2, -0.44);
                r.line(mark, mark + Y * 0.047, STEEL);
            }
            r.line(at(0.08, -0.44), at(0.89, -0.44), STEEL);
            r.line(at(0.08, -0.44), at(0.08, 0.31), STEEL);
            r.label(at(0.503, 0.473), 0.84, "0–300 km/s   /   0–4 Mpc", WHITE);
            if let Some(a) = prev.as_ref() {
                for &(v, d, _) in &a.balls {
                    if v[0] > 0. {
                        r.ball(point(v), d as f32, PINK)
                    }
                }
            }
            r.rack(0.365, "金柄换原点 · 任选星系量距", GOLD);
            r.rack(0.215, "退行速度 / 固有距离", WHITE);
            r.rack(0.073, "粉点 A · 金点 B · 尺格 1 Mpc", BLUE);
        }
        95 => {
            let emit = g.probe == 2;
            let pinned = g.probe == 1 || emit;
            for j in -2..=2 {
                let o = at(-0.50, j as f32 * 0.2);
                r.rod(
                    o - X * 0.43 - Z * 0.07,
                    o + X * 0.43 - Z * 0.07,
                    0.0025,
                    SLATE,
                );
            }
            for &(a, b, c) in &f.lines {
                if c == BLUE && a[0] < 0. {
                    r.line(point(a) - Z * 0.044, point(b) - Z * 0.044, 0x25445d)
                }
            }
            // One chosen crest is x = x0 + L/8 in the co-moving graticule.
            // Its separation scales with a(t), not the apparent colour.
            let scale = 1. + sample(f, "红移").unwrap() as f32;
            let crest = vec3(-0.5 + 0.1 * scale, 0.2, 0.);
            let sky = vec3(-0.50, 0., -0.088);
            for axis in [
                Z,
                Vec3::new(0.79, 0., 0.61).normalize(),
                Vec3::new(0., 0.81, 0.59).normalize(),
            ] {
                r.tube(sky - axis * 0.003, sky + axis * 0.003, 0.414, 0.41, SLATE);
            }
            r.socket(crest + Z * 0.114, Probe(if pinned { 0 } else { 1 }), GOLD);
            if pinned {
                let anchor = sky + Y * 0.37;
                r.line(crest, anchor, GOLD);
                r.ball(anchor, 0.014, GOLD);
                r.rod(vec3(-0.4, 0.2, 0.), crest, 0.006, GOLD);
                r.ball(crest, 0.015, GOLD);
            }
            if run.tick > 0 {
                let selected = vec3(-0.90 + 0.8 * tick as f32 / run.clock.1 as f32, 0.371, 0.104);
                r.line(selected, selected + Y * 0.094, WHITE);
                r.socket(
                    selected + Z * 0.043,
                    Probe(4000),
                    if emit { PINK } else { MINT },
                );
                let mode = vec3(-0.499, -0.363, 0.066);
                r.socket(mode, Probe(if emit { 1 } else { 2 }), PINK);
                r.label(
                    mode - Y * 0.151,
                    0.561,
                    if emit { "切接收" } else { "切发射" },
                    PINK,
                );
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
            if emit {
                prev = run.frame(run.tick).ok();
                if let Some(to) = &prev {
                    let ratio = sample(to, "峰波长").unwrap() * 1000. / lambda;
                    let kelvin = sample(f, "温度").unwrap() / sample(to, "温度").unwrap();
                    r.rack(-0.315, format!("接收 / 发射 波长比 {ratio:.3}"), MINT);
                    r.rack(-0.441, format!("发射 / 接收 温度比 {kelvin:.3}"), GOLD);
                }
            }
            r.rack(
                -0.18,
                if emit {
                    "拖粉环改发射 · 接收固定末时"
                } else {
                    "拖青环改接收 · 金环钉波峰"
                },
                WHITE,
            );
            r.rack(0.25, "合成背景 · 波长伪彩", MINT);
            r.rack(
                0.11,
                if emit {
                    "粉谱接收 · 蓝谱发射"
                } else {
                    "金标峰值 · 青标扫谱"
                },
                GOLD,
            );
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
    if !matches!(g.index, 88 | 93) {
        for &(a, b, c) in &f.lines {
            if g.index == 91 && matches!(c, GOLD | MINT) {
                continue;
            }
            if g.index == 95 && c == BLUE && a[0] < 0. {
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
