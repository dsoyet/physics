//! Optical bench and separate, dimensionless state-space instruments.
use super::{rig::*, *};
use glam::Quat;
use model::lab::qo;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    let mut rig = Rig::new(b, g.spin);
    match g.index {
        56 => hom(g, &mut rig),
        57 => correlation(g, &mut rig),
        58 => mach_zehnder(g, &mut rig),
        59 => chsh(g, &mut rig),
        60 => teleport(g, &mut rig),
        61 => homodyne(g, &mut rig),
        62 => cavity(g, &mut rig),
        63 => tomography(g, &mut rig),
        _ => return false,
    }
    true
}

fn tomography(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&63];
    let basis = run.params[1] as usize;
    let pose = Quat::from_rotation_y(0.77) * Quat::from_rotation_x(0.57);
    let center = X * 0.14;
    let at = |q| center + pose * point(q);
    let labels = ["对角", "圆偏", "水平"];
    for &(a, b, c) in &f.lines {
        if c == BLUE {
            r.line(at(a), at(b), STEEL);
        } else if c == PINK {
            let q = at(b);
            r.arrow(center, q, 0.005, PINK);
            r.tube(q - Z * 0.012, q + Z * 0.012, 0.039, 0.031, PINK);
        }
    }
    for (j, name) in labels.into_iter().enumerate() {
        let c = if j == basis { GOLD } else { WHITE };
        let axis = pose * [X, Y, Z][j];
        r.arrow(center - axis * 0.34, center + axis * 0.46, 0.004, c);
        r.label(
            center
                + axis * 0.557
                + Z * 0.068
                + if j == 0 {
                    Y * 0.207 + Z * 0.52 + X * 0.094
                } else {
                    Vec3::ZERO
                },
            0.16,
            name,
            c,
        );
        if let Some(raw) = sample(f, ["对角差", "圆偏振差", "水平差"][j]) {
            if basis == j {
                let d = center + axis * 0.30 * raw as f32;
                r.tube(d - Z * 0.011, d + Z * 0.011, 0.036, 0.029, GOLD);
                r.rack(
                    -0.219,
                    format!("金环 · {}归一差 {raw:+.3}", labels[j]),
                    GOLD,
                );
            }
            r.rod(
                center + axis * (0.30 * raw as f32),
                center + axis * (0.30 * raw as f32 + 0.009),
                0.015,
                BLUE,
            );
        }
    }
    if let Some((q, _, _)) = f.balls.first() {
        r.ball(at(*q), 0.022, MINT);
    }
    if let Some(old) = g
        .comparisons
        .get(&63)
        .filter(|a| a.tick >= g.cursor.unwrap_or(run.tick))
        .and_then(|a| a.frame(g.cursor.unwrap_or(run.tick)).ok())
        && let Some(&(q, _, _)) = old.balls.first()
    {
        let pos = at(q);
        for i in 0..4 {
            let a = [X, Y, -X, -Y, X];
            r.line(pos + a[i] * 0.053, pos + a[i + 1] * 0.053, WHITE);
        }
        r.rack(-0.365, "白菱形为 A 同批次重建", WHITE);
    }
    // Place the physical weight selector at the state origin, and the basis
    // selector at its own analyzer. No hidden target along the third axis.
    r.handle(center + Z * 0.048, 0, BLUE);
    let source = vec3(-0.76, 0.20, 0.);
    r.block(source, vec3(0.22, 0.16, 0.21), SLATE);
    r.rod(source - Y * 0.081, source - Y * 0.17, 0.038, STEEL);
    r.label(source + Z * 0.111, 0.23, "制备", WHITE);
    let port = vec3(-0.76, -0.13, 0.);
    r.dial(port, 1, basis as f32 * std::f32::consts::FRAC_PI_4, GOLD);
    // The same analyzer can be grabbed by the highlighted axis. The sphere
    // is deliberately oblique so none of the three endpoints covers its centre.
    let active = pose * [X, Y, Z][basis];
    r.handle(center + active * 0.422 + Z * 0.046, 1, GOLD);
    r.rod(port - Y * 0.09, port - Y * 0.21, 0.011, MINT);
    r.block(port - Y * 0.27, vec3(0.20, 0.11, 0.16), STEEL);
    r.label(port - Y * 0.27 + Z * 0.089, 0.2, "计数", WHITE);
    r.label(vec3(-0.75, -0.56, 0.), 0.49, "拖盘选基", GOLD);
    r.rack(0.35, "拖球心改权重，拖金轴换基", WHITE);
    let n = sample(f, "基样本量").unwrap();
    let plus = sample(f, "选基正向").unwrap();
    r.rack(
        0.22,
        format!("{}  正 {plus:.0}  负 {:.0}", labels[basis], n - plus),
        GOLD,
    );
    if let Some((low, high)) = sample(f, "区间下限").zip(sample(f, "区间上限")) {
        r.rack(0.09, format!("正向 95%  [{low:.3}, {high:.3}]"), MINT);
    } else {
        r.rack(0.09, "本基暂无样本", GOLD);
    }
    r.rack(
        -0.06,
        if sample(f, "原始长度").is_some_and(|v| v > 1.) {
            "粉环越界 · 青点投影回球面"
        } else {
            "三基均有样本后重建"
        },
        PINK,
    );
    if n == 0. {
        r.rack(-0.23, "水平等分不足以判定混态", WHITE);
    }
    r.label(vec3(0.13, 0.62, 0.), 1.3, "偏振态空间  /  无量纲", BLUE);
}

fn detector(r: &mut Rig, q: Vec3, name: &str, latch: Option<u8>) {
    r.block(q, vec3(0.17, 0.12, 0.12), SLATE);
    r.rod(
        q + Z * 0.058,
        q + Z * 0.08,
        0.041,
        if latch.is_some_and(|x| x > 0) {
            MINT
        } else {
            INK
        },
    );
    r.label(
        q + Z * 0.09,
        0.113,
        latch.map_or("—".into(), |v| v.to_string()),
        if latch.is_some_and(|x| x > 0) {
            INK
        } else {
            WHITE
        },
    );
    r.label(q + Y * 0.123, 0.30, name, WHITE);
}

fn splitter(r: &mut Rig, q: Vec3) {
    r.oriented(q, (X + Y) * 0.065, (Y - X) * 0.009, Z * 0.078, BLUE);
    r.block(q - Z * 0.09, vec3(0.142, 0.14, 0.038), STEEL);
}

fn bar(r: &mut Rig, q: Vec3, height: f32, w: f32, col: u32) {
    if height > 0. {
        r.block(q + Y * (height * 0.5), vec3(w, height, w * 0.85), col);
    }
}

fn hom(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&56];
    let p = &run.params;
    let q = Y * 0.22;
    splitter(r, q);
    let tau = p[0] as f32;
    let slide = vec3(-0.586 + tau * 0.00062, 0.022, 0.);
    r.block(vec3(-0.586, -0.052, 0.), vec3(0.59, 0.028, 0.16), SLATE);
    for j in -6..=6 {
        let d = vec3(-0.586 + j as f32 * 0.031, -0.039, 0.083);
        r.line(d, d - Y * 0.023, WHITE);
    }
    r.block(slide, vec3(0.094, 0.123, 0.08), COPPER);
    r.handle(slide + Z * 0.057, 0, GOLD);
    let dial = vec3(0.553, 0.036, 0.);
    r.dial(dial, 1, p[1] as f32, GOLD);
    for (j, port) in ["C", "D"].into_iter().enumerate() {
        let sign = j as f32 * 2. - 1.;
        let src = vec3(sign * 0.82, 0.155, 0.);
        let adjust = if j == 0 { slide } else { dial };
        let c = [BLUE, PINK][j];
        r.rod(src - X * 0.08, src + X * 0.08, 0.041, c);
        r.line(src, adjust, c);
        r.line(adjust, q, c);
        let output = vec3(0.702 * sign, 0.432, 0.);
        r.line(q, output, WHITE);
        let key = if p[2] > 0.5 {
            ["末次左点击", "末次右点击"]
        } else {
            ["末次左光子", "末次右光子"]
        };
        detector(r, output, port, sample(f, key[j]).map(|v| v as u8));
    }
    let folded = g.probe == 1;
    r.socket(vec3(-0.852, -0.431, 0.184), Probe(u16::from(!folded)), BLUE);
    r.label(
        vec3(-0.746, -0.614, 0.13),
        0.38,
        if folded {
            "展开时间带"
        } else {
            "折合时间带"
        },
        BLUE,
    );
    // Time modes only describe input. Both output meters use the same style.
    for &(a, b, c) in &f.lines {
        if a[2] == -0.48 {
            r.line(
                point(a) + Z * 0.27 - Y * 0.165,
                point(b) + Z * 0.27 - Y * 0.165,
                c,
            );
        }
        if a[2] == -0.32 || (a[2] + 0.23).abs() < 0.0001 {
            let map = |v| {
                let q = point(v) + Z * 0.35;
                let y = if folded {
                    0.
                } else if c == PINK {
                    0.037
                } else {
                    -0.046
                };
                (q + Y * y).with_z(if folded { 0.065 } else { q.z })
            };
            r.line(map(a), map(b), c);
        }
        if a[1] == 0.46 {
            let at = |q: [f64; 3]| vec3(q[0] as f32 * 0.53, 0.39 + q[2] as f32 * 0.53, 0.054);
            let offset = if c == PINK { Y * 0.024 } else { Vec3::ZERO };
            r.arrow(at(a) + offset, at(b) + offset, 0.006, c);
            r.line(at(a), at(a) + offset, c);
        }
    }
    if p[3] < 0.5 {
        r.label(vec3(-0.343, 0.433, 0.07), 0.33, "蓝 双透射", BLUE);
        r.label(vec3(0.324, 0.434, 0.07), 0.33, "粉 双反射", PINK);
    }
    if let Some(a) = g
        .comparisons
        .get(&56)
        .filter(|a| a.tick >= g.moment() && a.params[0] != p[0])
        && let Ok(old) = a.frame(g.moment())
        && let Some(rate) = sample(&old, "符合率")
    {
        let q = vec3(0.8 * a.params[0] as f32 / 300., -0.345, -0.2);
        bar(r, q, 0.56 * rate as f32, 0.022, WHITE);
        r.label(q + Y * (0.56 * rate as f32 + 0.041), 0.138, "A", WHITE);
    }
    if let Some(rate) = sample(f, "符合率") {
        let x = 0.8 * tau / 300.;
        let base = vec3(x, -0.345, -0.20);
        bar(r, base, 0.56 * rate as f32, 0.037, MINT);
        r.ball(base + Y * 0.56 * rate as f32, 0.017, MINT);
        let limit = |k| base + Y * (0.56 * sample(f, k).unwrap() as f32) + Z * 0.025;
        r.line(limit("区间下限"), limit("区间上限"), WHITE);
        let trial = if rate > 0. {
            (0..g.moment())
                .rev()
                .find(|&j| qo::photon_pair(p, run.seed, j) == (1, 1))
        } else {
            Some(0)
        };
        if let Some(i) = trial {
            r.socket(
                base + Y * (0.56 * rate as f32) + Z * 0.086,
                Locate(i + 1),
                MINT,
            );
        }
        r.rack(-0.045, format!("实测 {rate:.4} · 点柱查试次"), MINT);
    } else {
        r.rack(-0.045, "按单步，读取两端首对", WHITE);
    }
    r.rack(
        -0.168,
        format!("回射镜位移  {:.2} μm", sample(f, "镜移").unwrap()),
        GOLD,
    );
    r.rack(-0.291, "输入模式  −500 至 500 fs", BLUE);
    if let (Some(a), Some(b)) = (sample(f, "区间下限"), sample(f, "区间上限")) {
        r.rack(-0.414, format!("95%  [{a:.4}, {b:.4}]"), WHITE);
    } else {
        r.rack(-0.414, "拖延迟台或转右侧偏振环", WHITE);
    }
}

fn correlation(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&57].params;
    let src = vec3(-0.772, 0.374, 0.);
    let color = [WHITE, GOLD, PINK][p[0] as usize];
    r.rod(src - X * 0.105, src + X * 0.105, 0.064, STEEL);
    r.handle(src + Z * 0.078, 0, color);
    let q = vec3(-0.03, 0.374, 0.);
    splitter(r, q);
    r.line(src, q, color);
    let lag = p[1] as f32;
    let count = g.moment() as usize;
    let seed = g.runs[&57].seed;
    for (j, c) in [BLUE, PINK].into_iter().enumerate() {
        let output = vec3(-0.46 + j as f32 * 0.92, 0.104, 0.);
        let pulse = count.checked_sub(j * lag as usize).filter(|&v| v > 0);
        let value = pulse.map(|i| {
            let (c, d) = qo::hbt(p, seed, i - 1);
            [c, d][j] as u8
        });
        detector(r, output, ["C", "D"][j], value);
        if let Some(i) = pulse {
            r.label(
                output + X * (2. * j as f32 - 1.) * 0.213,
                0.246,
                format!("#{i}"),
                WHITE,
            );
        }
        r.line(q, output, WHITE);
        let origin = vec3(0., -0.288 - j as f32 * 0.252, 0.);
        r.block(origin, vec3(1.77, 0.025, 0.075), STEEL);
        r.label(origin + vec3(-0.885, 0.09, 0.), 0.103, ["C", "D"][j], c);
    }
    let slave = vec3(0.66 + 0.036 * lag, -0.562, 0.155);
    r.handle(slave, 1, WHITE);
    for &(a, b, c) in &f.lines {
        if a[1] != -0.35 {
            continue;
        }
        let y = if c == BLUE { -0.278 } else { -0.530 };
        bar(
            r,
            vec3(a[0] as f32, y, 0.046),
            ((b[1] - a[1]) * 0.265) as f32,
            0.015,
            c,
        );
    }
    r.rack(0.093, "拖光源切换统计 · 拖 D 带错位", WHITE);
    r.rack(
        -0.045,
        format!("配对数  {:.0}", sample(f, "配对数").unwrap()),
        BLUE,
    );
    r.rack(
        -0.18,
        format!("模型 g²  {:.3}", sample(f, "模型关联").unwrap()),
        GOLD,
    );
    if let Some(g2) = sample(f, "二阶关联") {
        if !g.playing && count >= 512 {
            // Eight contiguous, equal-length blocks. For nonzero lag discard
            // each block's unpaired leading pulses to avoid shared records.
            let mut blocks = Vec::new();
            let n = count / 8;
            for block in 0..8 {
                let mut sums = [0.; 3];
                for i in (block * n + lag as usize)..((block + 1) * n) {
                    let c = qo::hbt(p, seed, i).0 as f64;
                    let d = qo::hbt(p, seed, i - lag as usize).1 as f64;
                    sums[0] += c;
                    sums[1] += d;
                    sums[2] += c * d;
                }
                if sums[0] * sums[1] > 0. {
                    blocks.push(sums[2] * (n - lag as usize) as f64 / (sums[0] * sums[1]));
                }
            }
            if blocks.len() == 8 {
                let mean = blocks.iter().sum::<f64>() / 8.;
                let se = (blocks.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 56.).sqrt();
                r.rack(-0.31, format!("实测 {g2:.3} ± {se:.3}  八组标准误"), MINT);
                let at = |value: f64| vec3((0.425 + 0.191 * value) as f32, 0.447, 0.043);
                r.line(at(0.), at(2.5), STEEL);
                for i in 0..=5 {
                    let a = at(i as f64 / 2.);
                    r.line(a - Y * 0.018, a + Y * 0.018, WHITE);
                }
                r.line(at(g2 - se) + Z * 0.02, at(g2 + se) + Z * 0.02, GOLD);
                for v in [g2 - se, g2 + se] {
                    let a = at(v) + Z * 0.021;
                    r.line(a - Y * 0.033, a + Y * 0.033, GOLD);
                }
                r.ball(at(g2) + Z * 0.034, 0.008, MINT);
                r.label(
                    vec3(0.65, 0.573, 0.055),
                    0.66,
                    "关联 0–2.5 · 金标 ±1 SE",
                    GOLD,
                );
            }
        } else {
            r.rack(-0.31, format!("实测 {g2:.3} · 暂停查看分组误差"), MINT);
        }
    } else {
        r.rack(-0.31, "单计数不足 · 关联缺测", PINK);
    }
}

fn mach_zehnder(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&58].params;
    let inserted = p[1] > 0.5;
    let second = X * 0.57 + Y * if inserted { 0. } else { 0.236 };
    splitter(r, -X * 0.57);
    splitter(r, second);
    r.handle(second + Z * 0.095, 1, WHITE);
    r.rod(-X * 0.88, -X * 0.71, 0.041, STEEL);
    r.line(-X * 0.71, -X * 0.57, WHITE);
    for s in [-1., 1.] {
        let q = Y * 0.31 * s;
        r.block(q, vec3(0.135, 0.027, 0.096), STEEL);
        r.line(-X * 0.57, q, GOLD);
        r.line(q, X * 0.57, GOLD);
        let detector_pos = vec3(0.792, s * 0.144, 0.);
        r.line(X * 0.57, detector_pos, WHITE);
        let hit = f
            .balls
            .last()
            .map(|(a, _, _)| u8::from(a[1].signum() == s as f64));
        detector(r, detector_pos, if s > 0. { "左" } else { "右" }, hit);
    }
    r.dial(vec3(-0.22, 0.19, 0.026), 0, p[0] as f32, PINK);
    for &(q, _, col) in &f.balls {
        r.b.beads.push((r.map(point(q) - Z * 0.25), 0.01, col));
    }
    let alt = g.probe == 1;
    r.socket(vec3(-0.637, -0.279, 0.092), Probe(u16::from(!alt)), BLUE);
    r.label(vec3(-0.339, -0.289, 0.128), 0.448, "换相量基底", BLUE);
    let n = g.moment();
    if let Some((q, _, _)) = f.balls.last() {
        let q = point(*q) - Z * 0.25;
        r.tube(q - Z * 0.009, q + Z * 0.009, 0.032, 0.024, GOLD);
        r.rack(
            -0.315,
            format!("记录 #{} 到 #{n}", n.saturating_sub(63).max(1)),
            MINT,
        );
    }
    if inserted {
        for sign in [-1., 1.] {
            let q = vec3(-0.038, 0.155 * sign, 0.146);
            let u = Quat::from_rotation_z(if alt { 0.48 } else { 0. }) * X;
            let d = Quat::from_rotation_z(p[0] as f32) * u;
            r.arrow(q, q + u * 0.136, 0.006, BLUE);
            let mid = q + u * 0.136;
            let offset = Z.cross(u) * 0.024;
            r.line(mid, mid + offset, WHITE);
            r.arrow(mid + offset, mid + offset + d * sign * 0.136, 0.006, PINK);
        }
    }
    r.rack(0.31, "拖右镜插拔，转上臂相移片", WHITE);
    r.rack(0.16, "上下两排 · 最近 64 次探测", MINT);
    r.rack(
        0.,
        if inserted {
            "双臂相量 · 蓝为参考"
        } else {
            "末级已撤 · 两口各半"
        },
        GOLD,
    );
    r.rack(-0.17, "一次点击不能确定经过的臂", PINK);
}

fn chsh(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&59];
    let count = g.moment() as usize;
    let source = Y * 0.531;
    let blind = g.probe == 1;
    r.block(source, vec3(0.223, 0.12, 0.12), SLATE);
    r.label(
        source + Z * 0.082,
        0.194,
        if run.params[4] == 0. { "Φ+" } else { "混态" },
        WHITE,
    );
    r.socket(vec3(0.736, 0.537, 0.178), Probe(u16::from(!blind)), GOLD);
    r.label(
        vec3(0.47, 0.537, 0.143),
        0.332,
        if blind {
            "双端配对"
        } else {
            "遮住乙端"
        },
        GOLD,
    );
    let recent = count
        .checked_sub(1)
        .map(|k| qo::joint(&run.params, run.seed, k));
    for (j, name) in ["甲一", "甲二", "乙一", "乙二"].into_iter().enumerate() {
        let q = vec3(-0.67 + 0.45 * j as f32, 0.325, 0.);
        if blind && j >= 2 {
            r.block(q, vec3(0.316, 0.173, 0.133), STEEL);
            r.label(q + Z * 0.074, 0.316, "乙端隐藏", WHITE);
            continue;
        }
        r.line(source, q, STEEL);
        r.dial(q, j, run.params[j] as f32, GOLD);
        let mut latch = String::new();
        if let Some((group, left, right)) = recent {
            if group / 2 == j {
                latch = format!("  {:+}", 1 - 2 * left as i32);
            }
            if 2 + group % 2 == j {
                latch = format!("  {:+}", 1 - 2 * right as i32);
            }
        }
        r.label(q - Y * 0.158, 0.35, format!("{name}{latch}"), WHITE);
    }
    let cells = &f.readings[f.readings.len() - 16..];
    if blind {
        for j in 0..2 {
            let pair = &cells[8 * j..8 * j + 8];
            let n = pair.iter().map(|q| q.1).sum::<f64>();
            let votes = pair
                .iter()
                .enumerate()
                .filter(|(k, _)| k % 4 < 2)
                .map(|(_, q)| q.1)
                .sum::<f64>();
            r.label(
                vec3(-0.45 + j as f32 * 0.9, -0.175, 0.07),
                0.84,
                if n > 0. {
                    format!("甲{} · 正 {votes:.0} / {n:.0}   {:.3}", j + 1, votes / n)
                } else {
                    format!("甲{} · 暂无计数", j + 1)
                },
                MINT,
            );
        }
    }
    for j in 0..if blind { 0 } else { 4 } {
        let x = -0.67 + 0.45 * j as f32;
        let counts = &cells[j * 4..j * 4 + 4];
        let n = counts.iter().map(|q| q.1).sum::<f64>();
        let freq = |k: usize| {
            if n > 0. {
                format!("{:.3}", (counts[0].1 + counts[k].1) / n)
            } else {
                "—".to_owned()
            }
        };
        r.label(
            vec3(x, -0.356, 0.064),
            0.431,
            format!("甲+ {}", freq(1)),
            MINT,
        );
        if n > 0. {
            let e = (counts[0].1 + counts[3].1 - counts[1].1 - counts[2].1) / n;
            r.label(vec3(x, -0.554, 0.064), 0.425, format!("关联 {e:+.3}"), GOLD);
        }
        r.label(
            vec3(x, -0.449, 0.064),
            0.431,
            format!("乙+ {}", freq(2)),
            BLUE,
        );
        r.label(
            vec3(x, 0.041, 0.064),
            0.41,
            ["甲一乙一", "甲一乙二", "甲二乙一", "甲二乙二"][j],
            WHITE,
        );
        for (k, &(_, qty, _)) in counts.iter().enumerate() {
            let q = vec3(
                x - 0.096 + 0.192 * (k % 2) as f32,
                -0.09 - 0.123 * (k / 2) as f32,
                0.097,
            );
            let col = if recent.is_some_and(|(group, a, b)| group == j && 2 * a + b == k) {
                GOLD
            } else if k == 0 || k == 3 {
                MINT
            } else {
                PINK
            };
            let trial = if qty > 0. {
                (j..count).step_by(4).rev().find(|&trial| {
                    let (_, a, b) = qo::joint(&run.params, run.seed, trial);
                    2 * a + b == k
                })
            } else {
                None
            };
            r.b.tiles.push(Tile {
                at: r.map(q),
                width: 0.158,
                height: 0.092,
                text: format!("{qty:.0}"),
                color: col,
                action: trial.map(|i| Locate(i as u64 + 1)),
            });
        }
    }
    r.rack(
        -0.041,
        if blind {
            "单看甲端 · 联合表已遮挡"
        } else {
            "行甲列乙 · 左上为双正"
        },
        WHITE,
    );
    if let Some((group, l, h)) = recent {
        let result = if blind {
            "隐藏".into()
        } else {
            format!("{:+}", 1 - 2 * h as i32)
        };
        r.rack(
            -0.18,
            if blind {
                format!("#{count}  甲{:+}", 1 - 2 * l as i32)
            } else {
                format!(
                    "#{count}  第{}组  甲{:+}  乙{result}",
                    group + 1,
                    1 - 2 * l as i32
                )
            },
            MINT,
        );
    }
    r.rack(-0.312, "单侧记录不揭示另一端的选择", GOLD);
    if !blind {
        r.rack(-0.443, "选任一非空格，定位最近配对试次", WHITE);
    }
}

fn teleport(g: &Gallery, r: &mut Rig) {
    let run = &g.runs[&60];
    let p = &run.params;
    let sent = p[1] > 0.;
    let f = &g.frame;
    let bell = vec3(-0.54, 0.33, 0.);
    let pairs = vec3(-0.477, 0.539, -0.05);
    for sign in [-1., 1.] {
        r.ball(pairs + X * 0.069 * sign, 0.028, BLUE);
    }
    r.rod(pairs - X * 0.069, pairs + X * 0.069, 0.007, WHITE);
    r.line(pairs - X * 0.069, bell, BLUE);
    r.line(pairs + X * 0.069, vec3(0.657, 0.327, -0.06), BLUE);
    r.label(pairs - X * 0.268, 0.316, "纠缠对", BLUE);
    r.block(bell, vec3(0.31, 0.175, 0.126), SLATE);
    r.label(bell + Z * 0.075, 0.28, "贝尔测量", WHITE);
    let source = bell - X * 0.256;
    r.rod(source - X * 0.068, source + X * 0.068, 0.05, STEEL);
    r.handle(source + Z * 0.072, 0, BLUE);
    let latch = vec3(if sent { 0.36 } else { -0.10 }, 0.33, 0.);
    let n = g.moment();
    let latest = n.checked_sub(1).map(|k| qo::bell_latch(run.seed, k));
    r.rod(bell, X * 0.54 + Y * 0.33, 0.01, GOLD);
    r.block(latch, vec3(0.194, 0.094, 0.11), COPPER);
    r.handle(latch + Z * 0.076, 1, GOLD);
    r.label(
        latch + Y * 0.161 + Z * 0.128,
        0.42,
        if n == 0 {
            "准备发送"
        } else if sent {
            "已放行"
        } else {
            "扣住消息"
        },
        GOLD,
    );
    let weight = sample(f, "模型合态长度").unwrap() as f32;
    let receiver = vec3(0.67, 0.33, 0.);
    r.tube(receiver - Z * 0.01, receiver, 0.157, 0.148, BLUE);
    r.ball(receiver, 0.018, MINT);
    r.label(receiver + Y * 0.238, 0.463, "接收端", WHITE);
    r.label(
        receiver - Y * 0.232,
        0.469,
        format!("长度 {weight:.2}"),
        MINT,
    );
    let rot = Quat::from_rotation_y(0.65) * Quat::from_rotation_x(0.39);
    let axis = rot * [Y, X, Z][p[0] as usize / 2] * (1. - 2. * (p[0] as f32 % 2.));
    let reference = ["+Z", "−Z", "+X", "−X", "+Y", "−Y"][p[0] as usize];
    r.label(source - Y * 0.164, 0.26, reference, WHITE);
    for unit in [X, Y, Z] {
        r.line(
            receiver - rot * unit * 0.14,
            receiver + rot * unit * 0.14,
            STEEL,
        );
    }
    if sent && n > 0 {
        r.arrow(receiver, receiver + axis * (weight * 0.14), 0.009, MINT);
    }
    if let Some(bits) = latest {
        r.label(latch + Z * 0.148, 0.154, format!("{bits:02b}"), WHITE);
        r.rack(-0.43, format!("试次 #{n} · 贝尔结果 {bits:02b}"), WHITE);
    }
    for j in 0..4 {
        let q = vec3(-0.67 + 0.45 * j as f32, -0.203, 0.);
        let fidelity = f.readings[j].1;
        let shade = if latest == Some(j) { GOLD } else { STEEL };
        r.tube(q - Z * 0.007, q + Z * 0.007, 0.16, 0.15, shade);
        let (a, b, _) = f.lines.iter().filter(|v| v.2 == MINT).nth(j).unwrap();
        let trials = ((b[1] - a[1]) * n as f64 / 0.6).round();
        r.label(
            q - Y * 0.226,
            0.371,
            format!("{j:02b}  {trials:.0}次"),
            WHITE,
        );
        if sent && trials > 0. {
            r.arrow(
                q,
                q + axis * (0.14 * (2. * fidelity as f32 - 1.)),
                0.009,
                if fidelity > 0.5 { MINT } else { PINK },
            );
            r.label(q - Y * 0.314, 0.36, format!("F={fidelity:.1}"), MINT);
        } else {
            r.label(
                q,
                0.24,
                if trials > 0. {
                    "待消息"
                } else {
                    "未发生"
                },
                GOLD,
            );
        }
        if trials > 0.
            && let Some(i) = (0..n).rev().find(|&i| qo::bell_latch(run.seed, i) == j)
        {
            r.socket(q + Y * 0.151 + Z * 0.088, Locate(i + 1), shade);
        }
    }
    r.rack(0.15, "左侧改下一组制备，拖铜块放行", WHITE);
    r.rack(
        0.,
        if sent {
            "比较四个条件分支的保真度"
        } else {
            "消息前约化态在球心"
        },
        GOLD,
    );
    r.rack(
        -0.15,
        if n == 0 {
            "单步执行贝尔测量"
        } else {
            "发送端原态已测，不能复用"
        },
        BLUE,
    );
    r.rack(-0.29, "保真为条件模型 · 圈选分支回看", PINK);
}

fn homodyne(g: &Gallery, r: &mut Rig) {
    let p = &g.runs[&61].params;
    let f = &g.frame;
    let phase = p[0] as f32;
    if let Some(old) = g.reference_at_cursor() {
        for &(a, b, c) in &old.lines {
            if c == MINT {
                let height = (b[1] - a[1]) as f32;
                r.line(
                    point(a) - Z * 0.173,
                    point(a) + Y * height * 0.65 - Z * 0.173,
                    BLUE,
                );
            }
        }
        r.rack(-0.429, "分批投影 · 后排蓝 A，前排青 B", BLUE);
    }
    for &(a, b, c) in &f.lines {
        if c == MINT {
            bar(r, point(a), (b[1] - a[1]) as f32 * 0.65, 0.009, MINT);
        } else if c == PINK {
            r.arrow(point(a), point(b), 0.006, PINK);
        } else {
            r.line(point(a), point(b), c);
        }
    }
    let source = vec3(-0.801, 0.452, 0.02);
    let beam_splitter = vec3(-0.214, 0.452, 0.);
    splitter(r, beam_splitter);
    r.line(source, beam_splitter, WHITE);
    r.dial(source, 0, phase, PINK);
    let other = vec3(-0.214, 0.246, 0.);
    r.block(other, vec3(0.13, 0.06, 0.098), GOLD);
    r.line(other, beam_splitter, GOLD);
    let diff = vec3(0.463, 0.463, 0.127);
    r.block(diff, vec3(0.152, 0.093, 0.066), SLATE);
    r.label(diff + Z * 0.038, 0.123, "−", WHITE);
    r.rod(
        beam_splitter - Y * 0.114,
        beam_splitter - Y * 0.212,
        0.032,
        STEEL,
    );
    for sign in [-1., 1.] {
        let end = vec3(0.098, 0.43 + sign * 0.076, 0.073);
        r.line(beam_splitter, end, BLUE);
        r.block(end, vec3(0.083, 0.047, 0.08), COPPER);
        r.line(end, diff + Y * sign * 0.027, WHITE);
    }
    r.label(vec3(-0.55, 0.58, 0.), 0.57, "本振相位", PINK);
    r.label(vec3(0.554, -0.55, 0.), 0.86, "差分  −8 到 8", MINT);
    r.rack(0.19, "每箱 0.2 · 两端合并溢出", WHITE);
    r.rack(
        0.055,
        format!("模型方差  {:.4}", sample(f, "模型方差").unwrap()),
        GOLD,
    );
    r.rack(
        -0.083,
        if let Some(var) = sample(f, "差分方差") {
            format!("实测方差  {var:.4}")
        } else {
            "不足两次 · 暂无方差".into()
        },
        MINT,
    );
    if let Some(i) = g.moment().checked_sub(1) {
        let [a, b] = qo::currents(g.runs[&61].seed, p[0], sample(f, "模型方差").unwrap(), i);
        r.rack(-0.221, format!("电流 {a:.3} − {b:.3}"), WHITE);
        r.rack(-0.32, format!("差分 {:+.4} 归一单位", a - b), MINT);
    } else {
        r.rack(-0.22, "正交分量须分批测量", PINK);
    }
}

fn cavity(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&62];
    for side in [-1., 1.] {
        let end = vec3(side * 0.883, 0.22, -0.25);
        r.rod(end - X * 0.014, end + X * 0.014, 0.204, STEEL);
        r.rod(end - X * 0.021, end + X * 0.021, 0.176, BLUE);
    }
    for &(a, b, c) in &f.lines {
        r.line(point(a), point(b), c);
        if c == BLUE {
            let mirror = |q| {
                let v = point(q);
                v.with_y(0.44 - v.y)
            };
            r.line(mirror(a), mirror(b), c);
        }
    }
    let atom = point(f.balls[0].0).with_y(0.22).with_z(-0.175);
    r.rod(atom, point(f.balls[0].0), 0.005, GOLD);
    r.ball(atom, 0.046, WHITE);
    r.handle(atom + Z * 0.073, 1, GOLD);
    let x = f.handles[1].0[0] as f32;
    r.line(vec3(x, -0.49, 0.), vec3(x, 0., 0.), WHITE);
    r.handle(vec3(x, -0.49, 0.027), 0, BLUE);
    if let Some((q, _, c)) = f.balls.get(1) {
        r.ball(point(*q), 0.019, *c);
    }
    if let Some(a) = g.reference_at_cursor()
        && let Some((q, _, _)) = a.balls.get(1)
    {
        let q = point(*q);
        r.tube(q - Z * 0.007, q + Z * 0.007, 0.029, 0.024, WHITE);
        r.label(q + X * 0.073, 0.116, "A", WHITE);
    }
    for j in 0..=4 {
        let p = vec3(-0.8 + 0.4 * j as f32, -0.468, 0.);
        r.line(p, p - Y * 0.044, WHITE);
        r.label(
            p - Y * 0.121,
            0.281,
            ["0", "π/2", "π", "3π/2", "2π"][j],
            BLUE,
        );
    }
    r.rack(-0.396, "时间 s · 金激发 / 粉平均光子", WHITE);
    r.rack(0.35, "拖白球改位置 · 拖游标改时长", WHITE);
    r.rack(
        0.20,
        format!("制备  {} 次", g.cursor.unwrap_or(run.tick)),
        BLUE,
    );
    r.rack(0.05, format!("模型激发率  {:.3}", f.readings[2].1), GOLD);
    r.rack(-0.095, format!("平均光子数  {:.3}", f.readings[3].1), PINK);
    r.rack(-0.25, "移到波节 · 应始终激发", WHITE);
}
