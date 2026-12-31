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
    // Arc detector with fixed zero along the incoming beam.
    let arc = |a: f32, d: f32| center + (X * a.cos() + Y * a.sin()) * d;
    for k in 0..60 {
        let a = k as f32 * std::f32::consts::PI / 60.;
        let b = (k + 1) as f32 * std::f32::consts::PI / 60.;
        r.quad(
            [arc(a, 0.38), arc(a, 0.364), arc(b, 0.364), arc(b, 0.38)],
            SLATE,
        );
        if k % 5 == 0 {
            r.line(arc(a, 0.365), arc(a, 0.39), WHITE);
            if k % 10 == 0 {
                r.label(arc(a, 0.463), 0.164, format!("{}°", 3 * k), WHITE);
            }
        }
    }
    if let Some(old) = g.reference_at_cursor()
        && sample(&old, "布拉格残差").is_some_and(|x| x.abs() < 1e-8)
        && let Some(deg) = sample(&old, "散射角")
    {
        // A is an angular reference. Give it an independent inner track
        // so that equal bearings do not hide B's detector spot.
        let spot = arc(deg.to_radians() as f32, 0.284);
        r.tube(spot + Z * 0.015, spot + Z * 0.022, 0.027, 0.019, PINK);
    }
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
    let control = vec3(0.74, -0.36, 0.127);
    r.rod(end - Z * 0.038, control, 0.005, STEEL);
    r.handle(control, 1, WHITE);
    r.label(control - X * 0.219, 0.28, "波长", WHITE);
    r.label(vec3(-0.49, 0.591, 0.), 0.86, "晶体  /  正空间", MINT);
    r.label(vec3(0.443, 0.542, 0.), 0.8, "倒点阵与球面", BLUE);
    // Selector levers live on the foot of the screen. Only the single
    // selected slit moves on the arc, leaving the central ray unobstructed.
    r.block(vec3(-0.492, -0.36, 0.101), vec3(0.666, 0.166, 0.032), SLATE);
    for (j, deg) in [45_f32, 60., 75.].into_iter().enumerate() {
        let key = vec3(-0.702 + j as f32 * 0.21, -0.36, 0.14);
        let selected = g.probe == 11 + j as u16;
        if selected {
            for side in [-1., 1.] {
                let a = deg.to_radians() + 0.123 * side;
                r.rod(
                    arc(a, 0.338) + Z * 0.008,
                    arc(a, 0.39) + Z * 0.008,
                    0.006,
                    GOLD,
                );
            }
            r.rack(
                -0.461,
                format!(
                    "游标 {:.0}° · {}",
                    deg,
                    if sample(f, "布拉格残差").is_some_and(|v| v.abs() < 1e-8)
                        && sample(f, "散射角").is_some_and(|a| (a - deg as f64).abs() < 1e-8)
                    {
                        "命中"
                    } else {
                        "未命中"
                    }
                ),
                GOLD,
            );
        }
        r.b.tiles.push(Tile {
            at: r.map(key),
            width: 0.159,
            height: 0.104,
            text: format!("{deg}°"),
            action: Some(Probe(11 + j as u16)),
            color: if selected { MINT } else { GOLD },
        });
    }
    r.rack(0.205, "转铜柄 · 点底座移弧尺狭缝", WHITE);
    r.rack(0.071, format!("面距 {:.3} nm", p[0] * 1e9), MINT);
    let residual = sample(f, "布拉格残差").unwrap();
    if let Some(deg) = sample(f, "散射角") {
        r.rack(-0.343, format!("一级预测 {:.2}° · 内圈粉环 A", deg), MINT);
    }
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
    let origin = vec3(0.38, 0., -0.048);
    for axis in [X, Y] {
        r.arrow(origin - axis * 0.369, origin + axis * 0.416, 0.003, STEEL);
    }
    r.label(origin + vec3(0.434, -0.068, 0.), 0.141, "实", WHITE);
    r.label(origin + vec3(0.093, 0.392, 0.), 0.141, "虚", WHITE);
    let normal = Z
        .cross(point(f.handles[1].0) - origin.with_z(0.))
        .normalize();
    for &(a, b, c) in &f.lines {
        if a[0] < 0. {
            r.rod(at(a), at(b), 0.006, STEEL);
        } else if a[1] == -0.57 {
            r.rod(point(a), point(b), 0.033, c);
        } else {
            if c == PINK && point(a).distance(point(b)) < 1e-9 {
                // Equal and opposite amplitudes close at the original point.
                // Even a short offset stem would imply a spurious imaginary part.
                r.tube(origin + Z * 0.087, origin + Z * 0.091, 0.030, 0.025, PINK);
                r.rack(-0.265, "合振幅 0 · 原点粉环", PINK);
                continue;
            }
            let shift = if c == PINK {
                normal * 0.049
            } else if c == GOLD {
                -normal * 0.026
            } else {
                Vec3::ZERO
            };
            r.line(point(a), point(a) + shift, c);
            r.arrow(point(a) + shift, point(b) + shift, 0.006, c);
        }
    }
    for &(q, rad, c) in &f.balls {
        r.ball(if q[0] < 0. { at(q) } else { point(q) }, rad as f32, c);
    }
    r.handle(center + Z * 0.108, 0, GOLD);
    let detector = vec3(0.20 + 0.40 * p[1] as f32, -0.468, 0.132);
    r.handle(detector, 1, WHITE);
    for j in 0..2 {
        let pos = vec3(0.2 + 0.4 * j as f32, -0.594, 0.);
        r.label(pos, 0.22, ["100", "110"][j], WHITE);
        if let Some(old) = g.reference_at_cursor() {
            let q = pos + vec3(-0.07, 0.024, 0.);
            r.rod(q, q + Y * (0.04 * old.readings[j].1 as f32), 0.012, WHITE);
        }
    }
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
    r.rack(0.18, "拖探测环切换反射", WHITE);
    r.rack(
        0.031,
        if p[0] == 1. {
            "同种原子，100 峰消失"
        } else {
            "因子不同，100 峰可恢复"
        },
        MINT,
    );
    r.rack(-0.119, "粗柱 B · 细白柱 A", BLUE);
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
            let tip = point(q) + Z * 0.127 - Y * 0.13;
            r.rod(point(q), tip, 0.005, GOLD);
            r.handle(tip + Z * 0.018, j, WHITE);
        } else {
            let delta = if two && j == 0 {
                // Keep the mass grip above the chain, out of the optical
                // branch at k=0, including in the equal-mass comparison.
                Y * 0.173 + Z * 0.088
            } else {
                Vec3::ZERO
            };
            r.line(point(q), point(q) + delta, STEEL);
            r.handle(
                point(q) + Z * 0.056 + delta,
                j,
                if j == 0 { GOLD } else { WHITE },
            );
        }
    }
    r.block(vec3(0., -0.241, -0.047), vec3(1.76, 0.637, 0.027), INK);
    r.line(vec3(-0.8, -0.52, 0.), vec3(0.8, -0.52, 0.), STEEL);
    r.line(vec3(-0.8, -0.52, 0.), vec3(-0.8, 0.07, 0.), STEEL);
    let height = if two { 0.3 } else { 0.21 };
    for i in 0..=2 {
        let y = -0.52 + height * i as f32;
        r.line(vec3(-0.826, y, 0.014), vec3(-0.8, y, 0.014), WHITE);
        r.label(vec3(-0.906, y, 0.02), 0.115, i.to_string(), WHITE);
    }
    let detail = vec3(if two { 0.378 } else { 0.817 }, 0.535, 0.124);
    r.socket(detail, Probe(u16::from(g.probe != 1)), GOLD);
    if two && g.probe != 1 {
        r.label(detail - X * 0.409, 0.597, "点金圈放大首胞", GOLD);
    }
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
        let old = g.reference_at_cursor();
        if let Some(a) = old.as_ref() {
            for j in 0..2 {
                let q = point(a.balls[j].0);
                r.tube(q + Z * 0.048, q + Z * 0.053, 0.043, 0.038, WHITE);
            }
        }
        if g.probe == 1 {
            for j in 0..2 {
                let q = vec3(-0.814 + 0.304 * j as f32, 0.538, 0.07);
                let d = X * f.readings[j].1 as f32 * 0.478;
                r.ball(q + d, if j == 0 { 0.024 } else { 0.043 }, [MINT, GOLD][j]);
                r.arrow(q - Y * 0.049, q - Y * 0.049 + d, 0.005, [MINT, GOLD][j]);
                if let Some(old) = old.as_ref() {
                    r.arrow(
                        q + Y * 0.069,
                        q + Y * 0.069 + X * old.readings[j].1 as f32 * 0.478,
                        0.005,
                        WHITE,
                    );
                }
            }
        }
        r.rack(0.21, format!("光学支 {:.3} rad/s", f.readings[3].1), GOLD);
        r.rack(0.06, format!("声学支 {:.3} rad/s", f.readings[4].1), BLUE);
        r.rack(-0.09, "白线为质心 · 白环为 A", WHITE);
        r.rack(
            -0.24,
            if p[1].abs() < 1e-10 {
                if p[2] == 0. {
                    "零模 · 各原子同向等位移"
                } else {
                    "区中心光学模 · 质心不动"
                }
            } else if (p[1] - std::f64::consts::PI).abs() < 1e-10 {
                if (p[0] - 1.).abs() < 1e-10 {
                    "区边等质量 · 两支简并"
                } else if p[2] == 0. {
                    "区边声学支 · 重原子振动"
                } else {
                    "区边光学支 · 轻原子振动"
                }
            } else if p[2] == 0. {
                "声学支 · 相邻胞有相位差"
            } else {
                "光学支 · 相邻胞有相位差"
            },
            MINT,
        );
        r.rack(
            -0.385,
            format!("当前支间距 {:.4} rad/s", f.readings[3].1 - f.readings[4].1),
            BLUE,
        );
    } else {
        let packet = point(f.balls[48].0);
        // Independent x ruler for A. Project the envelope vertically onto
        // that ruler, clear of the selectable phase and group probes.
        if let Some(old) = g.reference_at_cursor() {
            let q = point(old.balls[48].0).with_y(0.588).with_z(0.);
            r.line(q.with_x(-0.59), q.with_x(0.265), STEEL);
            r.tube(q, q + Z * 0.006, 0.031, 0.023, WHITE);
            r.rack(
                0.405,
                format!("白环 A 包络  {:.3} m", old.readings[0].1),
                WHITE,
            );
        } else {
            r.rack(0.405, "拖下方色散点改变波矢", WHITE);
        }
        // The two stops move the selector from its holder onto the left
        // flank of the actual packet. Its aperture spans one Gaussian σ on
        // either side of the measured envelope, even while replaying.
        let sigma = model::lab::mat::PACKET_SIGMA_M;
        let extent = (sigma * 0.04) as f32;
        let dock = vec3(0.462, 0.557, 0.102);
        let latch = vec3(packet.x - extent, 0.557, 0.102);
        r.block(dock - Z * 0.045, vec3(0.141, 0.091, 0.023), STEEL);
        let grip = r.slide(g, 0, dock, latch, MINT);
        let selected = g.mounted & 1 != 0;
        if selected || g.fitting.is_some_and(|(id, _)| id == 0) {
            let at = |j: i32| {
                let (s, c) = (j as f32 * std::f32::consts::TAU / 48.).sin_cos();
                vec3(grip.x + extent * (1. + c), 0.24 + 0.151 * s, 0.051)
            };
            r.rod(grip - Z * 0.022, at(18), 0.004, STEEL);
            for j in 0..48 {
                r.line(at(j), at(j + 1), MINT);
            }
        }
        if selected && g.probe != 1 {
            let x = f.readings[0].1;
            r.rack(
                -0.268,
                format!("圈选 ±σ  {:.2} 至 {:.2} m", x - sigma, x + sigma),
                MINT,
            );
        } else if g.probe != 1 {
            r.rack(-0.268, "拖青圈选波包 · 金圈测位移", MINT);
        }
        r.rack(0.274, "金标包络中心，粉标波峰", WHITE);
        r.rack(0.144, format!("探针位移  {:.4} m", f.readings[3].1), GOLD);
        r.rack(0.014, "切线斜率表示群速", BLUE);
        let crest = f.balls.get(49).filter(|x| x.2 == PINK).map(|x| point(x.0));
        if let Some(crest) = crest {
            for (j, q, x, c) in [(2, packet, -0.096, GOLD), (3, crest, 0.096, PINK)] {
                let pin = q + vec3(x, 0.056, 0.146);
                r.line(q, pin, c);
                r.socket(pin, Probe(j), c);
                if g.probe == j {
                    r.line(q, q.with_y(0.143), c);
                    r.rack(
                        -0.391,
                        format!(
                            "{}  x={:.3} m",
                            if j == 2 { "包络" } else { "波峰" },
                            (q.x + 0.94) / 0.04
                        ),
                        c,
                    );
                }
            }
        }
        r.rack(
            -0.14,
            if g.probe == 1 {
                "下图纵轴 · 格点位移 ±0.12 m"
            } else {
                "色散纵轴 ω · rad/s"
            },
            MINT,
        );
        if g.probe == 1 {
            let run = &g.runs[&74];
            let p = &run.params;
            let mut rack = Rig::new(r.b, 0.);
            let center = vec3(1.235, -0.409, 0.086);
            rack.line(center, center + X * 1.019, STEEL);
            let point_at = |u: f64| {
                let d = model::lab::mat::lattice_probe(p[0], u * run.clock.0, p[1]) as f32;
                center + X * u as f32 + Y * d
            };
            for j in 0..84 {
                rack.line(
                    point_at(j as f64 / 84.),
                    point_at((j + 1) as f64 / 84.),
                    MINT,
                );
            }
            rack.ball(point_at(g.moment() as f64 / 1200.), 0.014, GOLD);
            rack.rack(-0.445, format!("格点 {:.0} 模型 · 0–18 s", p[1]), WHITE);
        }
    }
}

fn band(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&76].params;
    let axis = vec3(0.05, 0., -0.052);
    r.arrow(axis - Y * 0.46, axis + Y * 0.449, 0.003, STEEL);
    r.arrow(axis, axis + X * 0.69, 0.003, STEEL);
    for j in -2..=2 {
        let q = axis + Y * (j as f32 * 0.22);
        r.line(q - X * 0.017, q + X * 0.014, WHITE);
        let tick = if j == 0 {
            q - X * 0.085 + Y * 0.052 + Z * 0.118
        } else {
            q - X * 0.155 + Z * 0.041
        };
        r.label(tick, 0.10, j.to_string(), WHITE);
    }
    let centre = -0.51 * X;
    let loose = p[0].abs() < 1e-10 && g.probe == 1;
    for j in 0..64 {
        if loose && j == 0 {
            continue;
        }
        let at = |n: i32| {
            let a = n as f32 * std::f32::consts::TAU / 64.;
            centre + vec3(a.cos() * 0.32, a.sin() * 0.32, -0.052)
        };
        r.rod(at(j), at(j + 1), 0.009, SLATE);
    }
    if p[0].abs() < 1e-10 {
        let latch = vec3(-0.183, if loose { 0.194 } else { 0.023 }, 0.109);
        r.block(latch, vec3(0.056, 0.039, 0.045), COPPER);
        r.socket(latch + Z * 0.044, Probe(u16::from(!loose)), GOLD);
        r.rack(
            -0.04,
            if loose {
                "零跃迁 · 右端点扣合环"
            } else {
                "零跃迁 · 所有能级重合"
            },
            WHITE,
        );
    }
    for &(p, rad, c) in &f.balls {
        r.b.beads.push((r.map(point(p)), rad as f32 * 0.88, c));
    }
    for &(a, b, c) in &f.lines {
        if c == PINK {
            r.rod(point(a), point(b), 0.011, c);
        } else if a[0] < 0. && b[0] < 0. {
            let origin = point(a);
            let tail = centre + (origin - centre) * 0.811 + Z * 0.058;
            r.line(origin, tail, STEEL);
            let direction = (point(b) - origin).with_z(0.);
            r.arrow(
                tail,
                tail + direction * (10.4 / p[1] as f32).min(0.82),
                if p[1] > 20. { 0.0026 } else { 0.003 },
                c,
            );
        } else {
            r.line(point(a), point(b), c);
        }
    }
    r.dial(vec3(-0.53, -0.502, 0.), 0, p[0] as f32 * 4.71, GOLD);
    let selected = point(f.handles[1].0);
    let lever = selected + Z * 0.109;
    r.line(selected, lever, WHITE);
    r.handle(lever, 4, WHITE);
    let window = point(f.handles[2].0);
    r.block(
        window - Z * 0.021,
        vec3(0.68, p[3] as f32 * 0.44, 0.019),
        SLATE,
    );
    r.handle(window + Z * 0.047, 2, MINT);
    r.label(
        vec3(-0.52, 0.574, 0.),
        0.921,
        "格点相位 · 参考相位扫描",
        GOLD,
    );
    r.label(vec3(0.44, 0.566, 0.), 0.80, "E (eV) / ka 0 至 2π", MINT);
    if let Some(old) = g.reference_at_cursor() {
        let dot = point(old.handles[1].0);
        r.tube(dot - Z * 0.012, dot, 0.033, 0.026, PINK);
        r.rack(-0.445, format!("粉环 A 选态 {:.3} eV", dot.y / 0.22), PINK);
    }
    if p[0].abs() >= 1e-10 {
        r.rack(
            -0.043,
            format!(
                "态 {:.0} · 相邻相位 {:.3} rad",
                p[4],
                std::f64::consts::TAU * p[4] / p[1]
            ),
            WHITE,
        );
    }
    r.rack(-0.18, format!("窗态密度 {:.3} /eV", f.readings[3].1), MINT);
    r.rack(-0.32, "每箱 0.2 eV · 积分归一", PINK);
}

fn hall(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&77].params;
    let pose = Quat::from_rotation_x(-0.46);
    let at = |v| pose * point(v);
    let cut = g.probe == 1;
    let lifted = g.probe == 2;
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
        } else if p[0].abs() > 1e-10 {
            // Steady-state charge separation. Keep sign, encode |V_H| by
            // disk area and never depict an unevaluated switching transient.
            let size = 0.027 * (f.readings[1].1.abs() * 1602.176634).sqrt() as f32;
            r.b.beads.push((r.map(at(q)), size, c));
        }
    }
    for side in [-1., 1.] {
        let probe = pose * Y * (if lifted { 0.365 } else { 0.26 }) * side - X * 0.413;
        let meter = vec3(-0.389, side * if lifted { 0.513 } else { 0.413 }, 0.116);
        r.rod(probe, meter, 0.011, COPPER);
        r.block(meter, vec3(0.08, 0.041, 0.076), STEEL);
        r.label(
            meter + X * 0.139,
            0.181,
            if side > 0. { "黑 −" } else { "红 +" },
            if side > 0. { WHITE } else { PINK },
        );
    }
    let clamp = vec3(-0.394, -0.50, 0.224);
    r.socket(
        clamp,
        Probe(if lifted { 1 } else { 2 }),
        if lifted { GOLD } else { WHITE },
    );
    let switch = vec3(0.012, -0.433, 0.161);
    r.socket(switch, Probe(u16::from(!cut)), GOLD);
    r.arrow(
        vec3(-0.851, -0.385, 0.114),
        vec3(-0.583, -0.385, 0.114),
        0.008,
        MINT,
    );
    r.label(vec3(-0.735, -0.513, 0.155), 0.389, "I = 1 mA", MINT);
    if cut {
        // Steady, single-carrier Hall law. No fictitious transient dynamics.
        let hall = f.readings[1].1 as f32;
        for j in -4..=4 {
            let y = j as f32 * 0.065;
            let rise = -y / 0.52 * hall * 440.;
            let q = at([-0.50, y as f64, 0.]) + Z * 0.227;
            r.line(q, q + X * rise, if rise >= 0. { MINT } else { PINK });
        }
    }
    let chart = vec3(0.51, 0., -0.053);
    r.line(chart - X * 0.39, chart + X * 0.39, STEEL);
    r.line(chart - Y * 0.44, chart + Y * 0.44, STEEL);
    for j in -2..=2 {
        let q = chart + X * (0.195 * j as f32);
        r.line(q - Y * 0.018, q + Y * 0.018, WHITE);
    }
    if let Some(old) = g.reference_at_cursor() {
        let q = point(old.balls.last().unwrap().0);
        r.tube(q - Z * 0.012, q, 0.041, 0.036, WHITE);
    }
    r.dial(vec3(-0.761, 0.467, 0.), 0, p[0] as f32 * 2.35, GOLD);
    let source = at(f.handles[1].0);
    let grip = vec3(-0.846, 0.049, 0.204);
    r.line(source, grip, BLUE);
    r.handle(grip, 2, BLUE);
    r.label(vec3(0.493, 0.514, 0.), 0.928, "电压 V / 磁场 T", MINT);
    r.rack(
        0.09,
        if lifted {
            "探针抬起 · 表值为模型预测"
        } else {
            "稳态扫场 · 白环夹放探针"
        },
        WHITE,
    );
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
    r.rack(
        -0.437,
        if cut {
            "电势右正左负 · 读红减黑"
        } else {
            "点金圈剖切 · 每格 0.5 T"
        },
        WHITE,
    );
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
    if let Some(old) = g.reference_at_cursor() {
        if let Some(&(a, b, _)) = old.lines.iter().find(|line| line.2 == WHITE) {
            r.arrow(point(a) - Z * 0.03, point(b) - Z * 0.03, 0.004, PINK);
        }
    }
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
                let tip = point(a) + X * 0.141 + Z * 0.052;
                r.line(point(b), tip, WHITE);
                r.handle(tip, 2, WHITE);
            }
        } else {
            r.line(point(a), point(b), c);
        }
    }
    r.handle(point(f.handles[0].0) - Y * 0.04 + Z * 0.057, 1, WHITE);
    r.handle(point(f.handles[1].0) + Y * 0.04 + Z * 0.057, 0, GOLD);
    if g.runs[&78].tick > 0
        && let Some(&(_, tip, _)) = f.lines.iter().find(|line| line.2 == WHITE)
    {
        let q = point(tip);
        r.socket(q + Z * 0.161, Probe(4000), MINT);
        r.line(q, q + Z * 0.148, MINT);
    }
    r.label(vec3(-0.536, 0.573, 0.), 0.847, "下剪上调 · 胞间金键", GOLD);
    r.label(vec3(0.235, 0.557, 0.), 0.729, "复平面 q(k)", MINT);
    let ka = std::f64::consts::TAU * g.moment() as f64 / g.runs[&78].clock.1 as f64;
    r.rack(0.279, format!("布里渊区  ka = {ka:.4} rad"), MINT);
    r.rack(0.151, "拖青圈扫 ka · 拖谱线选态", WHITE);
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
    let spectrum = f
        .lines
        .iter()
        .filter(|l| l.0[0] == 0.77)
        .skip(11)
        .take(2)
        .map(|l| (l.0[1] - 0.14) / 0.13)
        .collect::<Vec<_>>();
    if spectrum.len() == 2 {
        r.rack(
            -0.275,
            format!("11/12  {:.5} / {:.5} eV", spectrum[0], spectrum[1]),
            BLUE,
        );
        if (spectrum[1] - spectrum[0]).abs() < 1e-10 {
            r.label(
                vec3(0.41, -0.256, 0.038),
                0.81,
                format!("11 / 12 简并 · 选态 {:.0}", p[2]),
                WHITE,
            );
        } else if spectrum.iter().all(|e| e.abs() < 0.01) {
            let scale = 0.092 / spectrum[1].abs().max(1e-9) as f32;
            let zero = vec3(0.642, 0.14, 0.05);
            r.line(zero - X * 0.058, zero + X * 0.058, STEEL);
            for (index, e) in spectrum.iter().enumerate() {
                let pos = zero + Y * (*e as f32 * scale);
                r.line(
                    pos - X * 0.05,
                    pos + X * 0.05,
                    if p[2] as usize == index + 11 {
                        GOLD
                    } else {
                        BLUE
                    },
                );
                r.line(
                    pos + X * 0.05,
                    vec3(0.77, 0.14 + *e as f32 * 0.13, 0.),
                    STEEL,
                );
                r.label(pos - X * 0.101, 0.121, format!("{}", 11 + index), WHITE);
            }
            r.label(zero + Y * 0.208, 0.211, "局放", WHITE);
        }
    }
    r.rack(-0.407, "格点权重 0–23 · 粉矢量为 A", WHITE);
}

fn haldane(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&79].params;
    let pose =
        Quat::from_rotation_x(0.78) * Quat::from_rotation_y(if g.probe == 1 { 0.56 } else { 0. });
    let at = |v| pose * (point(v) + X * 0.46) * 0.84 + Y * 0.128 - X * 0.46;
    let side = 0.66 / p[2] as f32;
    // A solid sheet at the zero level hides the negative flux. Use a
    // perimeter grid and butt each signed bar exactly against the plane.
    let origin = at([-0.88, 0.1, -0.44]);
    for step in 0..=4 {
        let q = step as f32 / 4.;
        let a = origin + pose * X * (0.696 * q);
        let b = origin + pose * Z * (0.739 * q);
        r.line(a, a + pose * Z * 0.739, SLATE);
        r.line(b, b + pose * X * 0.696, SLATE);
    }
    for (d, name) in [(X, "k1"), (Z, "k2")] {
        let end = origin + pose * d * 0.785;
        r.arrow(origin, end, 0.006, WHITE);
        r.label(
            end + if d == X {
                vec3(-0.034, -0.084, 0.086)
            } else {
                vec3(-0.057, 0.077, 0.068)
            },
            0.126,
            name,
            WHITE,
        );
    }
    for (i, u) in [1. / 3., 2. / 3.].into_iter().enumerate() {
        let q = at([-0.88 + 0.83 * u, 0.1, -0.44 + 0.88 * (1. - u)]);
        r.label(q + Z * 0.242, 0.143, if i == 0 { "K" } else { "K′" }, GOLD);
    }
    for &(a, b, c) in &f.lines {
        if a[1] == -0.57 {
            // Reserve a separate strip below all controls. The same
            // vertical scale is used for every site and either eigenstate.
            weights(r, point(a), point(a).lerp(point(b), 0.48));
        } else if a[0] < 0. {
            let d = b[1] as f32 - 0.1;
            r.oriented(
                (at(a) + at(b)) * 0.5,
                pose * X * side * 0.5,
                pose * Y * (d.abs() * 0.42).max(0.0004),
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
            if c == MINT {
                r.tube(point(q) - Z * 0.006, point(q), 0.021, 0.015, c);
            } else {
                r.ball(at(q), rad as f32, c);
            }
        }
    }
    r.dial(vec3(-0.47, -0.238, 0.131), 0, p[0] as f32, GOLD);
    r.handle(point(f.handles[1].0) + Z * 0.067, 3, MINT);
    r.dial(vec3(0.784, -0.258, 0.), 4, p[4] as f32 * 0.327, GOLD);
    let idx = (p[3] * 12. / std::f64::consts::PI).round() as usize;
    if (9..=15).contains(&idx) && idx != 12 {
        // Direct selection on the two central branches. A leader separates
        // the adjacent pick regions without displacing either energy.
        let series = f.lines.iter().filter(|x| x.0[0] > 0. && x.0[1] != -0.57);
        for (j, c) in [(7, PINK), (8, MINT)] {
            let (_, end, _) = series.clone().nth((idx - 1) * 16 + j).unwrap();
            let q = point(*end);
            let tab = vec3(if j == 7 { 0.146 } else { 0.463 }, -0.263, 0.081);
            r.line(q, tab, c);
            r.b.tiles.push(Tile {
                at: r.map(tab),
                width: 0.201,
                height: 0.104,
                text: if j == 7 { "下 7" } else { "上 8" }.into(),
                action: Some(Probe(101 + (j - 7) as u16)),
                color: c,
            });
        }
    }
    r.socket(
        vec3(-0.749, -0.22, 0.241),
        Probe(u16::from(g.probe != 1)),
        GOLD,
    );
    r.label(
        vec3(-0.473, 0.568, 0.307),
        0.89,
        "点金圈转网格 · ±0.35 rad",
        BLUE,
    );
    r.label(vec3(0.485, 0.595, 0.), 0.879, "条带谱 · 边界态金色", GOLD);
    r.rack(-0.04, "左盘改相位，右盘选条带态", WHITE);
    if let Some(sum) = sample(f, "累计") {
        r.rack(-0.445, format!("已扫累计 {sum:+.5}"), MINT);
    }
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
