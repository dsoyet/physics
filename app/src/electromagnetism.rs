//! Electric flux and circuit instruments, in the same frame as the sampled fields.
use super::{rig::*, *};
use std::f32::consts::TAU;

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    let mut rig = Rig::new(b, g.spin);
    match g.index {
        25 => gauss(g, &mut rig),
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
        r.line(point(a), point(b), c);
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
    r.dial(Y * 0.531, 1, p[1] as f32 * TAU / 4., GOLD);
    r.label(vec3(-0.49, 0.53, 0.), 0.66, "右拖切换立方体", GOLD);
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
        let center = q + normal * 0.074;
        let e = (q - point(f.balls[0].0)).normalize() / (q - point(f.balls[0].0)).length_squared()
            - (q - negative).normalize() / (q - negative).length_squared();
        r.oriented(center, u * 0.044, v * 0.044, normal * 0.005, GOLD);
        r.arrow(center, center + normal * 0.16, 0.006, WHITE);
        r.arrow(center, center + e.normalize() * 0.16, 0.006, GOLD);
        r.rack(0.32, "白箭头  外法向", WHITE);
        r.rack(0.20, "金箭头  局部电场方向", GOLD);
        r.rack(
            0.08,
            format!("面元夹角  {:.1}°", normal.angle_between(e).to_degrees()),
            WHITE,
        );
        r.rack(-0.08, "正通量青色  负通量粉色", MINT);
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
    r.label(
        vec3(0., -0.545, 0.),
        1.8,
        "沿水平尺拖负电荷  /  每格 0.1 m",
        WHITE,
    );
}
