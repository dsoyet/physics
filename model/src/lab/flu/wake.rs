//! DFG2D2v1, see rebuild.rs for the model, layout and boundary data.
use super::*;
const FIELD: &[u8] = include_bytes!("dfg.bin");
const STRIDE: usize = 3206;
fn record(data: &[u8], i: usize) -> Option<&[u8]> {
    if i > 500 || !data.starts_with(b"DFG2D2v1") {
        return None;
    }
    let start = 8 + STRIDE * i;
    let r = data.get(start..start + STRIDE)?;
    (u16::from_le_bytes(r[..2].try_into().ok()?) as usize == i).then_some(r)
}
fn lift(r: &[u8]) -> f64 {
    f32::from_le_bytes(r[2..6].try_into().unwrap()) as f64
}
fn velocity(r: &[u8], x: usize, y: usize) -> [f64; 2] {
    let j = 6 + 2 * (x + 80 * y);
    [r[j], r[j + 1]].map(|b| b as i8 as f64 * 0.025)
}
fn spin(r: &[u8], x: usize, y: usize) -> f64 {
    (velocity(r, x + 1, y)[1] - velocity(r, x - 1, y)[1] - velocity(r, x, y + 1)[0]
        + velocity(r, x, y - 1)[0])
        / 0.04
}
fn point(x: f64, y: f64) -> Point {
    [-0.7 + 0.02 * x, -0.24 + 0.038 * y, 0.]
}
fn advect(i: usize, pos: &mut [f64; 2]) -> bool {
    let Some(r) = record(FIELD, i) else {
        return false;
    };
    let [x, y] = *pos;
    if !(0.0..79.).contains(&x) || !(0.0..19.).contains(&y) {
        return false;
    }
    let (a, b) = (x.floor() as usize, y.floor() as usize);
    for (j, u) in [(a, 1. - x.fract()), (a + 1, x.fract())] {
        for (k, v) in [(b, 1. - y.fract()), (b + 1, y.fract())] {
            let [dx, dy] = velocity(r, j, k);
            pos[0] += u * v * dx * 0.5;
            pos[1] += u * v * dy * 0.5;
        }
    }
    true
}
pub fn slice(f: &mut Frame, p: &[f64], t: f64) {
    let i = (t * 100.).round() as usize;
    let Some(r) = record(FIELD, i).filter(|_| (0.0..=5.).contains(&t)) else {
        f.note = "超出切片范围或缺帧";
        return;
    };
    let x = ((p[0] - 0.2525) / 0.02).round() as usize;
    let y = ((p[1] - 0.0125) / 0.02).round() as usize;
    if !(1..79).contains(&x) || !(1..19).contains(&y) {
        f.note = "探针超出切片";
        return;
    }
    let probe = point(x as f64, y as f64);
    f.handle(probe, 0);
    f.ball(probe, 0.028, WHITE);
    let mode = p[2] as u8;
    f.note = match mode {
        0 => "涡量正上负下，最近网格与时刻",
        1 => "流线，冻结当前帧积分",
        2 => "随体轨迹，近半秒",
        _ => "连续染料迹线，近半秒",
    };
    let center = point(-2.625, 9.375);
    f.handle(center, 2);
    for k in 0..36 {
        let at = |j: i32| {
            let a = j as f64 * PI / 18.;
            [center[0] + 0.05 * a.cos(), center[1] + 0.095 * a.sin(), 0.]
        };
        f.line(at(k), at(k + 1), WHITE);
    }
    if mode == 0 {
        for b in 1..19 {
            for a in 1..79 {
                let s = spin(r, a, b);
                let q = point(a as f64, b as f64);
                f.line(
                    q,
                    [
                        q[0],
                        q[1] + 0.014 * s.signum(),
                        (0.005 * s).clamp(-0.3, 0.3),
                    ],
                    if s > 0. { PINK } else { BLUE },
                );
            }
        }
    } else {
        for (h, color) in [(6., MINT), (13., GOLD)] {
            let mut old = None;
            let start = i.saturating_sub(50);
            for j in start..=if mode == 3 { i } else { start } {
                let mut pos = [1., h];
                for k in j..if mode == 1 { j + 90 } else { i } {
                    let before = point(pos[0], pos[1]);
                    if !advect(if mode == 1 { i } else { k }, &mut pos) {
                        break;
                    }
                    if mode != 3 {
                        f.line(before, point(pos[0], pos[1]), color);
                    }
                }
                let next = point(pos[0], pos[1]);
                if let Some(q) = old {
                    f.line(q, next, color);
                }
                f.ball(next, 0.01, color);
                old = Some(next);
            }
        }
    }
    let mut prev = None;
    for j in 0..=i {
        let Some(data) = record(FIELD, j) else {
            f.note = "升力记录缺帧";
            return;
        };
        let tip = [-0.8 + j as f64 * 0.0032, -0.48 + 0.1 * lift(data), 0.];
        if let Some(q) = prev {
            f.line(q, tip, GOLD);
        }
        prev = Some(tip);
    }
    f.read("升力系数", lift(r), "1");
    f.read("涡量", spin(r, x, y), "1/s");
    f.read("模拟时刻", 25. + i as f64 * 0.01, "s");
    f.read("网格横轴", 0.2525 + x as f64 * 0.02, "m");
    f.read("网格纵轴", 0.0125 + y as f64 * 0.02, "m");
}
#[test]
fn truncated() {
    assert!(record(&FIELD[..FIELD.len() - 1], 500).is_none());
}
