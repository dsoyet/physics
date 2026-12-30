//! Thermodynamic processes. All simulated stochastic measurements use fixed
//! counter ranges and retain the original seed. Playback never re-samples.
use super::*;
use std::cell::RefCell;
use std::f64::consts::TAU;
#[cfg(test)]
mod tests;
const KB: f64 = 1.380649e-23;
const R: f64 = 8.314462618;
fn xy(x: f64, y: f64) -> Point {
    [x, y, 0.]
}
pub fn spec(n: u8) -> Spec {
    match n {
        1 => Spec::new(
            vec![
                param("质量比", "1", 1., 5., 4., 1.),
                param("等温", "K", 200., 500., 300., 50.),
            ],
            4.,
            "慢的一箱更冷吗，用平均动能核对",
            "三维平衡理想气体，各十万份，展示六十四份",
        ),
        2 => Spec::new(
            vec![
                param("目标体积比", "1", 0.2, 0.9, 0.5, 0.1),
                param("初温", "K", 250., 450., 300., 50.),
            ],
            4.,
            "判断哪缸放热，再核对能量账",
            "单原子理想气体一摩尔，准静态演示",
        ),
        3 => Spec::new(
            vec![
                param("热源", "K", 500., 700., 600., 50.),
                param("冷源", "K", 250., 400., 300., 50.),
                param("等温膨胀比", "1", 1.5, 3., 2., 0.5),
            ],
            4.,
            "闭合前用内能补齐末段做功",
            "卡诺循环，一摩尔单原子理想气体，无功率预测",
        ),
        4 => Spec::new(
            vec![
                param("分箱数", "1", 2., 32., 8., 2.),
                param("粒子数", "1", 100., 2000., 1000., 100.),
            ],
            4.,
            "分箱熵可下降吗，改变粒子数复核",
            "绝热刚性箱，弹性反射，显示前一百粒",
        ),
        5 => Spec::new(
            vec![
                param("扩散率", "m^2/s", 0.005, 0.025, 0.01, 0.005),
                param("投影轴", "1", 0., 3., 0., 1.),
            ],
            2.,
            "用前半程估计扩散率，预测后半程尺度",
            "三维无漂移，独立万条，显示前九十六条",
        ),
        6 => Spec::new(
            vec![
                param("模态", "1", 1., 2., 1., 1.),
                param("热扩散率", "m^2/s", 0.005, 0.03, 0.01, 0.005),
                param("探针角", "rad", 0., TAU, 0., TAU / 24.),
            ],
            8.,
            "第二模态衰减时间能缩短多少",
            "一米绝热环，恒物性，无辐射对流",
        ),
        7 => Spec::new(
            vec![
                param("热导", "W/K", 5., 25., 10., 5.),
                param("热端初温", "K", 350., 500., 400., 25.),
            ],
            60.,
            "怎样加快平衡，又不改变终温",
            "各一百焦每开，内部均温，无相变和损失",
        ),
        8 => Spec::new(
            vec![
                param("质量", "kg", 0.05, 0.2, 0.1, 0.05),
                param("功率", "W", 90., 180., 100., 10.),
                param("剖面比", "1", 0., 1., 0.5, 0.1),
            ],
            720.,
            "质量加倍，平台时长能预报吗",
            "无损，液相比热四千，界面仅示意质量分数",
        ),
        _ => unreachable!(),
    }
}
fn normal(seed: u64, k: u64) -> [f64; 2] {
    let r = (-2. * uniform(seed, k).ln()).sqrt();
    let (a, b) = (uniform(seed, k + 1) * TAU).sin_cos();
    [r * a, r * b]
}
fn draw3(seed: u64, k: u64) -> Point {
    let [x, y] = normal(seed, k);
    [x, y, normal(seed, k + 2)[0]]
}
const COUNT: usize = 100000;
#[derive(Default)]
struct Gas {
    dots: Vec<Point>,
    bins: [usize; 20],
    sums: Point,
}
fn gas(seed: u64, offset: u64) -> Gas {
    let mut g = Gas::default();
    for j in 0..COUNT {
        let a = draw3(seed, offset + j as u64 * 4);
        for (s, v) in g.sums.iter_mut().zip(a) {
            *s += v * v;
        }
        let speed = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        g.bins[((speed * 4.) as usize).min(19)] += 1;
        if j < 64 {
            g.dots.push(a);
        }
    }
    g
}
thread_local! {
static GAS:RefCell<Option<(u64,[Gas;2])>>=const{RefCell::new(None)};
static WALK:RefCell<Option<Walk>>=const{RefCell::new(None)};
}
fn speeds(f: &mut Frame, ratio: f64, temp: f64, t: f64, seed: u64) {
    GAS.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|(s, _)| *s != seed) {
            *cache = Some((seed, [gas(seed, 0), gas(seed, COUNT as u64 * 4)]));
        }
        let boxes = &cache.as_ref().unwrap().1;
        let mut e = [0.; 2];
        let mut rms = [0.; 2];
        for (i, g) in boxes.iter().enumerate() {
            let mass = 6.64e-27 * if i == 0 { 1. } else { ratio };
            let v = (KB * temp / mass).sqrt();
            let x = i as f64 - 0.5;
            f.handle(xy(x, 0.12), 1 - i);
            let color = if i == 0 { MINT } else { PINK };
            for a in &g.dots {
                let [dx, dy, dz] = a.map(|s| s * v * 0.00011);
                let point = [x + dx, 0.13 + dy, dz];
                f.line([x, 0.13, 0.], point, color);
                f.ball(point, 0.01, color);
            }
            let shell = 0.07 * t;
            for j in 0..24 {
                let at = |k: i32| {
                    xy(
                        x + shell * (k as f64 * TAU / 24.).cos(),
                        0.13 + shell * (k as f64 * TAU / 24.).sin(),
                    )
                };
                f.line(at(j), at(j + 1), WHITE);
            }
            for (k, count) in g.bins.iter().enumerate() {
                let u = x - 0.4 + 0.039 * k as f64 * v / 1050.;
                f.line(xy(u, -0.53), xy(u, -0.53 + *count as f64 / 70000.), color);
            }
            rms[i] = v * (g.sums.iter().sum::<f64>() / COUNT as f64).sqrt();
            e[i] = 0.5 * mass * rms[i] * rms[i];
        }
        f.read("甲方均根速", rms[0], "m/s");
        f.read("乙方均根速", rms[1], "m/s");
        f.read("甲平均动能", e[0], "J");
        f.read("乙平均动能", e[1], "J");
        f.read("各箱样本", COUNT as f64, "1");
        for (i, g) in boxes.iter().enumerate() {
            for (j, x) in g.sums.iter().enumerate() {
                f.read(
                    [
                        ["甲横均方", "甲纵均方", "甲深均方"],
                        ["乙横均方", "乙纵均方", "乙深均方"],
                    ][i][j],
                    x * rms[i].powi(2) / g.sums.iter().sum::<f64>(),
                    "m^2/s^2",
                );
            }
        }
    })
}
const PARTICLES: usize = 10000;
struct Walk {
    seed: u64,
    last: Vec<Point>,
    history: Vec<(Point, Vec<Point>)>,
}
impl Walk {
    fn new(seed: u64) -> Self {
        Self {
            seed,
            last: vec![[0.; 3]; PARTICLES],
            history: vec![([0.; 3], vec![[0.; 3]; 96])],
        }
    }
    fn advance(&mut self, index: usize) {
        while self.history.len() <= index {
            let step = self.history.len() - 1;
            let mut ms = [0.; 3];
            for (j, p) in self.last.iter_mut().enumerate() {
                let dw = draw3(self.seed, ((step * PARTICLES + j) * 4) as u64);
                for k in 0..3 {
                    p[k] += dw[k];
                    ms[k] += p[k] * p[k];
                }
            }
            self.history
                .push((ms.map(|v| v / PARTICLES as f64), self.last[..96].to_vec()));
        }
    }
}
fn diffusion(f: &mut Frame, d: f64, proj: usize, t: f64, seed: u64) {
    WALK.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|w| w.seed != seed) {
            *cache = Some(Walk::new(seed));
        }
        let w = cache.as_mut().unwrap();
        let index = (t * 60.).floor() as usize;
        w.advance(index);
        let (ms, dots) = &w.history[index];
        let k = 2. * d / 60.;
        let axes = ms.map(|x| x * k);
        let at = |p: Point| {
            let mut a = p.map(|v| 0.52 * (2. * k.sqrt() * v).tanh());
            if proj > 0 {
                a[proj - 1] = 0.;
            }
            a
        };
        for p in dots {
            f.ball(at(*p), 0.011, MINT);
        }
        for j in 1..=index {
            f.line(at(w.history[j - 1].1[0]), at(w.history[j].1[0]), GOLD);
            for m in 0..3 {
                let chart =
                    |i: usize| xy(0.5 + i as f64 * 0.003, -0.45 + w.history[i].0[m] * k * 6.);
                f.line(chart(j - 1), chart(j), [MINT, GOLD, PINK][m]);
            }
        }
        f.handle(at(dots[0]), 0);
        f.handle(xy(0.72, 0.), 1);
        f.read("总均方位移", axes.iter().sum(), "m^2");
        for j in 0..3 {
            f.read(
                ["横均方位移", "纵均方位移", "深均方位移"][j],
                axes[j],
                "m^2",
            );
        }
        f.read("独立轨迹", PARTICLES as f64, "1");
        f.read("时刻", index as f64 / 60., "s");
        f.read("理论相对标准差", (2. / (3. * PARTICLES as f64)).sqrt(), "1");
        f.note = "六十分之一秒采样，显示坐标压缩";
    })
}
fn carnot(h: f64, c: f64, r: f64, t: f64) -> [f64; 5] {
    let z = (h / c).powf(1.5);
    let ratio = match t.floor() as i32 {
        0 => r.powf(t),
        1 => r * z.powf(t - 1.),
        2 => z * r.powf(3. - t),
        _ => z.powf(4. - t),
    };
    let temp = match t.floor() as i32 {
        0 => h,
        1 => h * (r / ratio).powf(2. / 3.),
        2 => c,
        _ => h / ratio.powf(2. / 3.),
    };
    let volume = 0.01 * ratio;
    [
        volume,
        R * temp / volume,
        R * h * r.ln() * t.min(1.),
        R * c * r.ln() * (t - 2.).clamp(0., 1.),
        temp,
    ]
}
pub fn solve(n: u8, p: &[f64], t: f64, seed: u64) -> Frame {
    let (a, b) = (p[0], p[1]);
    let mut f = Frame::default();
    match n {
        1 => speeds(&mut f, a, b, t, seed),
        2 => {
            let ratio = 1. - (1. - a) * t / 4.;
            let hot = b * ratio.powf(-2. / 3.);
            for i in 0..=1 {
                let x = i as f64 - 0.5;
                let color = if i == 0 { MINT } else { PINK };
                let h = -0.45 + 0.8 * ratio;
                for s in [-1., 1.] {
                    f.line(xy(x + 0.27 * s, -0.45), xy(x + 0.27 * s, 0.42), WHITE);
                }
                f.handle(xy(x, h), i);
                f.line(xy(x - 0.27, h), xy(x + 0.27, h), color);
                // In the piston frame the normalized drift per second scales
                // as sqrt(T/T0)/(V/V0). Integrate along the imposed ramp;
                // multiplying the final speed by t accelerates earlier flights.
                let compression = (1. - a) / 4.;
                let phases = if i == 0 {
                    -ratio.ln() / compression
                } else {
                    3. * (ratio.powf(-1. / 3.) - 1.) / compression
                };
                for j in 0..32 {
                    let y = (uniform(seed, j) + phases * (b / 300.).sqrt()).rem_euclid(2.);
                    f.ball(
                        [
                            x + 0.42 * (uniform(seed, 50 + j) - 0.5),
                            -0.45 + (1. - (y - 1.).abs()) * ratio * 0.8,
                            0.26 * (uniform(seed, 100 + j) - 0.5),
                        ],
                        0.012,
                        color,
                    );
                }
                for j in 0..=60 {
                    let v = 1. - (1. - ratio) * j as f64 / 60.;
                    let u = x - 0.25 + 0.5 * v;
                    f.line(
                        [u, -0.44, -0.25],
                        [
                            u,
                            -0.44 + 0.05 * v.powf(if i == 0 { -1. } else { -5. / 3. }),
                            -0.25,
                        ],
                        color,
                    );
                }
            }
            f.read("等温压比", 1. / ratio, "1");
            f.read("绝热压比", hot / (ratio * b), "1");
            f.read("绝热温度", hot, "K");
            f.read("等温放热", -R * b * ratio.ln(), "J");
            f.read("绝热输入功", 1.5 * R * (hot - b), "J");
        }
        3 => {
            let [v, pressure, qh, qc, temp] = carnot(a, b, p[2], t);
            let at = |time: f64| {
                let u = carnot(a, b, p[2], time);
                xy(0.1 + u[0] * 5., -0.45 + u[1] * 0.0000016)
            };
            for j in 1..=180 {
                let h = t / 180.;
                f.line(
                    at((j - 1) as f64 * h),
                    at(j as f64 * h),
                    [PINK, WHITE, BLUE, GOLD][((j as f64 * h) as usize).min(3)],
                );
            }
            f.ball(at(t), 0.025, MINT);
            let y = -0.4 + v * 6.;
            f.line(xy(-0.8, y), xy(-0.3, y), WHITE);
            for x in [-0.8, -0.3] {
                f.line(xy(x, -0.4), xy(x, 0.55), WHITE);
            }
            f.handle(xy(-0.55, y), 0);
            f.handle(at(t), 2);
            f.line(xy(-0.86, 0.), xy(-0.86, qh / 14000.), PINK);
            f.line(xy(-0.9, 0.), xy(-0.9, -qc / 14000.), BLUE);
            f.read("体积", v, "m^3");
            f.read("压强", pressure, "Pa");
            f.read("吸热", qh, "J");
            f.read("放热", qc, "J");
            f.read("气体做功", qh - qc - 1.5 * R * (temp - a), "J");
            if t == 4. {
                f.read("效率", 1. - qc / qh, "1");
            }
        }
        4 => {
            let count = b as usize;
            let mut bins = vec![0usize; a as usize];
            let mut left = 0;
            let mut energy = 0.;
            for j in 0..count {
                let k = j as u64 * 6;
                let v = draw3(seed, k);
                let x = 1. - ((uniform(seed, k + 4) * 0.5 + t * v[0]).rem_euclid(2.) - 1.).abs();
                energy += v.iter().map(|w| w * w).sum::<f64>() * 0.5 * KB * 300.;
                if x < 0.5 {
                    left += 1;
                }
                let bin = ((x * bins.len() as f64) as usize).min(bins.len() - 1);
                bins[bin] += 1;
                if j < 100 {
                    f.ball(
                        [
                            1.6 * x - 0.8,
                            0.38 * (2. * uniform(seed, k + 5) - 1.),
                            0.22 * v[1].tanh(),
                        ],
                        0.012,
                        MINT,
                    );
                }
            }
            let mut entropy = 0.;
            for (j, c) in bins.iter().enumerate() {
                let x = 1.6 * j as f64 / bins.len() as f64 - 0.8;
                f.line(xy(x, -0.42), xy(x, 0.42), BLUE);
                if *c > 0 {
                    let p = *c as f64 / b;
                    entropy -= p * p.ln();
                }
            }
            // Ballistic free expansion starts at t=0. Once a particle can
            // cross the middle plane the partition must be entirely clear.
            let h = if t == 0. { 0. } else { 0.92 };
            f.handle(xy(0., 0.), 0);
            f.line(xy(0., -0.46 + h), xy(0., 0.46), GOLD);
            f.read("内能", energy, "J");
            f.read("平衡熵差预测", b * KB * 2f64.ln(), "J/K");
            f.read("左侧数", left as f64, "1");
            f.read("右侧数", (count - left) as f64, "1");
            f.read("分箱熵", entropy * b * KB, "J/K");
        }
        5 => diffusion(&mut f, a, b as usize, t, seed),
        6 => {
            let amp = 30. * (-b * (TAU * a).powi(2) * t).exp();
            let radius = |u: f64| 0.38 + 0.004 * amp * (a * u).sin();
            let at = |u: f64| [radius(u) * u.cos(), radius(u) * u.sin(), 0.];
            let mut sum = 0.;
            for j in 0..96 {
                let u = j as f64 * TAU / 96.;
                let d = amp * (a * u).sin();
                sum += 300. + d;
                f.line(at(u), at(u + TAU / 96.), if d > 0. { PINK } else { BLUE });
                if j % 8 == 0 {
                    let start = at(u);
                    let end = at(u - 0.006 * amp * (a * u).cos());
                    f.line(start, end, WHITE);
                    f.ball(end, 0.009, MINT);
                }
            }
            f.handle(at(p[2]), 2);
            f.handle(at(0.), 0);
            f.ball(at(p[2]), 0.025, GOLD);
            f.read("振幅", amp, "K");
            f.read("平均温度", sum / 96., "K");
            f.read("探针温度", 300. + amp * (a * p[2]).sin(), "K");
            f.read("对数幅比", (amp / 30.).ln(), "1");
        }
        7 => {
            let mean = (b + 300.) / 2.;
            let diff = |u: f64| 0.5 * (b - 300.) * (-0.02 * a * u).exp();
            let d = diff(t);
            for s in [-1., 1.] {
                let c = if s < 0. { PINK } else { BLUE };
                let block = xy(0.26 * s, -0.23);
                f.handle(block, if s < 0. { 1 } else { 0 });
                for j in 0..=10 {
                    let y = -0.47 + 0.04 * j as f64;
                    f.line([s * 0.02, y, -0.15], [s * 0.48, y, 0.15], c);
                }
                for j in 1..=64 {
                    let at = |k: i32| {
                        xy(
                            -0.8 + 0.025 * k as f64,
                            0.27 - s * 0.002 * diff(t * k as f64 / 64.),
                        )
                    };
                    f.line(at(j - 1), at(j), c);
                }
            }
            f.line(xy(-0.27, -0.2), xy(-0.27 + a * d * 0.0002, -0.2), GOLD);
            let ds = 100. * ((mean + d) / b).ln();
            let dc = 100. * ((mean - d) / 300.).ln();
            f.read("热端温度", mean + d, "K");
            f.read("冷端温度", mean - d, "K");
            f.read("热流", 2. * a * d, "W");
            f.read("热端熵变", ds, "J/K");
            f.read("冷端熵变", dc, "J/K");
            f.read("总熵变", ds + dc, "J/K");
        }
        8 => {
            let melt = |h: f64| (b * h / (300000. * a)).min(1.);
            let temp = |h: f64| 273.15 + (b * h - 300000. * a).max(0.) / (4000. * a);
            let fraction = melt(t);
            for s in [-1., 1.] {
                f.line(
                    xy(-0.52 + 0.26 * s, -0.45),
                    xy(-0.52 + 0.26 * s, 0.45),
                    WHITE,
                );
            }
            for j in 0..50 {
                let h = j as f64 / 50.;
                let y = h * 0.9 - 0.45;
                f.line(
                    [-0.76, y, p[2] * 0.3],
                    [-0.28, y, p[2] * 0.3],
                    if h < fraction { MINT } else { BLUE },
                );
            }
            let probe = [-0.52, fraction * 0.9 - 0.45, p[2] * 0.3];
            f.handle(probe, 0);
            f.handle(xy(-0.52, -0.48), 1);
            f.ball(probe, 0.025, GOLD);
            for j in 0..120 {
                let at = |k: i32| {
                    let v = t * k as f64 / 120.;
                    let x = 0.05 + 0.0011 * v;
                    [
                        xy(x, -0.42 + 0.0015 * (temp(v) - 273.15)),
                        xy(x, -0.42 + 0.84 * melt(v)),
                    ]
                };
                let start = at(j);
                let end = at(j + 1);
                f.line(start[0], end[0], PINK);
                f.line(start[1], end[1], MINT);
            }
            f.read("温度", temp(t), "K");
            f.read("液相分数", fraction, "1");
            f.read("潜热", 300000. * a * fraction, "J");
            f.read("升温热量", (t * b - 300000. * a).max(0.), "J");
        }
        _ => unreachable!(),
    }
    f
}
