//! Electric flux and circuit instruments, in the same frame as the sampled fields.
use super::{rig::*, *};
use model::lab::em;
use std::f32::consts::TAU;

pub(super) fn yaw(g: &Gallery) -> f32 {
    g.spin
        + match g.index {
            24 => -0.144,
            30 => 1.01,
            31 => -0.36,
            _ => 0.,
        }
}

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    let mut rig = Rig::new(b, yaw(g));
    match g.index {
        24 => induction(g, &mut rig),
        25 => gauss(g, &mut rig),
        26 => potential(g, &mut rig),
        27 => helix(g, &mut rig),
        28 => rc(g, &mut rig),
        29 => resonance(g, &mut rig),
        30 => generator(g, &mut rig),
        31 => poynting(g, &mut rig),
        _ => return false,
    }
    true
}

fn gauss(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&25].params;
    let negative = point(f.balls[1].0);
    let singular = sample(f, "总通量").is_none();
    for &(a, b, c) in &f.lines {
        r.line(
            point(a),
            point(b),
            if g.probe == 1 && c != WHITE {
                if c == PINK { 0x673c52 } else { 0x225251 }
            } else {
                c
            },
        );
    }
    r.rod(X * (-0.80), X * 0.83, 0.008, STEEL);
    for j in -8..=8 {
        let q = X * (j as f32 * 0.1);
        r.line(q - Y * 0.015, q + Y * 0.015, WHITE);
    }
    for (j, (symbol, c)) in [("+", PINK), ("−", BLUE)].into_iter().enumerate() {
        let q = point(f.balls[j].0);
        r.ball(q, 0.051, c);
        r.label(q + Z * 0.056, 0.1, symbol, INK);
    }
    // Probe stalk extends in front of the surface, even with both charges inside.
    let foot = negative + Z * 0.5;
    r.rod(negative, foot, 0.008, STEEL);
    r.rod(foot - Z * 0.038, foot, 0.032, BLUE);
    r.handle(foot + Z * 0.012, 0, BLUE);
    r.rod(Y * 0.4, Y * 0.531, 0.016, STEEL);
    let stretch = vec3(-0.29 + 0.29 * p[1] as f32, 0.509, 0.05);
    r.rod(Y * 0.4, stretch, 0.012, STEEL);
    r.block(stretch, vec3(0.083, 0.044, 0.033), GOLD);
    r.handle(stretch + Z * 0.035, 1, GOLD);
    r.label(vec3(-0.65, 0.53, 0.), 0.51, "拉金柄变形", GOLD);
    if singular {
        for j in 0..3 {
            let unit = [X, Y, Z];
            let u = unit[j];
            let v = unit[(j + 1) % 3];
            if p[1] == 0. {
                r.tube(
                    unit[(j + 2) % 3] * (-0.004),
                    unit[(j + 2) % 3] * 0.004,
                    0.4,
                    0.392,
                    STEEL,
                );
            } else {
                for s in [-1., 1.] {
                    for h in [-1., 1.] {
                        let corner = (u * s + v * h) * 0.4;
                        r.line(
                            corner - unit[(j + 2) % 3] * 0.4,
                            corner + unit[(j + 2) % 3] * 0.4,
                            STEEL,
                        );
                    }
                }
            }
        }
        r.tube(negative + Z * 0.06, negative + Z * 0.08, 0.098, 0.085, PINK);
        r.rack(0.26, "奇点 · 负电荷在边界上", PINK);
        r.rack(0.12, "通量缺测 · 拖离面再积分", GOLD);
    } else {
        let q = point(f.balls[2].0);
        let normal = if p[1] == 1. { Z } else { q.normalize() };
        let u = Y.cross(normal).normalize();
        let v = normal.cross(u);
        let open = g.probe == 1;
        let center = if open {
            vec3(-0.68, 0.115, 0.19)
        } else {
            q + normal * 0.074
        };
        let e = (q - point(f.balls[0].0)).normalize() / (q - point(f.balls[0].0)).length_squared()
            - (q - negative).normalize() / (q - negative).length_squared();
        r.line(q, center, WHITE);
        if open {
            let angle = normal.angle_between(e);
            r.oriented(center, X * 0.101, Z * 0.081, Y * 0.012, STEEL);
            r.arrow(center, center + Y * 0.252, 0.009, WHITE);
            r.arrow(
                center,
                center + (Y * angle.cos() + X * angle.sin()) * 0.258,
                0.009,
                GOLD,
            );
            r.label(vec3(-0.69, -0.245, 0.18), 0.50, "面元局部剖面", GOLD);
        } else {
            r.oriented(center, u * 0.044, v * 0.044, normal * 0.005, GOLD);
            r.arrow(center, center + normal * 0.16, 0.006, WHITE);
            r.arrow(center, center + e.normalize() * 0.16, 0.006, GOLD);
        }
        let latch = vec3(-0.72, -0.114, 0.224);
        r.socket(latch, Probe(u16::from(!open)), GOLD);
        r.label(
            latch - Y * 0.27,
            0.48,
            if open { "收回面元" } else { "展开面元" },
            GOLD,
        );
        r.rack(0.32, "白箭头  外法向", WHITE);
        r.rack(0.20, "金箭头  局部电场方向", GOLD);
        r.rack(
            0.08,
            format!("面元夹角  {:.1}°", normal.angle_between(e).to_degrees()),
            WHITE,
        );
        r.rack(-0.08, "正通量青色  负通量粉色", MINT);
        r.rack(
            -0.347,
            if (p[0] - 0.4).abs() < 0.09 {
                "近奇点加密 · 每面 12×12"
            } else {
                "每面 8×8 · 近边界自动加密"
            },
            BLUE,
        );
        r.rack(
            -0.21,
            if negative.x < 0.4 {
                "净电荷零 · 面元仍有场"
            } else {
                "拖负电荷至 0.4 m 以内"
            },
            BLUE,
        );
    }
    if !singular
        && !g.playing
        && (p[0] - 0.4).abs() < 0.09
        && let Some([a, b]) = em::gauss_residuals(p[0], p[1])
    {
        r.label(
            vec3(0., -0.589, 0.27),
            1.81,
            format!("通量误差 V m · 8格 {a:.2e} / 12格 {b:.2e}"),
            WHITE,
        );
    } else {
        r.label(vec3(0., -0.61, 0.), 1.2, "水平尺每格 0.1 m", WHITE);
    }
}

fn induction(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&24];
    let p = &run.params;
    let x = f.readings[2].1 as f32 * 4.;
    let axis = vec3(0., 0.16, 0.);
    let magnet = axis + X * x;
    // The coil is shallow, with five visible sections per hundred-turn winding.
    for j in -2..=2 {
        let q = axis + X * j as f32 * 0.015;
        r.tube(q - X * 0.006, q + X * 0.006, 0.29, 0.276, COPPER);
    }
    for j in [-1., 1.] {
        let p = axis + X * 0.045 * j;
        r.tube(p - X * 0.005, p + X * 0.005, 0.313, 0.275, STEEL);
    }
    r.block(vec3(0., -0.125, -0.13), vec3(1.86, 0.034, 0.20), SLATE);
    for j in -8..=8 {
        let q = vec3(j as f32 * 0.1, -0.106, -0.04);
        r.line(q, q + Y * if j % 4 == 0 { 0.064 } else { 0.03 }, WHITE);
    }
    for s in [-1., 1.] {
        let q = magnet + X * 0.051 * s;
        let north = (s as f64) * p[1] > 0.;
        r.block(
            q,
            vec3(0.102, 0.085, 0.094),
            if north { PINK } else { BLUE },
        );
        r.label(q + Z * 0.05, 0.095, if north { "N" } else { "S" }, INK);
    }
    r.rod(axis - X * 0.91, axis + X * 0.91, 0.009, STEEL);
    for sign in [-1., 1.] {
        let stem = axis + X * 0.91 * sign;
        r.rod(stem, stem - Y * 0.28 - Z * 0.10, 0.016, STEEL);
        let post = axis + X * sign * 0.065 - Y * 0.22 + Z * 0.21;
        r.rod(
            post,
            post + Z * 0.06,
            0.018,
            if sign * p[2] as f32 > 0. { PINK } else { BLUE },
        );
    }
    r.rod(magnet, magnet + Z * 0.323 - Y * 0.098, 0.007, STEEL);
    r.rod(
        magnet + Z * 0.30 - Y * 0.098,
        magnet + Z * 0.35 - Y * 0.098,
        0.024,
        WHITE,
    );
    r.handle(magnet + Z * 0.363 - Y * 0.098, 3, WHITE);
    r.dial(vec3(0.72, 0.47, 0.), 0, p[0] as f32 * 20., GOLD);
    r.label(vec3(0.47, 0.47, 0.), 0.24, "速度", GOLD);
    r.dial(vec3(-0.74, 0.47, 0.), 1, p[1] as f32 * TAU / 4., PINK);
    r.label(vec3(-0.48, 0.47, 0.), 0.25, "翻极", PINK);
    let probe = point(f.balls[0].0);
    r.rod(probe, probe + Z * 0.42, 0.005, GOLD);
    r.block(probe + Z * 0.42, vec3(0.07, 0.045, 0.019), GOLD);
    r.handle(probe + Z * 0.44, 4, GOLD);
    for &(a, b, c) in &f.lines {
        if a[0] == 0. && a[1] == b[1] && a[2] == b[2] && (c == MINT || c == PINK) {
            r.line(point(a), point(b), c);
        }
    }
    let t = g.moment() as f64 / 300.;
    // Same coil and sign conventions as the meter. Position alignment is a
    // change of abscissa, never a second time integral. Shade measured B only.
    let half = g.probe;
    for (j, center) in [-0.454, 0.454].into_iter().enumerate() {
        let map = |u: f64, y: f64, offset: f32| {
            vec3(
                center + 0.805 * (u as f32 - 0.5),
                -0.36 + y as f32,
                0.083 + offset,
            )
        };
        r.line(map(0., 0., 0.), map(1., 0., 0.), STEEL);
        r.label(
            vec3(center, -0.56, 0.08),
            0.84,
            if j == 0 {
                "时间 0–4 s"
            } else {
                "位置 −0.2–0.2 m"
            },
            WHITE,
        );
        for (reference, params) in [
            (true, g.comparisons.get(&24).map(|a| &a.params)),
            (false, Some(p)),
        ] {
            let Some(q) = params else { continue };
            let mut last: Option<[Vec3; 2]> = None;
            for k in 0..=160 {
                let u = k as f64 / 160.;
                let raw_x = if j == 0 {
                    q[3] + u * 4. * q[0]
                } else {
                    0.4 * u - 0.2
                };
                if raw_x < q[3] || j == 1 && q[0] == 0. {
                    continue;
                }
                let (e, phi) = em::emf(raw_x.min(0.2), if raw_x > 0.2 { 0. } else { q[0] }, q[1]);
                let z = if reference { 0.004 } else { 0.012 };
                let dots = [map(u, 4. * e * q[2], z), map(u, 1360. * phi, z)];
                if let Some([a, b]) = last {
                    if !reference || k % 3 == 1 {
                        r.line(a, dots[0], if reference { PINK } else { MINT });
                        r.line(b, dots[1], if reference { WHITE } else { GOLD });
                    }
                    if j == 0
                        && !reference
                        && u * 4. <= t
                        && raw_x <= 0.2
                        && ((half == 1 && raw_x <= 0.) || (half == 2 && raw_x > 0.))
                    {
                        let mut v = a;
                        v.y = -0.36;
                        let mut w = dots[0];
                        w.y = -0.36;
                        r.quad([a, v, w, dots[0]].map(|pt| pt - Z * 0.015), 0x357272);
                    }
                }
                last = Some(dots);
            }
        }
        let u = if j == 0 {
            t / 4.
        } else {
            (x as f64 / 4. + 0.2) / 0.4
        };
        r.line(map(u, -0.145, 0.02), map(u, 0.145, 0.02), WHITE);
    }
    r.label(
        vec3(0.438, -0.66, 0.08),
        0.94,
        "A 虚线 · 青电压 金磁通",
        BLUE,
    );
    r.arrow(Y * 0.54, Y * 0.54 + X * 0.24, 0.006, WHITE);
    r.label(vec3(-0.175, 0.54, 0.), 0.31, "+ 法向", WHITE);
    let [entry, exit] = em::coil_areas(p, t);
    super::tile(
        r.b,
        1.08,
        -0.025,
        1.08,
        ["分段积分 · 选进入", "显示进入 · 选离开", "显示离开 · 收起"][half.min(2) as usize],
        Some(Probe((half + 1) % 3)),
        BLUE,
    );
    r.label(
        vec3(-0.568, 0.324, 0.136),
        0.75,
        "拖磁体 · 每格 0.025 m",
        WHITE,
    );
    // Sample a radial strip clipped to the actual aperture. This local estimate
    // uses the probe reading, not the analytic whole-coil flux.
    let inner = (p[4] - 0.0005).max(0.);
    let outer = (p[4] + 0.0005).min(0.04);
    let area = std::f64::consts::PI * (outer * outer - inner * inner);
    let rim = axis + X * 0.058;
    r.tube(
        rim,
        rim + X * 0.004,
        (outer * 7.) as f32,
        (inner * 7.) as f32,
        GOLD,
    );
    r.label(
        vec3(-0.442, -0.66, 0.12),
        0.97,
        format!("探环估计 {:+.3} μWb", area * f.readings[3].1 * 1e6),
        GOLD,
    );
    r.rack(
        -0.14,
        format!("进 {:+.5} / 出 {:+.5} V·s", entry, exit),
        GOLD,
    );
    r.rack(
        -0.255,
        format!(
            "探针 {:+.4} mT · {}",
            f.readings[3].1 * 1000.,
            if p[2] < 0. { "反接" } else { "正接" }
        ),
        GOLD,
    );
    r.rack(
        -0.37,
        format!(
            "{} {:+.2} mV",
            if p[0] == 0. || p[3] + t * p[0] > 0.2 {
                "静止"
            } else if x >= 0.8 {
                "触端瞬间"
            } else {
                "开路"
            },
            f.readings[5].1
        ),
        MINT,
    );
}

fn potential(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&26].params;
    let volts = f.readings[1].1;
    let at = |q: [f64; 3]| point(q) * 0.79 + Y * 0.13;
    let cut = g.probe == 1;
    if !g.drawing.is_empty() {
        // Isolate the drawing board while the stylus is down. Do not mix the
        // working-plane paths with the depth-displaced probes behind them.
        let origin = g.drawing[0];
        let last = origin + X * (0.88 * 0.79 * 1.4);
        for mode in [0., 1.] {
            for j in 0..48 {
                let pos = |n: i32| {
                    let u = n as f32 / 48.;
                    origin.lerp(last, u)
                        + Y * (0.88 * 0.79 * mode * 0.36 * (std::f32::consts::PI * u).sin())
                };
                r.b.lines
                    .push((pos(j), pos(j + 1), if mode == 0. { MINT } else { GOLD }));
            }
        }
        for pair in g.drawing.windows(2) {
            r.b.lines
                .push((pair[0] + Z * 0.008, pair[1] + Z * 0.008, WHITE));
        }
        r.b.beads
            .extend([(origin, 0.014, MINT), (last, 0.014, GOLD)]);
        r.rack(0.19, "同起终点 · 青直金弧", WHITE);
        r.rack(0.05, "白线是手绘路径，松开吸附", MINT);
        return;
    }
    // The source pair is axisymmetric. Solve a meridian from the actual
    // voltage, then rotate it about the dipole axis. The midplane is exact.
    if volts.abs() < 1e-8 {
        for j in -5..=5 {
            let h = j as f32 * 0.065;
            r.line(
                vec3(0., 0.13 + h, -0.325),
                vec3(0., 0.13 + h, if cut { 0. } else { 0.325 }),
                BLUE,
            );
            if !cut || h <= 0. {
                r.line(vec3(0., -0.195, h), vec3(0., 0.455, h), BLUE);
            }
        }
    } else {
        let side = volts.signum();
        let mut prev: Option<[f64; 3]> = None;
        for i in 0..=24 {
            let (s, c) = (std::f64::consts::PI * i as f64 / 24.).sin_cos();
            let pos = |d: f64| [side * (d * c - p[1]), d * s, 0.];
            let mut hi = if c > 0. { 0.62f64.min(p[1] / c) } else { 0.62 };
            if em::dipole(pos(hi), p[1]).0.abs() > volts.abs() {
                prev = None;
                continue;
            }
            let mut lo = 0.;
            for _ in 0..28 {
                let mid = 0.5 * (lo + hi);
                if em::dipole(pos(mid), p[1]).0.abs() > volts.abs() {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            let [x, y, _] = pos(hi);
            let ring = |j: i32| {
                let (s, c) = (std::f64::consts::TAU * j as f64 / 24.).sin_cos();
                at([x, c * y, s * y])
            };
            for j in if cut { 12..24 } else { 0..24 } {
                let color = if side > 0. { 0x844854 } else { 0x336799 };
                if i % 3 == 0 {
                    r.line(ring(j), ring(j + 1), color);
                }
                if j % 4 == 0
                    && let Some([old_x, old_y, _]) = prev
                {
                    let (a, b) = (std::f64::consts::TAU * j as f64 / 24.).sin_cos();
                    r.line(ring(j), at([old_x, b * old_y, a * old_y]), color);
                }
            }
            prev = Some(pos(hi));
        }
    }
    let fraction = g.moment() as f32 / 1200.;
    let axis = vec3(-0.74, -0.443, 0.21);
    r.line(axis, axis + 1.48 * X, STEEL);
    for mode in [0., 1.] {
        let mut prev = None;
        let color = if mode == 0. { MINT } else { GOLD };
        for k in 0..=96 {
            let u = k as f64 / 96.;
            let (q, e) = em::probe_path(mode, p[1], u);
            let dot = axis + X * (u as f32 * 1.48) + Y * (e as f32 * 0.00032);
            if let Some((a, b)) = prev {
                if mode == p[0] || k % 2 == 0 {
                    r.line(a, at(q), color);
                }
                r.line(b, dot, color);
            }
            prev = Some((at(q), dot));
        }
    }
    let mark = axis + X * fraction * 1.48;
    r.line(mark - Y * 0.119, mark + Y * 0.147, WHITE);
    r.socket(vec3(-0.769, 0.389, 0.27), Probe(u16::from(!cut)), WHITE);
    r.label(
        vec3(-0.728, 0.535, 0.26),
        0.435,
        if cut {
            "合上等势壳"
        } else {
            "剖切等势壳"
        },
        WHITE,
    );
    let probe = at(f.balls[0].0);
    for &(q, rad, c) in &f.balls[1..] {
        let q = at(q);
        r.ball(q, rad as f32, c);
        r.label(q + Z * 0.055, 0.09, if c == PINK { "+" } else { "−" }, INK);
    }
    if let Some(a) = g.reference_at_cursor() {
        let before = at(a.balls[0].0);
        if before.distance(probe) > 0.045 {
            r.tube(before - Z * 0.012, before + Z * 0.012, 0.043, 0.03, MINT);
            r.line(before, probe, STEEL);
        }
    }
    r.ball(probe, 0.03, GOLD);
    r.rod(probe, probe + Z * 0.37, 0.009, STEEL);
    r.handle(probe + Z * 0.393, 0, GOLD);
    if g.runs[&26].tick > 0 {
        let handle = probe + Z * 0.398 + Y * 0.177;
        r.line(probe + Z * 0.37, handle, MINT);
        r.socket(handle, Probe(4000), MINT);
    }
    let pen = vec3(-0.74, 0.253, 0.43);
    r.socket(pen, Probe(4100), MINT);
    let source = at(f.balls[2].0);
    r.rod(source, source - Y * 0.19 + Z * 0.304, 0.013, COPPER);
    r.handle(source - Y * 0.19 + Z * 0.34, 1, WHITE);
    r.rack(
        0.35,
        ["直路 · 青色", "弧路 · 金色", "等势面 x=0"][p[0] as usize],
        GOLD,
    );
    r.rack(0.2, "青环描线 · 金柄切路 · 铜杆调源距", WHITE);
    r.rack(
        0.04,
        format!("探针等势壳 {volts:+.2} V"),
        if volts >= 0. { PINK } else { BLUE },
    );
    r.rack(-0.12, format!("切向场  {:+.3} V/m", f.readings[3].1), MINT);
    r.rack(
        -0.27,
        format!("积分残差  {:+.3e} nJ", f.readings[0].1 - f.readings[2].1),
        GOLD,
    );
    r.rack(-0.414, "切向场 V/m · 0–4 s 青直金弧", WHITE);
}

fn helix(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&27].params;
    let q = point(f.balls[0].0);
    let radius = f.readings[0].1 as f32 * 0.7;
    let pitch = 0.42 * f.readings[4].1 as f32;
    let station = X * q.x;
    let emitter = point(f.lines[0].0);
    let launcher = vec3(1., 0., -(p[0] * p[1]) as f32).normalize();
    r.block(-X * 0.89, vec3(0.042, 0.97, 0.11), SLATE);
    r.rod(emitter - launcher * 0.105, emitter, 0.039, STEEL);
    r.rod(emitter, emitter + launcher * 0.095, 0.023, COPPER);
    for &(a, b, c) in &f.lines {
        if c == BLUE || c == WHITE {
            r.line(point(a), point(b), c);
        }
    }
    if let Some(a) = g.reference_at_cursor() {
        for &(u, v, c) in a.lines.iter().step_by(2) {
            if c == BLUE {
                r.line(point(u), point(v), 0x93586b);
            }
        }
        if let Some(&(q, _, _)) = a.balls.first() {
            let q = point(q);
            r.tube(q - Z * 0.007, q + Z * 0.007, 0.033, 0.026, PINK);
        }
    }
    let hoop = |r: &mut Rig, at: Vec3, col| {
        r.tube(at - X * 0.008, at + X * 0.008, radius + 0.013, radius, col)
    };
    hoop(r, station, STEEL);
    if g.runs[&27].tick > 0 {
        let knob = station + Z * (radius + 0.079);
        r.rod(station + Z * radius, knob, 0.011, GOLD);
        r.socket(knob + Z * 0.022, Probe(4000), MINT);
    }
    let latch = vec3(0.0, -0.466, 0.198);
    r.socket(latch, Probe(u16::from(g.probe != 1)), GOLD);
    r.label(latch + X * 0.253, 0.35, "测螺距", GOLD);
    let scale = vec3(-0.85, -0.364, 0.);
    r.arrow(scale, scale + 1.73 * X, 0.005, WHITE);
    for j in 0..=40 {
        let q = scale + X * j as f32 * 0.042;
        r.line(q, q + Y * if j % 5 == 0 { 0.047 } else { 0.018 }, WHITE);
    }
    if g.probe == 1 {
        let other = station + X * if q.x + pitch <= 0.83 { pitch } else { -pitch };
        hoop(r, other, GOLD);
        let line = vec3(0., -0.304, 0.);
        r.line(line + other, line + station, GOLD);
        for pos in [station, other] {
            r.line(pos, line + pos, GOLD);
        }
    }
    r.ball(q, 0.023, MINT);
    let (_, head, _) = f.lines.last().unwrap();
    let v = point(*head) - q;
    r.arrow(q, q + v, 0.009, GOLD);
    r.arrow(q, q + (station - q).normalize() * 0.103, 0.009, PINK);
    r.handle(emitter + Z * 0.129, 0, WHITE);
    r.dial(vec3(0., 0.5, 0.18), 1, p[1] as f32 * TAU / 4., BLUE);
    r.label(vec3(0.31, 0.51, 0.18), 0.34, "电荷符号", BLUE);
    r.label(
        vec3(-0.461, -0.537, 0.),
        0.773,
        "B 向右 · 大格 0.5 m",
        WHITE,
    );
    // Rotate the velocity projection into the reader's view, preserving
    // orthogonality instead of measuring an angle in a perspective image.
    let center = vec3(0.711, 0.465, 0.187);
    let radial = vec3(0., q.y, q.z);
    let project = |a: Vec3| center + X * a.z + Y * a.y;
    let speed = p[0] as f32 * 0.06;
    r.tube(center - Z * 0.004, center, speed + 0.005, speed, STEEL);
    r.arrow(center, project(v * 0.5), 0.005, GOLD);
    r.arrow(center, project(-radial.normalize() * 0.115), 0.005, PINK);
    r.rack(
        0.18,
        format!("发射角 {:.1}°", p[0].atan().to_degrees()),
        MINT,
    );
    r.rack(0.04, "速度圆 · 金色速度 / 粉色力", GOLD);
    r.rack(
        -0.1,
        format!("夹角  {:.2}°", v.angle_between(station - q).to_degrees()),
        WHITE,
    );
    r.rack(-0.24, format!("动能  {:.3} J", f.readings[3].1), BLUE);
    r.rack(-0.38, format!("螺距  {:.3} m", f.readings[4].1), WHITE);
}

fn rc(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&28].params;
    let voltage = f.readings[0].1 as f32;
    for side in [-1., 1.] {
        let center = X * side * 0.16;
        r.block(center, vec3(0.026, 0.51, 0.36), COPPER);
        r.rod(center, X * side * 0.81, 0.009, STEEL);
        r.rod(X * side * 0.81, X * side * 0.81 + Y * 0.48, 0.009, STEEL);
        let corner = X * side * 0.81 + Y * 0.48;
        let terminal = X * side * 0.035 + Y * 0.48;
        r.rod(corner, terminal, 0.009, STEEL);
        r.block(
            terminal,
            vec3(0.02, if side < 0. { 0.19 } else { 0.1 }, 0.079),
            GOLD,
        );
        r.label(
            center - Y * 0.302 + Z * 0.406,
            0.16,
            if side < 0. { "+" } else { "−" },
            WHITE,
        );
    }
    let close = vec3(0.49, 0.48, 0.056);
    r.rod(close - X * 0.095, close + X * 0.095, 0.018, COPPER);
    r.socket(
        close + Z * 0.041,
        if g.moment() == 0 { Run } else { Reset },
        MINT,
    );
    r.label(
        close - Y * 0.119,
        0.426,
        if g.moment() == 0 {
            "合闸计时"
        } else {
            "重新放电"
        },
        MINT,
    );
    r.rod(vec3(-0.63, 0.48, 0.), vec3(-0.36, 0.48, 0.), 0.042, COPPER);
    r.handle(vec3(-0.50, 0.48, 0.067), 0, GOLD);
    r.handle(vec3(0.16, 0., 0.24), 1, WHITE);
    for &(a, b, c) in &f.lines {
        if c == GOLD {
            r.arrow(point(a), point(b), 0.005, c);
        }
    }
    let start = -X * 0.5;
    let latch = r.slide(g, 0, vec3(-0.5, -0.18, 0.417), vec3(0., -0.18, 0.417), PINK);
    let open = g.mounted & 1 != 0;
    let tip = latch.x * X;
    let moving = g.fitting.is_some();
    let radius = 0.354;
    r.tube(
        start - X * 0.012,
        start + X * 0.01,
        radius + 0.01,
        radius,
        MINT,
    );
    for i in 0..28 {
        let (s, c) = (i as f32 * TAU / 28.).sin_cos();
        let edge = radius * (Y * c + Z * s);
        r.line(start + edge, start, BLUE);
        if open || moving {
            // Do not display a completed flux surface while crossing a plate.
            if i % 4 == 0 && s < 0.05 {
                r.line(start + edge, tip + edge, PINK);
            }
            if !moving && i % 4 == 0 {
                r.line(tip + edge, tip + edge * 0.75, PINK);
            }
        }
    }
    r.line(latch, tip + Z * radius, PINK);
    if open || moving {
        r.tube(
            tip - X * 0.003,
            tip + X * 0.003,
            radius + 0.005,
            radius,
            PINK,
        );
    }
    r.label(
        vec3(-0.414, -0.50, 0.13),
        1.0,
        if open {
            "向左拖回粉色跨面"
        } else {
            "拖粉圈到板间"
        },
        PINK,
    );
    r.rack(0.35, "同边界 · 理想阶跃合闸", WHITE);
    r.rack(0.22, format!("板压达到  {:.2}%", 20. * voltage), GOLD);
    r.rack(0.08, format!("时间常数  {:.3} s", p[0] * p[1]), BLUE);
    r.rack(-0.07, "介质无自由电荷穿过", WHITE);
    let mu = 1. / (8.8541878128e-12 * 299792458_f64.powi(2));
    r.rack(-0.22, format!("蓝面 {:.3e} T m", f.readings[3].1), BLUE);
    if open {
        r.rack(
            -0.37,
            format!("粉面 {:.3e} T m", mu * f.readings[2].1),
            PINK,
        );
    }
}

fn resonance(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&29].params;
    let exploded = (1..=3).contains(&g.probe);
    let at = |x| vec3(x, 0.52, 0.);
    let left = at(-0.78);
    let right = at(0.78);
    let supply = vec3(0., 0.283, -0.226);
    for (q, s) in [(left, -1.), (right, 1.)] {
        let elbow = q.with_z(-0.226).with_y(0.283);
        r.rod(q, elbow, 0.008, STEEL);
        r.rod(elbow, supply + X * s * 0.055, 0.008, STEEL);
    }
    r.rod(supply - Z * 0.03, supply, 0.062, SLATE);
    r.label(supply + Z * 0.012, 0.13, "~", WHITE);
    let tray = vec3(-0.82, 0.301, 0.213);
    r.socket(tray, Probe(if exploded { 0 } else { 1 }), GOLD);
    r.label(
        tray + X * 0.214,
        0.29,
        if exploded { "装回" } else { "拆看" },
        GOLD,
    );
    let shift = |stage| {
        if exploded && g.probe <= stage {
            Z * 0.243
        } else {
            Vec3::ZERO
        }
    };
    r.rod(at(-0.78), at(-0.56), 0.012, STEEL);
    r.rod(at(-0.56) + shift(1), at(-0.30) + shift(1), 0.038, COPPER);
    r.rod(at(-0.3), at(-0.17), 0.012, STEEL);
    let coil = |k: f32| {
        at(-0.17 + k * 0.0035) + 0.05 * (Y * (k * TAU / 14.).cos() + Z * (k * TAU / 14.).sin())
    };
    for j in 0..98 {
        r.line(
            coil(j as f32) + shift(2),
            coil((j + 1) as f32) + shift(2),
            COPPER,
        );
    }
    r.rod(at(0.17), at(0.40), 0.012, STEEL);
    r.rod(at(0.46), at(0.78), 0.012, STEEL);
    for x in [0.4, 0.46] {
        r.rod(at(x) + shift(3), at(x + 0.01) + shift(3), 0.074, GOLD);
    }
    r.dial(vec3(0.59, 0.201, 0.1), 0, p[0] as f32 * TAU / 120., GOLD);
    for (x, j) in [(-0.43, 1), (0., 3), (0.43, 2)] {
        let stage = [0, 1, 3, 2][j];
        let shift = shift(stage);
        let grip = at(x) + Z * 0.102 + shift;
        if exploded && g.probe == stage {
            r.socket(grip, Probe(if stage == 3 { 4 } else { stage + 1 }), GOLD);
        } else {
            r.handle(grip, j, WHITE);
        }
        if exploded {
            r.line(at(x), at(x) + shift, WHITE);
            r.label(at(x) - Y * 0.092, 0.19, ["", "R", "C", "L"][j], WHITE);
        }
    }
    let direction = (point(f.lines[0].1) - point(f.lines[0].0)).normalize();
    if let Some(old) = g.reference_at_cursor() {
        for &(a, b, c) in old.lines.iter().take(3) {
            r.line(
                point(a) - Z * 0.023,
                point(b) - Z * 0.023,
                if c == MINT { 0x3e9b87 } else { 0x9d8b8d },
            );
        }
    }
    for &(a, b, c) in &f.lines {
        if c == BLUE {
            r.line(point(a), point(b), BLUE);
        } else {
            let offset = if c == PINK {
                Z * 0.023 + direction * 0.044
            } else {
                Vec3::ZERO
            };
            r.line(point(a), point(a) + offset, c);
            r.arrow(point(a) + offset, point(b) + offset, 0.007, c);
        }
    }
    // At half power the reactance magnitude equals R. Draw only the two
    // known crossings inside the actual 1–100 Hz scan.
    for sign in [-1., 1.] {
        let w = ((p[1].powi(2) + 4. * p[3] / p[2]).sqrt() + sign * p[1]) / (2. * p[3]);
        let freq = w / std::f64::consts::TAU;
        if (1.0..=100.0).contains(&freq) {
            let q = vec3(
                0.08 + 0.008 * freq as f32,
                -0.35 + 4. / (std::f32::consts::SQRT_2 * p[1] as f32),
                0.,
            );
            r.tube(q - Z * 0.003, q + Z * 0.003, 0.015, 0.009, GOLD);
        }
    }
    r.ball(point(f.balls[0].0), 0.023, WHITE);
    r.handle(point(f.balls[0].0) + Z * 0.053, 0, WHITE);
    let peak = point(f.balls[0].0) + Z * 0.189;
    let tab = r.slide(g, 0, peak + X * 0.148, peak + X * 0.148 - Y * 0.231, MINT);
    r.line(peak - Z * 0.131, tab, MINT);
    if g.mounted & 1 != 0 {
        let level = f.readings[3].1.max(f.readings[4].1).max(0.001);
        for (j, col) in [GOLD, PINK].into_iter().enumerate() {
            let q = vec3(-0.851 + j as f32 * 0.117, -0.502, 0.206);
            let len = 0.354 * (f.readings[3 + j].1 / level) as f32;
            r.rod(q, q + Y * len.max(0.001), 0.026, col);
        }
        r.label(vec3(-0.591, -0.592, 0.184), 0.71, "能量比 金磁 粉电", WHITE);
    }
    for j in 0..=10 {
        let q = vec3(0.08 + j as f32 * 0.08, -0.35, 0.);
        r.line(q, q - Y * 0.026, STEEL);
    }
    r.label(vec3(0.43, -0.47, 0.), 0.91, "频响 1–100 Hz", BLUE);
    r.label(vec3(0.43, -0.57, 0.), 0.91, "空环为半功率点", GOLD);
    r.rack(0.09, "青电阻同相 · 金电感 / 粉电容", WHITE);
    r.rack(-0.05, format!("磁场能  {:.4} J", f.readings[3].1), GOLD);
    r.rack(-0.18, format!("电场能  {:.4} J", f.readings[4].1), PINK);
    r.rack(
        -0.31,
        format!(
            "谐振频率  {:.3} Hz",
            1. / (std::f64::consts::TAU * (p[2] * p[3]).sqrt())
        ),
        MINT,
    );
    r.rack(
        -0.44,
        if exploded {
            "按金圈装回 R L C · 闭路预测"
        } else {
            "电流为参考 · 细线为 A"
        },
        BLUE,
    );
}

fn generator(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&30].params;
    for sign in [-1., 1.] {
        let pole = vec3(0., 0., sign * 0.64);
        r.block(
            pole,
            vec3(0.17, 0.52, 0.052),
            if sign > 0. { BLUE } else { PINK },
        );
        r.label(
            pole + Z * 0.051 + Y * 0.337,
            0.16,
            if sign > 0. { "S" } else { "N" },
            WHITE,
        );
    }
    r.rod(-Y * 0.44, Y * 0.44, 0.014, STEEL);
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == MINT || c == GOLD {
            r.rod(a, b, 0.012, COPPER);
        } else if c == PINK {
            r.arrow(a, b, 0.009, PINK);
        }
    }
    let handle = point(f.handles[0].0);
    for j in 0..=24 {
        let (s, c) = (j as f32 * TAU / 24.).sin_cos();
        let v = X * c + Z * s;
        r.line(
            Y * 0.443 + v * 0.30,
            Y * 0.443 + v * if j % 6 == 0 { 0.351 } else { 0.323 },
            GOLD,
        );
    }
    let crank = Y * 0.437 + handle * 0.7;
    r.rod(Y * 0.437, crank, 0.012, STEEL);
    r.rod(crank, crank + Y * 0.077, 0.024, GOLD);
    r.handle(crank + Y * 0.077 + Z * 0.044, 0, GOLD);
    // Keep the load switch on the bench, outside the rotating magnet assembly.
    let mut r = Rig::new(r.b, 0.);
    let hinge = vec3(0.772, -0.3, 0.343);
    let lever = hinge + Y * 0.2 + X * p[2] as f32 * 0.105;
    r.block(hinge, vec3(0.19, 0.08, 0.1), SLATE);
    r.rod(hinge, lever, 0.017, COPPER);
    r.handle(lever + Z * 0.036, 2, MINT);
    r.label(hinge - Y * 0.132, 0.40, "负载开关", MINT);
    let pivot = vec3(-0.664, 0.121, 0.375);
    let angle = (std::f64::consts::TAU * p[0] * g.moment() as f64 / 400.) as f32;
    let grip = pivot + 0.151 * vec3(angle.cos(), angle.sin(), 0.);
    r.tube(pivot - Z * 0.074, pivot - Z * 0.056, 0.177, 0.16, STEEL);
    r.rod(pivot - Z * 0.051, grip - Z * 0.051, 0.012, COPPER);
    r.rod(grip - Z * 0.051, grip - Z * 0.013, 0.023, COPPER);
    r.socket(grip, Probe(4101), MINT);
    r.label(
        pivot + Y * 0.246,
        0.48,
        if g.playing {
            "恒速驱动"
        } else {
            "手摇转角"
        },
        MINT,
    );
    r.rack(0.19, "上柄调频 · 左轮控角 · 右开关", WHITE);
    r.rack(0.045, format!("机械输入  {:.3} W", f.readings[3].1), GOLD);
    r.rack(-0.1, format!("焦耳热  {:.3} W", f.readings[4].1), MINT);
    // For the configured constant-speed ideal loop, integrate sin² over one turn.
    let cycle = (1. - p[2]) * std::f64::consts::TAU.powi(2) * p[0] / (2. * p[1]);
    r.rack(-0.39, format!("模型整周 功=热 {cycle:.3} J"), BLUE);
    let pads = [-Y * 0.334, -Y * 0.41];
    let terminal = hinge + Y * 0.2;
    for q in pads {
        r.rod(q, q - Y * 0.018, 0.034, COPPER);
    }
    r.rod(hinge, pads[0], 0.008, COPPER);
    let elbow = vec3(0.702, -0.46, 0.198);
    r.rod(pads[1], elbow, 0.008, COPPER);
    r.rod(elbow, terminal, 0.008, COPPER);
    r.block((hinge + pads[0]) * 0.5, vec3(0.21, 0.053, 0.055), GOLD);
    // Plot the two independent power identities versus rotor angle.
    let base = vec3(-0.881, -0.541, 0.198);
    let scale = 0.092 / (std::f64::consts::TAU * p[0]).powi(2) * p[1];
    let at = |j: i32, axis: i32| {
        let a = std::f64::consts::TAU * j as f64 / 48.;
        let w = std::f64::consts::TAU * p[0];
        let current = w * a.sin() * (1. - p[2]) / p[1];
        let y = if axis == 0 {
            current * a.sin() * w
        } else {
            current * current * p[1]
        };
        base + X * (0.016 * j as f32) + Y * ((y * scale) as f32 + 0.13 * axis as f32)
    };
    for j in 0..48 {
        for k in 0..2 {
            r.line(at(j, k), at(j + 1, k), if k == 0 { GOLD } else { MINT });
        }
    }
    let axis = base + X * ((p[0] * g.moment() as f64 / 400.).fract() as f32 * 0.768);
    r.line(axis, axis + Y * 0.233, WHITE);
    r.label(
        base - Y * 0.056 + X * 0.348,
        0.816,
        "0–360° · 上热下功",
        WHITE,
    );
    r.rack(
        -0.25,
        if p[2] == 1. {
            "开路无阻转力偶"
        } else {
            "粉箭头为磁力偶"
        },
        PINK,
    );
}

fn poynting(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&31].params;
    let face = glam::Quat::from_rotation_x(0.44);
    for (j, &(a, b, c)) in f.lines.iter().enumerate() {
        if c == WHITE {
            continue;
        }
        if j % 9 < 3 {
            r.arrow(face * point(a), face * point(b), 0.004, c);
        } else {
            r.line(face * point(a), face * point(b), c);
        }
    }
    let meter = X * p[1] as f32 * 0.8;
    for (j, center) in [Vec3::ZERO, meter].into_iter().enumerate() {
        r.tube(
            center - X * 0.009,
            center + X * 0.009,
            0.33,
            0.318,
            if j == 0 { STEEL } else { MINT },
        );
        let pos = center - Y * 0.335;
        r.block(pos, vec3(0.052, 0.086, 0.07), STEEL);
        if j == 1 {
            r.handle(pos + Z * 0.068, 1, MINT);
        }
    }
    r.dial(vec3(-0.68, 0.42, 0.), 2, p[2] as f32, GOLD);
    r.label(vec3(-0.42, 0.42, 0.), 0.22, "偏振", GOLD);
    r.dial(vec3(-0.68, -0.33, 0.), 0, p[0] as f32, BLUE);
    r.label(vec3(-0.418, -0.33, 0.), 0.24, "振幅", BLUE);
    for j in -8..=8 {
        let q = vec3(j as f32 * 0.10, -0.51, 0.);
        r.line(q, q + Y * if j % 2 == 0 { 0.044 } else { 0.022 }, WHITE);
    }
    r.line(vec3(-0.80, -0.51, 0.), vec3(0.80, -0.51, 0.), STEEL);
    r.label(
        vec3(0., -0.60, 0.),
        1.81,
        "大格 0.25 m · 蓝 2.5 V/m · 金 8.34 nT",
        WHITE,
    );
    r.rack(0.085, "拖右探头改间距", WHITE);
    r.rack(-0.027, "青色能流 · 大格 35.4 mW/m²", WHITE);
    if let Some(b) = sample(f, "磁场幅值") {
        r.rack(
            -0.425,
            format!("B {:.3} nT · E/B {:.3e} m/s", b * 1e9, p[0] / b),
            GOLD,
        );
    }
    r.rack(
        -0.148,
        format!("瞬时  {:.3e} W/m²", sample(f, "瞬时能流").unwrap()),
        MINT,
    );
    r.rack(
        -0.286,
        if let Some(dt) = sample(f, "峰时差") {
            format!("双探头测速  {:.4e} m/s", p[1] / dt)
        } else {
            "驻波 · 单向测速失效".into()
        },
        GOLD,
    );
}
