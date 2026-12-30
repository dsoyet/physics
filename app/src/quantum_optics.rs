//! Optical bench and separate, dimensionless state-space instruments.
use super::{rig::*, *};
use glam::Quat;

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
        r.label(center + axis * 0.588 + Z * 0.068, 0.16, name, c);
        if let Some(raw) = sample(f, ["对角差", "圆偏振差", "水平差"][j]) {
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
        r.tube(pos - Z * 0.006, pos + Z * 0.006, 0.047, 0.041, WHITE);
        r.rack(-0.365, "白环为 A 同批次重建", WHITE);
    }
    // Place the physical weight selector at the state origin, and the basis
    // selector at its own analyzer. No hidden target along the third axis.
    r.handle(center + Z * 0.048, 0, WHITE);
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
    r.rack(0.22, format!("分析基  {}", labels[basis]), GOLD);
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
    r.rack(-0.23, "水平等分不足以判定混态", WHITE);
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
            r.line(point(a) + Z * 0.35, point(b) + Z * 0.35, c);
        }
        if a[1] == 0.46 {
            let at = |q: [f64; 3]| vec3(q[0] as f32 * 0.53, 0.39 + q[2] as f32 * 0.53, 0.054);
            r.arrow(at(a), at(b), 0.006, c);
        }
    }
    if let Some(rate) = sample(f, "符合率") {
        let x = 0.8 * tau / 300.;
        let base = vec3(x, -0.345, -0.20);
        bar(r, base, 0.56 * rate as f32, 0.037, MINT);
        r.ball(base + Y * 0.56 * rate as f32, 0.017, MINT);
        let limit = |k| base + Y * (0.56 * sample(f, k).unwrap() as f32) + Z * 0.025;
        r.line(limit("区间下限"), limit("区间上限"), WHITE);
        r.rack(-0.045, format!("实测符合率  {rate:.4}"), MINT);
    } else {
        r.rack(-0.045, "按单步，读取两端首对", WHITE);
    }
    r.rack(
        -0.168,
        format!("回射镜位移  {:.2} μm", sample(f, "镜移").unwrap()),
        GOLD,
    );
    r.rack(-0.291, "输入模式  −500 至 500 fs", BLUE);
    r.rack(-0.414, "拖延迟台或转右侧偏振环", WHITE);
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
    for (j, c) in [BLUE, PINK].into_iter().enumerate() {
        let output = vec3(-0.46 + j as f32 * 0.92, 0.104, 0.);
        detector(r, output, ["C", "D"][j], None);
        r.line(q, output, WHITE);
        let origin = vec3(0., -0.288 - j as f32 * 0.252, 0.);
        r.block(origin, vec3(1.77, 0.025, 0.075), STEEL);
        r.label(origin + vec3(-0.885, 0.09, 0.), 0.103, ["C", "D"][j], c);
    }
    let slave = vec3(0.66 + 0.036 * lag, -0.52, 0.1);
    r.handle(slave, 1, PINK);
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
    if sample(f, "二阶关联").is_none() {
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
    if inserted {
        for sign in [-1., 1.] {
            let q = vec3(-0.147, 0.109 * sign, 0.11);
            let d = Quat::from_rotation_z(p[0] as f32) * X;
            r.arrow(q, q + X * 0.17, 0.006, BLUE);
            r.arrow(q + X * 0.17, q + X * 0.17 + d * sign * 0.17, 0.006, PINK);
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
    let count = g.cursor.unwrap_or(run.tick);
    let source = Y * 0.56;
    r.block(source, vec3(0.22, 0.11, 0.14), SLATE);
    r.label(
        source + Z * 0.085,
        0.2,
        if run.params[4] == 0. { "Φ+" } else { "混态" },
        WHITE,
    );
    let names = ["甲一", "甲二", "乙一", "乙二"];
    for (j, name) in names.into_iter().enumerate() {
        let x = -0.67 + 0.45 * j as f32;
        let q = vec3(x, 0.28, 0.);
        r.line(source, q, STEEL);
        r.dial(q, j, run.params[j] as f32, GOLD);
        r.label(q - Y * 0.16, 0.31, name, WHITE);
        let table = vec3(x, -0.433, 0.);
        r.block(table, vec3(0.36, 0.036, 0.099), STEEL);
        for &(a, b, c) in f
            .lines
            .iter()
            .filter(|(p, _, _)| p[1] == -0.42)
            .skip(j * 4)
            .take(4)
        {
            bar(
                r,
                vec3(
                    x - 0.125 + (a[0] as f32 + 0.71 - 0.42 * j as f32),
                    -0.41,
                    0.,
                ),
                (b[1] - a[1]) as f32 * 0.72,
                0.056,
                c,
            );
        }
        r.label(
            table - Y * 0.091,
            0.40,
            ["甲一乙一", "甲一乙二", "甲二乙一", "甲二乙二"][j],
            BLUE,
        );
    }
    r.rack(-0.045, "四组依次轮换 · 拖分析器改变角度", WHITE);
    if count > 0 {
        let (group, l, h) = model::lab::qo::joint(&run.params, run.seed, count as usize - 1);
        r.rack(
            -0.183,
            format!(
                "#{}  第{}组  {:+}  {:+}",
                count,
                group + 1,
                1 - 2 * l as i32,
                1 - 2 * h as i32
            ),
            MINT,
        );
    }
    r.rack(-0.318, "单侧记录不揭示另一端的选择", GOLD);
}

fn teleport(g: &Gallery, r: &mut Rig) {
    let run = &g.runs[&60];
    let p = &run.params;
    let sent = p[1] > 0.;
    let f = &g.frame;
    let bell = vec3(-0.54, 0.33, 0.);
    r.block(bell, vec3(0.31, 0.175, 0.126), SLATE);
    r.label(bell + Z * 0.075, 0.28, "贝尔测量", WHITE);
    let source = bell - X * 0.256;
    r.rod(source - X * 0.068, source + X * 0.068, 0.05, STEEL);
    r.handle(source + Z * 0.072, 0, BLUE);
    let latch = vec3(if sent { 0.36 } else { -0.10 }, 0.33, 0.);
    r.rod(bell, X * 0.54 + Y * 0.33, 0.01, GOLD);
    r.block(latch, vec3(0.194, 0.094, 0.11), COPPER);
    r.handle(latch + Z * 0.076, 1, GOLD);
    r.label(
        latch + Y * 0.13,
        0.42,
        if sent { "已放行" } else { "扣住消息" },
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
    r.arrow(receiver, receiver + axis * (weight * 0.14), 0.009, MINT);
    for j in 0..4 {
        let q = vec3(-0.67 + 0.45 * j as f32, -0.203, 0.);
        let fidelity = f.readings[j].1;
        r.tube(q - Z * 0.007, q + Z * 0.007, 0.16, 0.15, STEEL);
        r.label(q - Y * 0.226, 0.36, format!("{j:02b}"), WHITE);
        if sent {
            r.arrow(
                q,
                q + axis * (0.14 * (2. * fidelity as f32 - 1.)),
                0.009,
                if fidelity > 0.5 { MINT } else { PINK },
            );
            r.label(q - Y * 0.314, 0.36, format!("F={fidelity:.1}"), MINT);
        } else {
            r.label(q, 0.24, "待消息", GOLD);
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
    r.rack(-0.15, "发送端原态已被测量", BLUE);
    r.rack(-0.29, "换前两行，逐一复查六态", PINK);
}

fn homodyne(g: &Gallery, r: &mut Rig) {
    let p = &g.runs[&61].params;
    let f = &g.frame;
    let phase = p[0] as f32;
    for &(a, b, c) in &f.lines {
        if c == MINT {
            bar(r, point(a), (b[1] - a[1]) as f32, 0.009, MINT);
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
    r.rack(-0.22, "正交分量须分批测量", PINK);
}

fn cavity(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&62];
    for side in [-1., 1.] {
        let end = vec3(side * 0.80, 0.22, -0.25);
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
    let atom = point(f.balls[0].0).with_y(0.22);
    r.rod(atom, point(f.balls[0].0), 0.005, GOLD);
    r.ball(atom, 0.046, WHITE);
    r.handle(atom + Z * 0.073, 1, GOLD);
    let x = f.handles[1].0[0] as f32;
    r.line(vec3(x, -0.49, 0.), vec3(x, 0., 0.), WHITE);
    r.handle(vec3(x, -0.49, 0.027), 0, BLUE);
    if let Some((q, _, c)) = f.balls.get(1) {
        r.ball(point(*q), 0.019, *c);
    }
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
