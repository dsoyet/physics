//! Synthetic particle and field measurements. Relativistic kinematics and classical fields use c=ℏ=1.
use super::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
const MUON: f64 = 0.1056583755;
#[cfg(test)]
mod tests {
    use super::*;
    fn r(f: &Frame, k: &str) -> f64 {
        f.readings.iter().find(|a| a.0 == k).unwrap().1
    }
    fn eq(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * b.abs().max(1.), "{a} vs {b}");
    }
    #[test]
    fn hep_01() {
        let l = |n| r(&solve(1, &[n, 2.], 0., 0), "真空波长");
        assert!((655.0..=658.).contains(&l(3.)));
        assert!(l(4.) - l(5.) < l(3.) - l(4.));
    }
    #[test]
    fn hep_02() {
        let a = solve(2, &[0.1, FRAC_PI_2, 1e8], 0., 0);
        let b = solve(2, &[0.2, 0., 1e8], 0., 0);
        eq(r(&a, "中央分量"), 1.);
        eq(r(&b, "中央分量"), 0.);
        eq(r(&b, "频移") / r(&a, "频移"), 2.);
    }
    // Fixed N and seed. Four standard deviations for a binomial survival fraction.
    #[test]
    fn hep_03() {
        assert!(solve(3,&[2.,0.],0.,4101).readings.iter().all(|v|v.0!="首个寿命"));
        let a = solve(3, &[2., 0.], 1e-6, 4101);
        let b = solve(3, &[2., 1.], 2e-6, 4101);
        eq(r(&a, "存活数"), r(&b, "存活数"));
        let q = (-1f64).exp();
        assert!((r(&a, "存活率") - q).abs() < 4. * (q * (1. - q) / 4096.).sqrt());
    }
    #[test]
    fn hep_04() {
        for beta in [0., 0.6, -0.8] {
            let f = solve(4, &[5., beta, FRAC_PI_2], 0., 0);
            eq(r(&f, "静系动量"), 2.);
            eq(r(&f, "重建质量"), 5.);
        }
        assert!(solve(4, &[2.9, 0., 0.], 0., 0).readings.is_empty());
    }
    #[test]
    fn mass_window_membership_is_independent_of_the_display_frame() {
        // With the transverse cut disabled all 20 exact 100 GeV lines lie
        // in [100,102), regardless of the boost applied to the displayed pair.
        let expected=(5..=100).step_by(5).collect::<Vec<_>>();
        for beta in [0.1,-0.8,0.8,0.]{
            let p=[beta,20.,0.,1.];
            assert_eq!(members(&p,4101,100,15),expected,"beta={beta}");
            assert!(members(&p,4101,100,14).is_empty());
            for (m,j) in [(70.,Some(0)),(100.-1e-8,Some(14)),(100.,Some(15)),(110.,None)] {
                assert_eq!(accepted_pair(&p,daughters(m,MUON,1.,2.)).unwrap().1,j);
            }
        }
    }

    #[test]
    fn hep_05() {
        let a = solve(5, &[0., 10., 0., 1.], 100., 4101);
        let b = solve(5, &[0.8, 20., 0., 1.], 100., 4101);
        let mut ids=(0..10).flat_map(|j|members(&[0.,10.,0.,1.],4101,100,j)).collect::<Vec<_>>();
        ids.sort();
        assert_eq!(ids,(1..=100).collect::<Vec<_>>());
        eq(r(&a, "入选"), 100.);
        eq(r(&b, "入选"), 100.);
        for i in 0..100 {
            let pair = synthetic(4101, i);
            let boosted = pair.map(|q| boost(q, 0.8));
            eq(invariant(pair), invariant(boosted));
            eq(invariant(pair), 80. + (i % 5) as f64 * 5.);
        }
        let c = solve(5, &[0., 10., 100., 1.], 100., 4101);
        eq(r(&c, "入选"), 0.);
    }
    #[test]
    fn hep_06() {
        let point = |k| r(&solve(6, &[1.5, k, 12.], 0., 0), "模频率");
        eq(point(0.), 1.5);
        let m2 = point(1.).powi(2) - 1.;
        eq(point(4.).powi(2) - 16., m2);
        eq(point(7.), (m2 + 49.).sqrt());
    }
    #[test]
    fn hep_07() {
        let a = solve(7, &[0., 1., 2.], 0., 0);
        let b = solve(7, &[PI, 1., 2.], 0., 0);
        eq(r(&a, "总荷"), r(&b, "总荷"));
        eq(r(&a, "总能量"), r(&b, "总能量"));
        // Composite midpoint: O(h²) with |j''|<1 for either boundary, error < 1e-7 over t=1.
        let flux = (0..1024)
            .map(|j| {
                r(
                    &solve(7, &[0., 1., 2.], (j as f64 + 0.5) / 1024., 0),
                    "净流入",
                )
            })
            .sum::<f64>()
            / 1024.;
        let g = solve(7, &[0., 1., 2.], 1., 0);
        assert!((r(&g, "局域荷") - r(&a, "局域荷") - flux).abs() <= 1e-7);
    }
    #[test]
    fn hep_08() {
        let f = solve(8, &[1., 2., 1., 0.], 0., 0);
        eq(r(&f, "径向曲率"), 16.);
        eq(r(&f, "切向曲率"), 0.);
        let g = solve(8, &[-1., 2., 1., 0.], 0., 0);
        eq(r(&g, "径向曲率"), r(&g, "切向曲率"));
    }
}
pub fn spec(n: u8) -> Spec {
    let speed = || param("速度比", "1", -0.8, 0.8, 0., 0.1);
    match n {
        1 => Spec::new(
            vec![
                param("初态", "1", 3., 12., 3., 1.),
                param("末态", "1", 1., 2., 2., 1.),
            ],
            5.,
            "从邻近能级预测缺失谱线",
            "氢能级近似，忽略精细结构和强度",
        ),
        2 => Spec::new(
            vec![
                param("磁场", "T", 0.05, 0.3, 0.1, 0.05),
                param("观测角", "rad", 0., FRAC_PI_2, FRAC_PI_2, PI / 12.),
                param("谱宽", "Hz", 1e8, 1e9, 1e8, 1e8),
            ],
            6.,
            "沿场观察，中央峰还有吗",
            "弱场自旋单重态，正常塞曼效应",
        ),
        3 => Spec::new(
            vec![
                param("洛伦兹因子", "1", 1., 3., 2., 0.5),
                param("实验室系", "1", 0., 1., 0., 1.),
            ],
            6e-6,
            "能用寿命预言单次衰变吗",
            "4096次指数抽样，平均固有寿命1微秒",
        ),
        4 => Spec::new(
            vec![
                param("母质量", "GeV", 2., 8., 5., 0.5),
                speed(),
                param("出射角", "rad", 0., PI, FRAC_PI_2, PI / 12.),
            ],
            4.,
            "怎样补全第二条动量",
            "子质量各1.5GeV，方向为运动学示意",
        ),
        5 => Spec::new(
            vec![
                speed(),
                param("箱数", "1", 5., 30., 10., 5.),
                param("横动量下限", "GeV", 0., 100., 0., 5.),
                param("事件", "1", 1., 100., 1., 1.),
            ],
            100.,
            "改变分箱和筛选后峰还在吗",
            "合成双缪子，筛选会改变分母",
        )
        .trials(4101),
        6 => Spec::new(
            vec![
                param("质量", "1", 0.5, 2., 1., 0.25),
                param("模序号", "1", 0., 8., 1., 1.),
                param("截断", "1", 1., 12., 8., 1.),
            ],
            6.,
            "用两个模式预测第三个频率",
            "自然单位，盒长2π，经典标量场",
        ),
        7 => Spec::new(
            vec![
                param("相位", "rad", 0., TAU, 0., PI / 12.),
                param("左界", "1", 0., PI, 1., 0.25),
                param("窗宽", "1", 0.25, PI, 2., 0.25),
            ],
            8.,
            "从边界流预报局部荷的变化",
            "自然单位自由复场，全局相位对称",
        ),
        8 => Spec::new(
            vec![
                param("谷半径平方", "1", -1., 1., 1., 0.25),
                param("耦合", "1", 0.5, 2., 1., 0.25),
                param("径向", "1", 0., 1., 1., 1.),
                param("方位", "rad", 0., TAU, 0., PI / 12.),
            ],
            6.,
            "沿哪个方向微扰没有线性恢复力",
            "经典势能密度，不能推出规范场质量",
        ),
        _ => unreachable!(),
    }
}
fn plot(f: &mut Frame, n: usize, col: u32, g: impl Fn(f64) -> Point) {
    let mut a = g(0.);
    for i in 1..=n {
        let b = g(i as f64 / n as f64);
        f.line(a, b, col);
        a = b;
    }
}
fn level(n:f64)->f64 { -13.6 / (n*n) }
pub fn hydrogen_nm(start:f64,end:f64)->f64{1240./(level(start)-level(end))}
fn hydrogen(f: &mut Frame, p: &[f64], t: f64) {
    let l = |n: f64| hydrogen_nm(n,p[1]);
    let y = |n: f64| 0.54 - 1.05 / n;
    for i in 1..=12 {
        let n = i as f64;
        f.line(
            [-0.88, y(n), 0.],
            [-0.2, y(n), 0.],
            if p.contains(&n) { MINT } else { BLUE },
        );
        if n >= 3. {
            let x = 0.1 + 0.77 * (l(n) - l(12.)) / (l(3.) - l(12.));
            f.line(
                [x, -0.24, 0.],
                [x, 0.24, 0.],
                if n == p[0] { GOLD } else { BLUE },
            );
        }
    }
    for i in [0, 1] {
        f.handle([-0.57, y(p[i]), 0.], i);
    }
    // The animation is the movement of the spectrometer on its guide.
    // There are no intermediate electron states on the diagram.
    let end = y(p[1]);
    f.line([-0.57, y(p[0]), 0.04], [-0.57, end, 0.04], GOLD);
    f.line([-0.62, end + 0.06, 0.04], [-0.57, end, 0.04], GOLD);
    f.line([-0.52, end + 0.06, 0.04], [-0.57, end, 0.04], GOLD);
    f.read("真空波长", l(p[0]), "nm");
    f.read("能级差", level(p[0]) - level(p[1]), "eV");
    f.note = if t < 5. {"蓝线为参考 · 对准后显示谱线，箭头只连接能级"}
             else {"光谱仪已对准 · 金色为选中跃迁，点击波长刻度核对"};
}
fn zeeman(f: &mut Frame, p: &[f64], t: f64) {
    let shift = p[0] * 1.39962449e10;
    let pi = p[1].sin().powi(2);
    let sigma = (1. + p[1].cos().powi(2)) / 2.;
    let axis = [-0.51, 0., 0.];
    f.line([-0.51, -0.44, 0.], [-0.51, 0.44, 0.], MINT);
    f.handle(axis, 0);
    let camera = [-0.51 + 0.38 * p[1].sin(), 0.38 * p[1].cos(), 0.];
    f.line(axis, camera, WHITE);
    f.ball(camera, 0.034, BLUE);
    f.handle(camera, 1);
    let trace = |u: f64| {
        let x = (u - 0.5) * 1.1e10;
        let line = |q: f64| (-0.5 * ((x - q) / p[2]).powi(2)).exp();
        [
            0.03 + 0.88 * u,
            -0.4 + 0.32 * (pi * line(0.) + sigma * (line(-shift) + line(shift))),
            0.,
        ]
    };
    plot(f, 200, BLUE, trace);
    f.ball(trace(t / 6.), 0.017, GOLD);
    f.read("频移", shift, "Hz");
    f.read("中央分量", pi, "1");
    f.read("单侧分量", sigma, "1");
    f.read("扫描频移", (t / 6. - 0.5) * 1.1e10, "Hz");
}
fn decay(f: &mut Frame, p: &[f64], t: f64, seed: u64) {
    let gamma = if p[1] > 0.5 { p[0] } else { 1. };
    let mut live = 0;
    let mut bins = [0; 61];
    for i in 0..4096 {
        let lifetime = -uniform(seed, i).ln() * 1e-6 * gamma;
        if lifetime > t {
            live += 1;
        }
        if let Some(bin) = bins.get_mut((lifetime * 1e7) as usize) {
            *bin += 1;
        }
        if i < 256 {
            let a = [
                -0.91 + 0.05 * (i % 16) as f64,
                0.38 - 0.05 * (i / 16) as f64,
                0.,
            ];
            if lifetime > t {
                f.ball(a, 0.014, MINT);
            } else {
                f.line(a, [a[0] + 0.011, a[1], 0.], BLUE);
            }
            if i == 0 {
                f.handle(a, 0);
                if lifetime<=t { f.read("首个寿命", lifetime, "s"); }
            }
        }
    }
    let mut survivors = 4096;
    for (j, bin) in bins.into_iter().enumerate() {
        let x = j as f64 * 0.014 + 0.08;
        let rate = survivors as f64 / 4096.;
        let err = 1.96 * (rate * (1. - rate) / 4096.).sqrt();
        if (j as f64) * 1e-7 <= t {
            f.line([x, rate - err - 0.5, 0.], [x, rate + err - 0.5, 0.], BLUE);
            f.ball([x, rate - 0.5, 0.], 0.007, MINT);
        }
        survivors -= bin;
    }
    plot(f, 60, GOLD, |u| {
        [0.08 + u * 0.84, (-6. * u / gamma).exp() - 0.5, 0.]
    });
    f.handle([0.08, 0.5, 0.], 1);
    f.read("存活数", live as f64, "1");
    f.read("存活率", live as f64 / 4096., "1");
    f.read("总数", 4096., "1");
    f.read("理论存活", (-1e6 * t / gamma).exp(), "1");
    if t > 0. && live > 0 {
        f.read("半对数斜率", (live as f64 / 4096.).ln() / t, "1/s");
    }
    f.note = "格点显示前256个，误差线为正态近似";
}

type Four = [f64; 4];
fn boost([e, x, y, z]: Four, b: f64) -> Four {
    let gamma = 1. / (1. - b * b).sqrt();
    [gamma * (e + b * x), gamma * (x + b * e), y, z]
}
fn invariant([a, b]: [Four; 2]) -> f64 {
    ((a[0] + b[0]).powi(2) - (a[1] + b[1]).powi(2) - (a[2] + b[2]).powi(2) - (a[3] + b[3]).powi(2))
        .max(0.)
        .sqrt()
}
fn daughters(m: f64, d: f64, theta: f64, phi: f64) -> [Four; 2] {
    let p = ((m / 2.).powi(2) - d * d).sqrt();
    [-p, p].map(|a| {
        [
            m / 2.,
            a * theta.sin() * phi.cos(),
            a * theta.sin() * phi.sin(),
            a * theta.cos(),
        ]
    })
}
fn synthetic(seed: u64, i: u64) -> [Four; 2] {
    let mass = 80. + (i % 5) as f64 * 5.;
    daughters(
        mass,
        MUON,
        (2. * uniform(seed, 2 * i) - 1.).acos(),
        TAU * uniform(seed, 2 * i + 1),
    )
}
fn vectors(f: &mut Frame, pair: [Four; 2], origin: Point, scale: f64) {
    for (i, q) in pair.into_iter().enumerate() {
        let a = std::array::from_fn(|j| origin[j] + scale * q[j + 1]);
        let col = if i == 0 { GOLD } else { MINT };
        f.line(origin, a, col);
        f.ball(a, 0.019, col);
        f.read(["能量一", "能量二"][i], q[0], "GeV");
        f.read(["横向一", "横向二"][i], q[1], "GeV");
        f.read(["竖向一", "竖向二"][i], q[2], "GeV");
        f.read(["纵向一", "纵向二"][i], q[3], "GeV");
    }
    f.read("重建质量", invariant(pair), "GeV");
}
fn two_body(f: &mut Frame, p: &[f64], t: f64) {
    f.handle([0.; 3], 0);
    if p[0] < 3. {
        f.note = "低于质量阈值，不能产生事件";
        return;
    }
    let rest = daughters(p[0], 1.5, p[2], 0.);
    let pair = rest.map(|q| boost(q, p[1]));
    let norm = (p[0] * p[0] / 4. - 2.25).sqrt();
    f.read("静系动量", norm, "GeV");
    vectors(f, pair, [0.; 3], 0.08);
    let x = t * 0.24 - 0.48;
    for q in pair {
        f.line([x, -0.46, 0.], [x, -0.46 + 0.077 * q[0], 0.], BLUE);
    }
    f.handle([pair[1][1] * 0.08, pair[1][2] * 0.08, pair[1][3] * 0.08], 2);
}
fn accepted_pair(p:&[f64],pair:[Four;2])->Option<([Four;2],Option<usize>)>{
    let boosted=pair.map(|q|boost(q,p[0]));
    if boosted.iter().any(|q|q[1].hypot(q[2])<p[2]) {return None}
    // Bin using the input four-vectors, as for the independent event-id
    // index. Re-evaluating M after an arbitrary display boost split exact
    // 100 GeV lines across adjacent bins. The pT cut stays in the chosen frame.
    let mass=invariant(pair);
    let bin=(70.0..110.0).contains(&mass).then(||((mass-70.)*p[1]/40.).floor() as usize);
    Some((boosted,bin))
}

/// One-based event IDs in an acquired synthetic histogram only.
pub fn members(p:&[f64],seed:u64,tick:u64,bin:usize)->Vec<u64>{
    (0..tick.min(100)).filter_map(|i|{
        let (_,index)=accepted_pair(p,synthetic(seed,i))?;
        (index==Some(bin)).then_some(i+1)
    }).collect()
}

fn histogram(f: &mut Frame, p: &[f64], pairs: impl Iterator<Item = [Four; 2]>) {
    let n = p[1].round() as usize;
    let mut bins = vec![0; n];
    let mut total = 0;
    let mut accepted = 0;
    let mut selected = None;
    for pair in pairs {
        total+=1;
        let Some((boosted,bin))=accepted_pair(p,pair) else{continue};
        if let Some(j)=bin{bins[j]+=1;}
        accepted += 1;
        if total == p[3] as usize {
            selected = Some(boosted);
        }
    }
    f.read("入选", accepted as f64, "1");
    f.read("总数", total as f64, "1");
    f.read("窗内", bins.iter().sum::<i32>() as f64, "1");
    if let Some(pair) = selected {
        vectors(
            f,
            pair,
            [-0.49, 0., 0.],
            0.42 / (pair[0][0].max(pair[1][0])),
        );
        f.read("事例", p[3], "1");
    } else {
        f.note = "未到该事件或未通过筛选";
    }
    for (i, count) in bins.into_iter().enumerate() {
        let x = 0.09 + (i as f64 + 0.5) / n as f64 * 0.8;
        f.line(
            [x, -0.48, 0.],
            [x, -0.48 + count as f64 / total.max(1) as f64, 0.],
            MINT,
        );
    }
    f.handle([-0.49, 0., 0.], 0);
    f.handle([0.49, -0.48, 0.], 1);
    f.read("窗起点", 70., "GeV");
    f.read("箱宽", 40. / n as f64, "GeV");
}
fn klein(f: &mut Frame, p: &[f64], t: f64) {
    let (m, k, n) = (p[0], p[1], p[2] as usize);
    let omega = |q: f64| m.hypot(q);
    let coefficient = |q: f64| (-q * q / 24.).exp() * if q == 0. { 0.5 } else { 1. };
    let field = |x: f64, n: usize| {
        (0..=n)
            .map(|j| {
                let q = j as f64;
                coefficient(q) * (q * x).cos() * (omega(q) * t).cos()
            })
            .sum::<f64>()
    };
    for z in -2..=2 {
        let depth = z as f64 * 0.16;
        plot(f, 64, if z == 0 { MINT } else { BLUE }, |u| {
            [-0.94 + 1.04 * u, field(TAU * (u - 0.5), n) * 0.115, depth]
        });
    }
    let error = (0..128)
        .map(|i| {
            let x = TAU * i as f64 / 128.;
            (field(x, n) - field(x, 32)).powi(2)
        })
        .sum::<f64>();
    let pos = |q: f64| [0.54 + q * 0.03, 0.28, 0.];
    for i in -(n as i32)..=n as i32 {
        let q = i as f64;
        let mut a = pos(q);
        a[1] += 0.21 * coefficient(q) * (omega(q) * t).cos();
        f.line(pos(q), a, if q.abs() == k { GOLD } else { BLUE });
    }
    let pt = |a: f64| {
        [
            0.54 + 0.2 * coefficient(k) * a.cos(),
            -0.26 - 0.2 * coefficient(k) * a.sin(),
            0.,
        ]
    };
    plot(f, 48, BLUE, |u| pt(u * TAU));
    f.ball(pt(t * omega(k)), 0.016, GOLD);
    f.handle(pos(k), 1);
    f.handle([-0.42, 0., 0.], 2);
    f.read("模频率", omega(k), "1");
    f.read("振幅", coefficient(k) * (omega(k) * t).cos(), "1");
    f.read("均方根误差", (error / 128.).sqrt(), "1");
    f.read("共轭模", -k, "1");
}
/// Region charge and the two oriented boundary currents. These use the same
/// phase convention as the frame and are independent of global phase.
pub fn charge_window(p:&[f64],t:f64)->[f64;3]{
    let (a,b)=(p[1],p[1]+p[2]);
    let (u,v)=(2f64.sqrt(),5f64.sqrt());
    let j=|x:f64|1.5+1.5*(x-(v-u)*t).cos();
    let area=|x:f64|(u+v/4.)*x+0.5*(u+v)*(x-(v-u)*t).sin();
    [area(b)-area(a),j(a),j(b)]
}
fn charge(f: &mut Frame, p: &[f64], t: f64) {
    let (phase, a, b) = (p[0], p[1], p[1] + p[2]);
    let (u, v) = (2f64.sqrt(), 5f64.sqrt());
    let mut total = 0.;
    let mut energy = 0.;
    for j in 0..64 {
        let x = TAU * j as f64 / 64.;
        let (s, c) = (x - u * t + phase).sin_cos();
        let (l, r) = (2. * x - v * t + phase).sin_cos();
        let (re, im) = (c + 0.5 * r, s + 0.5 * l);
        let (dt_re, dt_im) = (u * s + 0.5 * v * l, -u * c - 0.5 * v * r);
        let (dx_re, dx_im) = (-s - l, c + r);
        total += (im * dt_re - re * dt_im) * TAU / 64.;
        energy +=
            (dt_re * dt_re + dt_im * dt_im + dx_re * dx_re + dx_im * dx_im + re * re + im * im)
                * TAU
                / 64.;
        let pos = -0.92 + x * 0.29;
        f.line(
            [pos, 0., 0.],
            [pos, re * 0.26, im * 0.26],
            if x >= a && x <= b { MINT } else { BLUE },
        );
        if j%4==0{
            f.line([pos,0.,0.],[pos,dt_re*0.117,dt_im*0.117],PINK);
        }
    }
    let [local,left,right]=charge_window(p,t);
    for (x, h,current) in [(a, 1,left), (b, 2,right)] {
        let pos = -0.92 + x * 0.29;
        f.line([pos, -0.41, 0.], [pos, 0.41, 0.], WHITE);
        f.line(
            [pos - 0.03 * current, -0.49, 0.],
            [pos + 0.03 * current, -0.49, 0.],
            GOLD,
        );
        f.handle([pos, 0.41, 0.], h);
    }
    f.handle([-0.92, 0., 0.], 0);
    for (k, x) in [
        ("总荷", total),
        ("总能量", energy),
        ("局域荷", local),
        ("净流入", left - right),
        ("左流", left),
        ("右流", right),
    ] {
        f.read(k, x, "1");
    }
}
fn valley(f: &mut Frame, p: &[f64], t: f64) {
    let (v2, l, radial, q) = (p[0], p[1], p[2] > 0.5, p[3]);
    let r = v2.max(0.).sqrt();
    let field = |x: f64, y: f64| l * (x * x + y * y - v2).powi(2);
    let base = field(r, 0.);
    let pt = |x: f64, y: f64| {
        [
            0.5 * x,
            -0.38 + (field(x, y) - base) * 0.24 / (1. + v2.abs()),
            y * 0.38,
        ]
    };
    for i in 1..=12 {
        let d = i as f64 * 0.1;
        plot(f, 44, if i == 10 { MINT } else { BLUE }, |a| {
            pt(d * (a * TAU).cos(), d * (a * TAU).sin())
        });
    }
    let d = 0.18 * (t * TAU / 3.).sin();
    let (x, y) = if radial { (r + d, 0.) } else { (r, d) };
    let at = pt(x * q.cos() - y * q.sin(), x * q.sin() + y * q.cos());
    f.ball(at, 0.025, GOLD);
    f.handle(at, 3);
    f.handle(pt(0., 0.), 0);
    f.read("径向曲率", 4. * l * (3. * r * r - v2), "1");
    f.read("切向曲率", 4. * l * (r * r - v2), "1");
    f.read("势能增量", field(x, y) - base, "1");
    f.read("微扰", d, "1");
}
pub fn solve(n: u8, p: &[f64], t: f64, seed: u64) -> Frame {
    let mut f = Frame::default();
    match n {
        1 => hydrogen(&mut f, p, t),
        2 => zeeman(&mut f, p, t),
        3 => decay(&mut f, p, t, seed),
        4 => two_body(&mut f, p, t),
        5 => histogram(&mut f, p, (0..t as u64).map(|i| synthetic(seed, i))),
        6 => klein(&mut f, p, t),
        7 => charge(&mut f, p, t),
        8 => valley(&mut f, p, t),
        _ => unreachable!(),
    }
    f
}

/// A local teaching subset. Four-vectors in [E, px, py, pz] order.
/// The sign order is explicit. No event metadata or raw detector data is exported.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Dimuon {
    event: u64,
    minus: Four,
    plus: Four,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    source: String,
    version: String,
    selection: String,
    units: String,
    events: Vec<Dimuon>,
}
pub fn import_pairs(
    data: &str,
    index: usize,
    beta: f64,
    pt: f64,
) -> anyhow::Result<serde_json::Value> {
    anyhow::ensure!(data.len() <= 8_000_000 && beta.abs() <= 0.8 && (0.0..=100.).contains(&pt));
    let s: Source = serde_json::from_str(data)?;
    anyhow::ensure!(
        !s.source.trim().is_empty()
            && !s.version.trim().is_empty()
            && !s.selection.trim().is_empty()
            && s.units == "GeV"
            && s.events.len() <= 20_000
            && index < s.events.len(),
        "missing provenance, selection, units or event"
    );
    let mut ids = std::collections::HashSet::new();
    let mut window = vec![Vec::new(); 10];
    for event in &s.events {
        anyhow::ensure!(ids.insert(event.event), "duplicate event");
        for [e, x, y, z] in [event.minus, event.plus] {
            // Support values rounded to 0.001 GeV: sum of component absolute rounding bounds.
            anyhow::ensure!(
                (MUON..1e5).contains(&e) && (e - x.hypot(y).hypot(z).hypot(MUON)).abs() <= 0.002,
                "invalid muon energy or momentum"
            );
        }
        let pair = [event.minus, event.plus];
        let after = pair.map(|q| boost(q, beta));
        let m = invariant(pair);
        anyhow::ensure!(
            (m - invariant(after)).abs() < 1e-6 * m.max(1.),
            "boost residual exceeds numerical budget"
        );
        if after.iter().all(|q| q[1].hypot(q[2]) >= pt) && (70.0..110.0).contains(&m) {
            window[((m - 70.) / 4.).floor() as usize].push(event.event);
        }
    }
    let mut frame = Frame::default();
    histogram(
        &mut frame,
        &[beta, 10., pt, (index + 1) as f64],
        s.events.iter().map(|e| [e.minus, e.plus]),
    );
    Ok(
        serde_json::json!({"source":s.source,"version":s.version,"original_selection":s.selection,"boost_x":beta,"pt_min_GeV":pt,"selected_id":s.events[index].event,"event_ids_by_bin":window,"warning":"样本受来源筛选与横动量截断，不能推断总体产额","frame":frame}),
    )
}
#[test]
fn dimuon_source() {
    let valid = r#"{"source":"synthetic","version":"1","selection":"opposite","units":"GeV","events":[{"event":21,"minus":[45,45,0,0],"plus":[45,-45,0,0]}]}"#;
    let out = import_pairs(valid, 0, 0.6, 0.).unwrap();
    assert_eq!(out["event_ids_by_bin"][5][0], 21);
    assert!(import_pairs(&valid.replace("synthetic", ""), 0, 0., 0.).is_err());
    assert!(import_pairs(&valid.replace("-45", "-80"), 0, 0., 0.).is_err());
}
