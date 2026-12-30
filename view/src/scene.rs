use super::*;
use protocol::Track;
use render::Mesh;

const WHITE: u32 = 0xebf6ff;
const AQUA: u32 = 0x49edd3;
const CYAN: u32 = 0x75c7ff;
const AMBER: u32 = 0xffc468;
const A_COLOR: u32 = 0xff9585;
const MUTED: u32 = 0x9cb7ca;
const INK: u32 = 0x0b1724;
const LINE: u32 = 0x324f63;

fn selected(s: &Scene, t: Target) -> bool {
    s.held.or(s.hover) == Some(t)
}

fn shade(c: u32, k: f32) -> u32 {
    let values = c.to_be_bytes();
    u32::from_be_bytes(values.map(|channel| (channel as f32 * k) as u8))
}
impl Mesh {
    // Oriented cut rods, a sphere with vertex lighting and thin strokes for
    // scales provide binocular depth without a separate shadow pass.
    fn rod(&mut self, a: Vec3, b: Vec3, r: f32, color: u32) {
        let axis = (b - a).normalize_or_zero();
        if axis == Vec3::ZERO {
            return;
        }
        let x = axis.any_orthonormal_vector();
        let y = axis.cross(x);
        let ring = |i: f32| {
            let t = i * PI / 6.;
            let n = x * t.cos() + y * t.sin();
            let k = 0.74 + 0.38 * n.dot(vec3(-0.55, 0.67, 0.51));
            (n * r, shade(color, k))
        };
        let (mut p, mut c) = ring(0.);
        for i in 1..=12 {
            let (q, d) = ring(i as f32);
            self.quad([a + p, b + p, b + q, a + q], [c, c, d, d]);
            self.triangle([a, a + p, a + q], shade(color, 0.84));
            self.triangle([b, b + p, b + q], color);
            (p, c) = (q, d);
        }
    }
    fn sphere(&mut self, p: Vec3, r: f32, color: u32) {
        let point = |i: f32, j: f32| {
            let az = i * PI / 12.;
            let el = j * PI / 16.;
            let n = vec3(el.cos() * az.sin(), el.sin(), el.cos() * az.cos());
            let diffuse = n.dot(vec3(-0.48, 0.69, 0.54)).max(0.);
            let rim = (1. - n.z.abs()).powi(3);
            let specular = n.dot(vec3(-0.33, 0.5, 0.8)).max(0.).powi(32);
            let base = shade(color, 0.43 + 0.68 * diffuse + 0.45 * rim).to_be_bytes();
            let c = u32::from_be_bytes(base.map(|v| (v as f32 + specular * 172.) as u8));
            (p + n * r, c)
        };
        for j in -8..8 {
            let (mut a, mut ac) = point(0., j as f32);
            let (mut b, mut bc) = point(0., (j + 1) as f32);
            for i in 1..=24 {
                let (c, cc) = point(i as f32, j as f32);
                let (d, dc) = point(i as f32, (j + 1) as f32);
                self.quad([a, b, d, c], [ac, bc, dc, cc]);
                (a, ac, b, bc) = (c, cc, d, dc);
            }
        }
    }
    fn rect(&mut self, p: Vec3, w: f32, h: f32, bottom: u32, top: u32) {
        let (x, y) = (Vec3::X * w / 2., Vec3::Y * h / 2.);
        self.quad(
            [p - x - y, p + x - y, p + x + y, p - x + y],
            [bottom, bottom, top, top],
        );
    }
    fn plate(&mut self, p: Vec3, w: f32, h: f32, r: f32, c: u32) {
        let h2 = h - 2. * r;
        let w2 = w - 2. * r;
        self.rect(p, w, h2, c, c);
        for dy in [-1., 1.] {
            let y = p + Vec3::Y * dy * h2 / 2.;
            self.rect(y + Vec3::Y * dy * r / 2., w2, r, c, c);
            for dx in [-1., 1.] {
                let q = y + Vec3::X * dx * w2 / 2.;
                let point =
                    |i: f32| q + vec3(dx * (i * PI / 6.).cos(), dy * (i * PI / 6.).sin(), 0.) * r;
                for i in 0..3 {
                    self.triangle([q, point(i as f32), point(i as f32 + 1.)], c);
                }
            }
        }
    }
    fn stroke(&mut self, a: Vec3, b: Vec3, width: f32, color: u32) {
        let u = (b - a).cross(Vec3::Z).normalize_or_zero() * (width / 2.);
        self.quad([a - u, a + u, b + u, b - u], [color; 4]);
    }
    fn ring(&mut self, c: Vec3, r: f32, w: f32, color: u32) {
        let point = |i: f32| c + vec3((i * PI / 10.).cos(), (i * PI / 10.).sin(), 0.) * r;
        let mut p = point(0.);
        for i in 1..=20 {
            let q = point(i as f32);
            self.stroke(p, q, w, color);
            p = q;
        }
    }
    fn stand(&mut self, s: &Scene) {
        self.rect(vec3(0., 0., -3.), 16., 8., 0x253845, 0x07121c);
        // Quiet back wall, cutout shadow behind the frame and a satin worktop.
        for i in -3..=3 {
            let x = i as f32 * 1.8;
            self.rect(vec3(x, 0., -2.96), 0.012, 6., 0x14202a, 0x0f202f);
        }
        self.quad(
            [
                vec3(-9., -1.46, -3.),
                vec3(9., -1.46, -3.),
                vec3(9., -1.46, 3.),
                vec3(-9., -1.46, 3.),
            ],
            [0x263846, 0x263846, 0x08121a, 0x08121a],
        );
        let desk = |x, z| vec3(x, -0.623, z);
        self.quad(
            [
                desk(-1.72, -0.43),
                desk(1.72, -0.43),
                desk(1.72, 0.15),
                desk(-1.72, 0.15),
            ],
            [0x1d303c, 0x1d303c, 0x526978, 0x526978],
        );
        self.rect(APRON, APRON_SIZE.0, APRON_SIZE.1, 0x081525, 0x213646);
        self.rect(vec3(0., -0.95, 0.151), 3.39, 0.008, 0x427592, 0x427592);
        for x in [-1.59, 1.59] {
            self.rod(desk(x, -0.14), vec3(x, -1.45, -0.14), 0.057, LINE);
        }
        self.rod(
            desk(RULER, -0.13),
            vec3(RULER, PIVOT.y, -0.13),
            0.042,
            0x648394,
        );
        self.rod(
            vec3(RULER, PIVOT.y, -0.13),
            PIVOT - Vec3::Z * 0.13,
            0.032,
            0x9eb9cb,
        );
        self.rod(
            PIVOT - Vec3::Z * 0.17,
            PIVOT + Vec3::Z * 0.018,
            0.057,
            0x436375,
        );
        self.rod(
            PIVOT + Vec3::Z * 0.018,
            PIVOT + Vec3::Z * 0.037,
            0.029,
            AMBER,
        );
        let z = Vec3::Z;
        self.rect(vec3(RULER, 0.01, -0.084), 0.086, 1.1, 0x243d50, 0x304b60);
        for i in 0..=20 {
            let major = matches!(i, 5 | 10 | 20);
            let p = vec3(RULER + 0.015, PIVOT.y - i as f32 * 0.05, -0.075);
            self.rect(
                p,
                if major { 0.061 } else { 0.028 },
                if major { 0.009 } else { 0.004 },
                MUTED,
                MUTED,
            );
            if major {
                self.text(
                    vec3(RULER - 0.15, p.y, 0.),
                    0.048,
                    0.116,
                    WHITE,
                    &format!("{:.2}", i as f32 * 0.05),
                );
            }
        }
        let p = knob(s.b.params);
        let c = if selected(s, Length) {
            WHITE
        } else if s.ready {
            AMBER
        } else {
            MUTED
        };
        self.plate(p, 0.136, 0.105, 0.021, c);
        for i in -1..=1 {
            self.rect(
                p + vec3(0., i as f32 * 0.019, 0.002),
                0.068,
                0.008,
                INK,
                INK,
            );
        }
        let mut previous = PIVOT - Vec3::Y * 0.18 - z * 0.066;
        for i in -60..=60 {
            let dir = vec3(
                (i as f32).to_radians().sin(),
                -(i as f32).to_radians().cos(),
                0.,
            );
            let p = PIVOT + dir * 0.18 - z * 0.066;
            if i > -60 {
                self.stroke(previous, p, 0.005, LINE);
            }
            if i % 5 == 0 {
                let c = if matches!(i, -60 | -5 | 5 | 60) {
                    AMBER
                } else {
                    MUTED
                };
                self.stroke(
                    p,
                    p + dir * if i % 15 == 0 { 0.035 } else { 0.016 },
                    0.004,
                    c,
                );
            }
            if i == 60 || i == -60 {
                let label = p + dir * 0.101 + vec3(0., 0.105, 0.12);
                self.plate(label, 0.145, 0.067, 0.011, INK);
                self.text(
                    label + Vec3::Z * 0.003,
                    0.046,
                    0.13,
                    WHITE,
                    &format!("{i}°"),
                );
            }
            previous = p;
        }
        self.stroke(
            PIVOT - z * 0.06,
            pendulum(s.b.params.length_m, 0.) - z * 0.06,
            0.004,
            LINE,
        );
        let gate = gate(s);
        let gate_color = if selected(s, Gate) {
            WHITE
        } else if s.b.gate {
            AQUA
        } else {
            MUTED
        };
        let tip = pendulum(s.b.params.length_m, 0.);
        self.rod(desk(tip.x, -0.115), gate - z * 0.115, 0.015, LINE);
        self.rod(gate - z * 0.115, gate, 0.018, LINE);
        for side in [-1., 1.] {
            let dx = vec3(side * 0.089, 0., -0.023);
            self.rod(gate + dx, tip + dx, 0.008, LINE);
            self.rod(
                tip + dx - Vec3::Y * 0.011,
                tip + dx + Vec3::Y * 0.011,
                0.012,
                gate_color,
            );
        }
        self.plate(gate, 0.248, 0.087, 0.019, gate_color);
        self.text(
            gate + z * 0.003,
            0.052,
            0.226,
            INK,
            if s.b.gate { "计时中" } else { "计时门" },
        );
    }

    fn motion(&mut self, s: &Scene) {
        let b = s.b;
        if let Some(a) = s.a
            && a.now.tick == b.now.tick
        {
            let p = pendulum(a.params.length_m, a.now.theta) - Vec3::Z * 0.045;
            let start = PIVOT - Vec3::Z * 0.045;
            for i in (0..20).step_by(2) {
                self.stroke(
                    start.lerp(p, i as f32 / 20.),
                    start.lerp(p, (i + 1) as f32 / 20.),
                    0.008,
                    A_COLOR,
                );
            }
            self.ring(p, 0.073, 0.012, A_COLOR);
            self.text(
                p - Vec3::X * 0.154 + Vec3::Y * 0.055,
                0.053,
                0.065,
                A_COLOR,
                "A",
            );
        }
        if s.trail && !s.ready {
            let at = |j| {
                pendulum(
                    b.params.length_m,
                    b.params.angle_rad + (b.now.theta - b.params.angle_rad) * j as f64 / 48.,
                ) - Vec3::Z * 0.058
            };
            for j in 0..48 {
                self.translucent([PIVOT - Vec3::Z * 0.058, at(j), at(j + 1)], AQUA);
            }
        }
        if s.trail {
            // 1/60 s spacing, limited to already recorded ticks.
            let end = b.now.tick as usize;
            let mut previous = None;
            for i in (end.saturating_sub(120)..=end).step_by(4) {
                if let Some(state) = b.history.get(i) {
                    let p = pendulum(b.params.length_m, state.theta) - Vec3::Z * 0.023;
                    let gain = 1. - (end - i) as f32 / 160.;
                    if (end - i).is_multiple_of(24) && end != i {
                        self.ring(p, 0.053, 0.004, shade(AQUA, gain * 0.64));
                    }
                    if let Some(q) = previous {
                        self.stroke(q, p, 0.013, shade(AQUA, gain));
                    }
                    previous = Some(p);
                }
            }
        }
        let p = pendulum(b.params.length_m, b.now.theta);
        self.rod(PIVOT, p, 0.006, WHITE);
        self.sphere(p, 0.054, if s.held == Some(Ball) { AMBER } else { AQUA });
        if selected(s, Ball) || s.ready {
            self.ring(
                p,
                0.066,
                if selected(s, Ball) { 0.009 } else { 0.004 },
                if selected(s, Ball) { WHITE } else { AQUA },
            );
        }
        if s.theory
            && !s.ready
            && b.prediction.is_finite()
            && !s.board.is_some_and(|b| b.hide_gravity)
        {
            let phase = std::f64::consts::TAU * seconds(b) / b.prediction;
            let model =
                pendulum(b.params.length_m, b.params.angle_rad * phase.cos()) + Vec3::Z * 0.058;
            self.ring(model, 0.063, 0.006, AMBER);
            self.text(
                vec3(-0.88, 0.61, 0.02),
                0.047,
                0.60,
                AMBER,
                "空环 · 小角预测",
            );
        }
        let speed = (b.params.length_m * b.now.omega).abs() as f32;
        if speed > 0.02 {
            let dir = vec3(b.now.theta.cos() as f32, b.now.theta.sin() as f32, 0.)
                * b.now.omega.signum() as f32;
            let a = p + dir * 0.074 + Vec3::Z * 0.041;
            let tip = a + dir * (0.036 + 0.046 * speed);
            let w = dir.cross(Vec3::Z) * 0.024;
            self.stroke(a, tip, 0.009, AQUA);
            self.triangle(
                [
                    tip + dir * 0.004,
                    tip - dir * 0.035 + w,
                    tip - dir * 0.035 - w,
                ],
                AQUA,
            );
        }
        if b.events
            .iter()
            .any(|e| b.now.tick >= e.tick && b.now.tick - e.tick < 38)
        {
            self.ring(pendulum(b.params.length_m, 0.), 0.067, 0.008, WHITE);
        }
    }
}

fn seconds(track: Track) -> f64 {
    track.now.tick as f64 / HZ as f64
}
fn period(track: Track) -> String {
    track
        .period
        .map_or_else(|| "待测".to_owned(), |t| format!("{t:.4} s"))
}
fn selection(s: &Scene) -> Option<usize> {
    s.selected[1].or(s.selected[0])
}
impl Mesh {
    fn plot(&mut self, s: &Scene, t: Track, y_scale: f32, other: bool) {
        let (start, end) = window(s);
        let begin = (start * HZ as f64).round() as usize;
        let n = t
            .history
            .len()
            .min((end * HZ as f64).round() as usize + 1)
            .min(s.b.history.len());
        if n < begin + 2 {
            return;
        }
        let stride = (n - begin).div_ceil(900);
        let point = |index: usize| {
            let frame = t.history[index];
            vec3(
                graph_x(s, frame.tick as f64 / HZ as f64),
                GRAPH + frame.theta as f32 * y_scale,
                if other { 0.005 } else { 0.008 },
            )
        };
        let mut p = point(begin);
        for i in (begin + 1..n + stride - 1).step_by(stride) {
            let q = point(i.min(n - 1));
            if !other || (i / stride) % 7 < 5 {
                self.stroke(
                    p,
                    q,
                    if other { 0.006 } else { 0.007 },
                    if other { A_COLOR } else { AQUA },
                );
            }
            p = q;
        }
    }
    fn chart(&mut self, s: &Scene) {
        let b = s.b;
        let now = seconds(b);
        let left = PANEL - WIDTH / 2.;
        self.plate(vec3(PANEL, 0.135, -0.074), 1.32, 1.46, 0.062, LINE);
        self.plate(vec3(PANEL, 0.135, -0.066), 1.30, 1.44, 0.055, INK);
        let state = if s.reviewing {
            "同步回看"
        } else if s.ready {
            "待释放"
        } else if s.paused {
            "暂停"
        } else if s.slow {
            "慢放 0.25×"
        } else {
            "运动"
        };
        self.text(
            vec3(0.689, 0.767, 0.),
            0.067,
            0.53,
            WHITE,
            if s.example {
                "本地示例回放"
            } else {
                "单摆  /  模拟测量"
            },
        );
        self.plate(
            vec3(1.401, 0.767, -0.016),
            0.364,
            0.108,
            0.024,
            if s.paused { 0x504029 } else { 0x114643 },
        );
        self.text(
            vec3(1.401, 0.767, 0.),
            0.052,
            0.321,
            if s.paused { AMBER } else { AQUA },
            state,
        );
        let direction = if b.now.omega.abs() < 1e-4 {
            "静止"
        } else if (b.params.length_m * b.now.omega).abs() < 0.02 {
            "近静止"
        } else if b.now.omega > 0. {
            "向右"
        } else {
            "向左"
        };
        let theta = b.now.theta.to_degrees();
        let angle = if theta.abs() < 0.05 {
            "0.0".to_owned()
        } else {
            format!("{theta:+.1}")
        };
        self.text(
            vec3(0.722, 0.63, 0.),
            0.070,
            0.556,
            AQUA,
            &format!("B   {angle}°   {direction}"),
        );
        self.text(
            vec3(1.338, 0.63, 0.),
            0.064,
            0.486,
            WHITE,
            &format!("{now:.3} s"),
        );
        self.plate(vec3(PANEL, GRAPH, -0.045), 1.20, 0.426, 0.019, 0x112739);
        let amplitude =
            s.a.map_or(0., |a| a.params.angle_rad.abs())
                .max(b.params.angle_rad.abs())
                .max(5f64.to_radians());
        let limit = amplitude.to_degrees();
        self.text(
            vec3(0.688, 0.524, 0.),
            0.045,
            0.523,
            MUTED,
            &format!("摆角  ±{limit:.1}°"),
        );
        let (start, end) = window(s);
        let domain = if s.ready {
            "点过门标记  /  拖曲线".to_owned()
        } else {
            format!("拖动回看  {start:.1} – {end:.1} s")
        };
        self.text(vec3(1.301, 0.524, 0.), 0.045, 0.533, MUTED, &domain);
        for i in 0..=8 {
            self.rect(
                vec3(left + WIDTH * i as f32 / 8., GRAPH, -0.019),
                0.002,
                0.301,
                0x233b4a,
                0x233b4a,
            );
        }
        for i in -1..=1 {
            let c = if i == 0 { 0x527287 } else { LINE };
            self.rect(
                vec3(PANEL, GRAPH + i as f32 * 0.14, -0.019),
                WIDTH,
                0.003,
                c,
                c,
            );
        }
        let scale = 0.14 / amplitude as f32;
        if let Some(a) = s.a {
            self.plot(s, a, scale, true);
        }
        self.plot(s, b, scale, false);
        let x = graph_x(s, now);
        let cursor = if matches!(s.held.or(s.hover), Some(Seek(_))) {
            AMBER
        } else {
            WHITE
        };
        self.rect(vec3(x, GRAPH, 0.012), 0.004, 0.32, cursor, cursor);
        self.rect(
            vec3(x, GRAPH + b.now.theta as f32 * scale, 0.014),
            0.022,
            0.022,
            cursor,
            cursor,
        );
        self.rect(vec3(PANEL, GRAPH - 0.18, 0.013), WIDTH, 0.008, LINE, LINE);
        let rail = center(s, Seek(now)).x;
        self.rect(
            vec3(rail, GRAPH - 0.18, 0.014),
            0.023,
            0.026,
            cursor,
            cursor,
        );
        let events = b
            .events
            .iter()
            .enumerate()
            .filter(|(_, e)| (start..=end).contains(&e.time_s));
        let spacing = WIDTH / (events.clone().count().max(1) as f32);
        let size = (spacing * 0.6).clamp(0.012, 0.026);
        for (i, e) in events {
            let p = center(s, Mark(i));
            let c = if s.selected.contains(&Some(i)) {
                AMBER
            } else {
                AQUA
            };
            self.rect(p, size, size, c, c);
            if !e.negative {
                self.rect(p + Vec3::Z * 0.002, size * 0.52, size * 0.52, INK, INK);
            }
            if s.selected.contains(&Some(i)) || selected(s, Mark(i)) {
                self.ring(
                    p + Vec3::Z * 0.006,
                    0.027,
                    0.006,
                    if selected(s, Mark(i)) { WHITE } else { AMBER },
                );
            }
        }
        let counts = b
            .events
            .iter()
            .filter(|e| e.negative && e.tick <= b.now.tick)
            .count();
        let n = counts.saturating_sub(1).min(10);
        let label = if b.gate {
            format!("实心向左  /  空心向右    到此 {n} / 10 周期")
        } else {
            "释放后点计时门，测十次完整往返".to_owned()
        };
        self.text(vec3(PANEL, -0.011, 0.), 0.053, 1.16, MUTED, &label);
        self.text(vec3(0.68, -0.122, 0.), 0.057, 0.53, AQUA, "全程十周期均值");
        self.text(vec3(1.303, -0.122, 0.), 0.083, 0.574, WHITE, &period(b));
        let display_g = |g: f64| {
            if s.board.is_some_and(|b| b.hide_gravity) {
                "?".into()
            } else {
                g.to_string()
            }
        };
        if s.theory && b.prediction.is_finite() && !s.board.is_some_and(|b| b.hide_gravity) {
            self.text(vec3(0.615, -0.22, 0.), 0.054, 0.34, AMBER, "小角预测");
            let result = if let Some(t) = b.period {
                format!("{:.4} s   差 {:+.4} s", b.prediction, t - b.prediction)
            } else {
                format!("{:.4} s", b.prediction)
            };
            self.text(vec3(1.197, -0.22, 0.), 0.056, 0.78, AMBER, &result);
        } else {
            let g = display_g(b.params.gravity_m_s2);
            self.text(
                vec3(PANEL, -0.22, 0.),
                0.049,
                1.15,
                MUTED,
                &format!("B    L = {:.2} m     g = {g} m/s²", b.params.length_m),
            );
        }
        if s.ready {
            self.text(
                vec3(PANEL, -0.326, 0.),
                0.051,
                1.147,
                WHITE,
                "摆长变为四倍，周期几倍？可跳过",
            );
            for n in [1, 2, 4] {
                self.button(s, Guess(n), &format!("{n} 倍"), s.guess == Some(n), 0.226);
            }
        } else {
            let last = selection(s)
                .and_then(|i| b.events.get(i))
                .or_else(|| b.events.iter().rfind(|e| e.tick <= b.now.tick));
            let event = last.map_or_else(
                || "拖动曲线，同步回看球位".to_string(),
                |e| {
                    format!(
                        "过门  #{}      {}     {:.4} s",
                        e.sample_id,
                        if e.negative { "向左" } else { "向右" },
                        e.time_s
                    )
                },
            );
            self.text(
                vec3(PANEL, -0.33, 0.),
                0.052,
                1.16,
                if selection(s).is_some() { AMBER } else { MUTED },
                &event,
            );
            let label = if let Some(a) = s.a {
                let changes = [
                    a.params.length_m != b.params.length_m,
                    a.params.gravity_m_s2 != b.params.gravity_m_s2,
                    (a.params.angle_rad - b.params.angle_rad).abs() > 1e-6,
                ];
                if changes.into_iter().filter(|different| *different).count() > 1 {
                    self.text(
                        vec3(PANEL, -0.54, 0.),
                        0.045,
                        1.16,
                        AMBER,
                        "多项条件变化，不能单独归因",
                    );
                }
                if a.now.tick < b.now.tick {
                    "A  超出记录范围".to_owned()
                } else {
                    format!(
                        "A    {:.2} m   {:.1}°   g={} m/s²   T  {}",
                        a.params.length_m,
                        a.params.angle_rad.to_degrees(),
                        display_g(a.params.gravity_m_s2),
                        period(a)
                    )
                }
            } else if let Some(guess) = s.guess {
                format!("我的预测      摆长 ×4    周期 ×{guess}")
            } else {
                "保留 A，复位后再做 B".to_owned()
            };
            self.text(
                vec3(PANEL, -0.46, 0.),
                0.053,
                1.162,
                if s.a.is_some() { A_COLOR } else { MUTED },
                &label,
            );
        }
    }
    fn button(&mut self, s: &Scene, t: Target, label: &str, active: bool, w: f32) {
        let p = center(s, t);
        let hover = selected(s, t);
        let (bg, fg) = if hover {
            (WHITE, INK)
        } else if active {
            (AQUA, INK)
        } else if t == Exit {
            (0x58313b, 0xffd2ca)
        } else {
            (0x2b4458, WHITE)
        };
        self.plate(p, w, 0.122, 0.021, bg);
        self.text(p + Vec3::Z * 0.003, 0.058, w - 0.032, fg, label);
        if hover || active {
            self.rect(p + vec3(0., -0.049, 0.003), 0.095, 0.008, INK, INK);
        }
    }
    fn labels(&mut self, s: &Scene) {
        let p = s.b.params;
        self.plate(vec3(-0.653, 0.773, -0.072), 1.976, 0.197, 0.034, 0x152d3c);
        self.text(
            vec3(-1.31, 0.773, -0.016),
            0.069,
            0.557,
            if s.ready { AMBER } else { WHITE },
            &format!("摆长  {:.2} m", p.length_m),
        );
        self.text(
            vec3(-0.692, 0.773, -0.016),
            0.055,
            0.528,
            WHITE,
            &if s.board.is_some_and(|b| b.hide_gravity) {
                "g  ? m/s²".into()
            } else {
                format!("g  {} m/s²", p.gravity_m_s2)
            },
        );
        self.text(
            vec3(-0.035, 0.773, -0.016),
            0.053,
            0.595,
            CYAN,
            &format!("台面  {:.2}×", s.scale),
        );
        let mut hint = if s.ready {
            "按住扳机拖球，松开释放  /  拖左侧调节扣选摆长"
        } else {
            "摇杆调高度和距离  /  按住 A 或 X 再上下调比例"
        };
        if s.held == Some(Length) || s.held == Some(Ball) {
            hint = "摇杆左右微调  /  松开确认  /  B 或 Y 取消";
        } else if let Some(t) = s.hover {
            hint = match t {
                Ball => "按住扳机沿圆弧拖动，松开从静止释放",
                Length => "拖动调节扣，吸附到 0.25、0.50 或 1.00 m",
                Gate => "计时门  /  只记录开门后的过零",
                Mark(_) => "点两个同向标记，查看时间差",
                Seek(_) => "按住扳机拖动时间，继续时回到最新时刻",
                _ => hint,
            };
        }
        self.text(
            vec3(-0.649, 0.959, 0.),
            0.062,
            1.976,
            if s.message.is_empty() { WHITE } else { AMBER },
            if s.message.is_empty() {
                hint
            } else {
                s.message
            },
        );
        self.text(
            vec3(PANEL, 0.959, 0.),
            0.050,
            1.30,
            MUTED,
            if s.left {
                "左手  /  扳机远指  ·  握把近抓  ·  Y 取消"
            } else {
                "右手  /  扳机远指  ·  握把近抓  ·  B 取消"
            },
        );

        self.button(s, Delete, "删除", false, COL - 0.024);
        for t in BUTTONS {
            let (label, on) = match t {
                Gravity => ("切换重力", false),
                Gate => {
                    if s.b.gate {
                        ("门已开", true)
                    } else {
                        ("开门计时", false)
                    }
                }
                Pause => {
                    if s.paused {
                        ("继续", true)
                    } else {
                        ("暂停", false)
                    }
                }
                Step => ("单步", false),
                Slow => ("慢放", s.slow),
                Keep => ("保留 A", s.a.is_some()),
                Reset => ("复位", false),
                Recenter => ("重定位", false),
                Trail => ("轨迹", s.trail),
                Theory => ("小角预测", s.theory),
                Export => ("保存导出", false),
                Restore => ("恢复记录", false),
                Example => {
                    if s.example {
                        ("退出示例", true)
                    } else {
                        ("示例回放", false)
                    }
                }
                Exit => ("退出应用", false),
                _ => unreachable!(),
            };
            self.button(s, t, label, on, COL - 0.024);
        }
    }
    // Procedural, world-locked backing. Texels are vertex samples so low
    // resolution changes neither the glyph atlas nor the instrument geometry.
    fn backing(&mut self, detail: u8) {
        let warm = detail & 4 != 0;
        let n = match detail >> 4 {
            0 => 1,
            1 => 8,
            _ => 24,
        };
        let point = |i: i32, j: i32| {
            let u = i as f32 / n as f32;
            let v = j as f32 / n as f32;
            let edge = (u - 0.5).hypot(v - 0.5);
            let grain = (u * 47. + 1.3 * (v * 11.).sin()).cos();
            let tone = if n == 1 {
                1.
            } else {
                1.16 - edge * 0.67 + 0.10 * grain
            };
            (
                vec3(3.78 * u - 1.89, 2.96 * v - 1.48, -0.98),
                shade(if warm { 0x291f25 } else { 0x102639 }, tone),
            )
        };
        for i in 0..n {
            for j in 0..n {
                let (a, ca) = point(i, j);
                let (b, cb) = point(i + 1, j);
                let (c, cc) = point(i + 1, j + 1);
                let (d, cd) = point(i, j + 1);
                self.quad([a, b, c, d], [ca, cb, cc, cd]);
            }
        }
    }
    pub(crate) fn build(&mut self, s: &Scene) {
        if let Some(board) = s.board {
            if board.detail & 8 != 0 {
                self.backing(board.detail);
            }
            for &(vertices, color) in &board.faces {
                self.triangle(vertices, color);
            }
            for &(p, radius, color) in &board.solids {
                if radius < 0.022 && board.solids.len() > 12 {
                    for i in 0..6 {
                        let ring = |j| {
                            let (s, c) = (j as f32 * PI / 3.).sin_cos();
                            p + vec3(s, 0., c) * radius
                        };
                        for sign in [-1., 1.] {
                            self.triangle(
                                [ring(i), ring(i + 1), p + Vec3::Y * radius * sign],
                                shade(color, 0.84 + 0.16 * sign),
                            );
                        }
                    }
                } else {
                    self.sphere(p, radius, color);
                }
            }
            for &(a, b, c) in &board.lines {
                let normal = (b - a)
                    .normalize_or_zero()
                    .any_orthogonal_vector()
                    .normalize_or_zero()
                    * 0.004;
                self.quad([a - normal, b - normal, b + normal, a + normal], [c; 4]);
                let normal = (b - a).normalize_or_zero().cross(normal);
                self.quad([a - normal, b - normal, b + normal, a + normal], [c; 4]);
            }
            for &(p, r, c) in &board.beads {
                let level = board.detail & 3;
                if level == 2 {
                    // A tetrahedron is sufficient for sub-pixel field samples.
                    let a = [
                        vec3(1., 1., 1.),
                        vec3(-1., -1., 1.),
                        vec3(-1., 1., -1.),
                        vec3(1., -1., -1.),
                    ]
                    .map(|d| p + d * (r / 3f32.sqrt()));
                    for [i, j, k] in [[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2]] {
                        self.triangle([a[i], a[j], a[k]], shade(c, 0.8 + 0.09 * j as f32));
                    }
                    continue;
                }
                // Faceted octahedra keep dense fields and paired traces bounded.
                for i in 0..4 {
                    let a = [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z, Vec3::X];
                    for sign in [-1., 1.] {
                        if level == 1 && board.beads.len() <= 500 {
                            // Subdivide each face on the sphere, retaining its
                            // centre and radius exactly. Bound dense cloud cost.
                            let [x, y, z] = [a[i], a[i + 1], sign * Vec3::Y];
                            let [xy, yz, zx] = [x + y, y + z, z + x].map(Vec3::normalize);
                            for tri in [[x, xy, zx], [xy, y, yz], [zx, yz, z], [xy, yz, zx]] {
                                let normal = (tri[0] + tri[1] + tri[2]).normalize();
                                let light = 0.82 + 0.29 * normal.dot(vec3(-0.48, 0.69, 0.54));
                                self.triangle(tri.map(|v| p + r * v), shade(c, light));
                            }
                            continue;
                        }
                        self.triangle(
                            [p + r * a[i], p + r * a[i + 1], p + sign * r * Vec3::Y],
                            shade(c, 0.69 + 0.16 * sign + 0.08 * i as f32),
                        );
                    }
                }
            }
            for b in &board.tiles {
                let hover = b.action.is_some_and(|k| s.hover == Some(PanelAction(k)));
                let mut at = b.at;
                if b.action.is_some() {
                    if b.text.is_empty() {
                        self.ring(
                            at,
                            if hover { 0.062 } else { 0.045 },
                            0.008,
                            if hover { WHITE } else { b.color },
                        );
                        continue;
                    }
                    self.plate(
                        at,
                        b.width,
                        b.height,
                        0.018,
                        if hover {
                            b.color
                        } else if board.detail & 4 != 0 {
                            0x51303b
                        } else {
                            0x19364b
                        },
                    );
                    at.z += 0.004;
                }
                self.text(
                    at,
                    (b.height * 0.52).min(0.078),
                    b.width - 0.02,
                    if hover { INK } else { b.color },
                    &b.text,
                );
            }
        }
        if !s.board.is_some_and(|b| b.replace) {
            self.stand(s);
            self.motion(s);
            self.chart(s);
            self.labels(s);
        }
        if let Some((a, b)) = s.ray
            && a != b
        {
            self.rod(
                a,
                b,
                0.0013,
                if s.held.is_some() { AMBER } else { 0x79a8bc },
            );
            self.ring(
                b + Vec3::Z * 0.014,
                0.019,
                0.006,
                if s.hover.is_some() { AMBER } else { WHITE },
            );
        }
    }
}
