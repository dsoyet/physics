//! FLU-08. Standalone generator, rustc -O --edition 2024 model/src/lab/flu/rebuild.rs -o dist/flow.exe
//! dist/flow.exe model/src/lab/flu/dfg.bin
//! DFG 2D-2, Re 100, 2.2 x 0.41 m, (0.2,0.2) cylinder r=0.05 m.
//! Geometry and benchmark: https://wwwold.mathematik.tu-dortmund.de/~featflow/en/benchmarks/cfdbenchmarking/flow/dfg_benchmark2_re100.html
//! Original D2Q9 BGK solver. dx=5 mm, dt=0.25 ms, mean 1 m/s, nu = 0.001 m²/s.
//! Link interpolation at cylinder, halfway walls, prescribed parabolic inlet (1s startup),
//! downstream zero gradient. Weakly compressible approximation. No 3D inference.
//! Binary v1: header + 501 records of time index u16, lift coefficient f32,
//! and [20][80] signed velocity pairs at 0.025 m/s resolution (x fast).
//! Probe grid starts at (.2525,.0125), spacing .02 m. Sampling at 25 + i*.01 s.
//! Acceptance before use: ALL adjacent lift minima periods 0.32..0.34s, no clipped velocities.
use std::{fs::File, io::Write};
const W: usize = 440;
const H: usize = 82;
const S: usize = W + 2;
const LEN: usize = (H + 2) * S;
const U: f32 = 0.05;
const X: [i32; 9] = [0, 1, 0, 1, 1, -1, 0, -1, -1];
const Y: [i32; 9] = [0, 0, 1, 1, -1, 0, -1, -1, 1];
const WT: [f32; 9] = [
    4. / 9.,
    1. / 9.,
    1. / 9.,
    1. / 36.,
    1. / 36.,
    1. / 9.,
    1. / 9.,
    1. / 36.,
    1. / 36.,
];
fn offset(d: usize) -> isize {
    X[d] as isize + S as isize * Y[d] as isize
}
fn opp(d: usize) -> usize {
    (d + 3) % 8 + 1
}
fn macro_v(p: [f32; 9]) -> (f32, f32, f32) {
    let [a, b, c, d, e, f, g, h, i] = p;
    let rho = a + ((b + f) + (c + g)) + ((d + h) + (e + i));
    (
        rho,
        ((b - f) + (d - h) + (e - i)) / rho,
        ((c - g) + (d - h) - (e - i)) / rho,
    )
}
fn main() {
    let path = std::env::args().nth(1).expect("give output path");
    let mut f = WT.map(|k| vec![k; LEN]);
    let mut g = f.clone();
    let mut links = vec![];
    for y in 1..=H {
        for x in 1..=W {
            let px = x as f32 - 40.5;
            let py = y as f32 - 40.5;
            let r2 = px * px + py * py;
            if r2 <= 100. {
                continue;
            }
            for d in 1..9 {
                let vx = X[d] as f32;
                let vy = Y[d] as f32;
                let a = vx * vx + vy * vy;
                let b = px * vx + py * vy;
                if r2 + 2. * b + a <= 100. {
                    links.push((y * S + x, d, (-b - (b * b - a * (r2 - 100.)).sqrt()) / a));
                }
            }
        }
    }
    let mut out = b"DFG2D2v1".to_vec();
    let mut signal = vec![];
    for step in 1..=120000 {
        for d in 1..9 {
            for x in 1..=W {
                let i = if Y[d] < 0 { S + x } else { H * S + x };
                if Y[d] != 0 {
                    f[opp(d)][i.wrapping_add_signed(offset(d))] = f[d][i];
                }
            }
        }
        for y in 1..=H {
            let z = (y as f32 - 0.5) / H as f32;
            let u = 6. * U * z * (1. - z) * (step as f32 / 4000.).min(1.);
            let i = y * S + 1;
            let (rho, ux, uy) = macro_v(std::array::from_fn(|d| f[d][i + 1]));
            for d in [1, 3, 4] {
                let s = ux + Y[d] as f32 * uy;
                f[d][i.wrapping_add_signed(-offset(d))] = f[d][i + 1]
                    + rho
                        * WT[d]
                        * (1.5 * (ux * ux + uy * uy - u * u) + (u - s) * (3. + 4.5 * (u + s)));
            }
            for d in [5, 7, 8] {
                let j = (y * S + W).wrapping_add_signed(-offset(d));
                f[d][j] = f[d][j - 1];
            }
        }
        let mut lift = 0.;
        for &(i, d, q) in &links {
            let a = f[d][i];
            let b = if q < 0.5 {
                2. * q * a + (1. - 2. * q) * f[d][i.wrapping_add_signed(-offset(d))]
            } else {
                (a + (2. * q - 1.) * f[opp(d)][i]) / (2. * q)
            };
            f[opp(d)][i.wrapping_add_signed(offset(d))] = b;
            lift += (a + b) * Y[d] as f32;
        }
        for i in S + 1..LEN - S - 1 {
            let p = std::array::from_fn(|d| f[d][i.wrapping_add_signed(-offset(d))]);
            let (r, u, v) = macro_v(p);
            let k = 1. - 1.5 * (u * u + v * v);
            for d in 0..9 {
                let w = X[d] as f32 * u + Y[d] as f32 * v;
                g[d][i] = p[d] + (r * WT[d] * (k + w * (3. + 4.5 * w)) - p[d]) / 0.53;
            }
        }
        std::mem::swap(&mut f, &mut g);
        assert!(lift.is_finite(), "step {step}");
        if step % 20000 == 0 {
            println!("step {step}");
        }
        if step >= 100000 && step % 40 == 0 {
            let cl = 2. * lift / (U * U * 20.);
            out.extend_from_slice(&(signal.len() as u16).to_le_bytes());
            out.extend_from_slice(&cl.to_le_bytes());
            signal.push(cl);
            for y in 0..20 {
                for x in 0..80 {
                    let i = (3 + 4 * y) * S + 51 + x * 4;
                    let (_, u, v) = macro_v(std::array::from_fn(|d| f[d][i]));
                    for value in [u, v] {
                        let tick = (value / (U * 0.025)).round();
                        assert!(tick.abs() <= 127.);
                        out.push(tick as i8 as u8);
                    }
                }
            }
        }
    }
    let valleys: Vec<_> = signal
        .windows(3)
        .enumerate()
        .filter(|(_, s)| s[1] < s[0] && s[1] <= s[2])
        .map(|(i, _)| i + 1)
        .collect();
    println!("minima {valleys:?}");
    assert!(
        valleys.len() >= 14
            && valleys
                .windows(2)
                .all(|s| (32..=34).contains(&(s[1] - s[0])))
    );
    File::create(path).unwrap().write_all(&out).unwrap();
}
