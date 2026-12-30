//! Optical bench and separate, dimensionless state-space instruments.
use super::{rig::*, *};
use glam::Quat;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    let mut rig = Rig::new(b, g.spin);
    match g.index {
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
        r.label(center + axis * 0.545, 0.18, name, c);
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
    // Place the physical weight selector at the state origin, and the basis
    // selector at its own analyzer. No hidden target along the third axis.
    r.handle(center + Z * 0.048, 0, WHITE);
    let source = vec3(-0.76, 0.20, 0.);
    r.block(source, vec3(0.22, 0.16, 0.21), SLATE);
    r.rod(source - Y * 0.081, source - Y * 0.17, 0.038, STEEL);
    r.label(source + Z * 0.111, 0.23, "制备", WHITE);
    let port = vec3(-0.76, -0.13, 0.);
    r.dial(port, 1, basis as f32 * std::f32::consts::FRAC_PI_4, GOLD);
    r.rod(port - Y * 0.09, port - Y * 0.21, 0.011, MINT);
    r.block(port - Y * 0.27, vec3(0.20, 0.11, 0.16), STEEL);
    r.label(port - Y * 0.27 + Z * 0.089, 0.2, "计数", WHITE);
    r.label(vec3(-0.75, -0.56, 0.), 0.49, "拖盘选基", GOLD);
    r.rack(0.35, "拖球心改变制备权重", WHITE);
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
