//! Hands-on mechanics. Meter data, controls and apparatus share the gallery cursor.
use super::{rig::*, *};
use glam::Quat;
use model::lab::mec::{LENGTH, RADIUS, Rolling};
use std::f32::consts::TAU;

const RED: u32 = 0xff7767;

impl Rig<'_> {
    /// A physical instrument switch or an event mark. Use the actual pick
    /// plane in both eyes, just as for continuously adjustable handles.
    pub(super) fn socket(&mut self, p: Vec3, action: Panel, color: u32) {
        self.b.tiles.push(Tile {
            at: self.map(p),
            width: 0.125,
            height: 0.125,
            text: String::new(),
            action: Some(action),
            color,
        });
    }
}

impl Gallery {
    pub(super) fn moment(&self) -> u64 {
        self.cursor.unwrap_or(self.runs[&self.index].tick)
    }
    pub(super) fn reference_at_cursor(&self) -> Option<Frame> {
        self.comparisons
            .get(&self.index)
            .filter(|a| a.tick >= self.moment())
            .and_then(|a| a.frame(self.moment()).ok())
    }
}

pub(super) fn draw(g: &Gallery, b: &mut Board) -> bool {
    let mut rig = Rig::new(b, g.spin);
    match g.index {
        1 => projectile(g, &mut rig),
        2 => ramp(g, &mut rig),
        3 => collision(g, &mut rig),
        4 => rotor(g, &mut rig),
        5 => satellite(g, &mut rig),
        6 => double(g, &mut rig),
        7 => attractor(g, &mut rig),
        _ => return false,
    }
    true
}

// Equal-height, parallel tracks. The small common rotation tips the complete
// frame (including supports and the local vertical) towards the seated reader.
const SCALE: f32 = 0.47;
const R: f32 = RADIUS as f32 * SCALE;
struct Rail {
    axis: Vec3,
    down: Vec3,
    up: Vec3,
    middle: Vec3,
    vertical: Vec3,
}
impl Rail {
    fn new(j: usize, tilt: f32) -> Self {
        let pose = Quat::from_rotation_x(0.20) * Quat::from_rotation_y(-0.74);
        let slope = pose * Quat::from_rotation_x(tilt);
        let axis = pose * X;
        Self {
            axis,
            down: slope * Z,
            up: slope * Y,
            middle: axis * ((j as f32 - 1.) * 0.60) + Y * 0.097,
            vertical: pose * Y,
        }
    }
    fn at(&self, s: f64) -> Vec3 {
        self.middle + self.down * ((s - LENGTH / 2.) as f32 * SCALE)
    }
    fn marker(&self, w: Rolling) -> Vec3 {
        let (s, c) = (w.angle as f32).sin_cos();
        // Paint the ball's fiducial on the leading meridian, so its final
        // position stays visible above the near photogate. This initial offset
        // is constant. Every mark advances only by the encoder displacement.
        if w.core == 0 {
            self.down * c - self.up * s
        } else {
            self.up * c + self.down * s
        }
    }
    fn center(&self, w: Rolling) -> Vec3 {
        self.at(w.distance) + self.up * R
    }
    fn body(&self, r: &mut Rig, w: Rolling, color: u32) {
        let q = self.center(w);
        let axis = self.axis;
        let mark = self.marker(w);
        if w.core == 0 {
            r.ball(q, R, color);
            // A painted half-meridian carries the equatorial encoder mark.
            let pt = |i: f32| q + (axis * i.sin() + mark * i.cos()) * (R + 0.001);
            for j in -8..8 {
                r.line(
                    pt(j as f32 * TAU / 32.),
                    pt((j + 1) as f32 * TAU / 32.),
                    INK,
                );
            }
            r.ball(q + mark * R, 0.011, WHITE);
        } else {
            let half = if w.core == 1 { 0.052 } else { 0.036 };
            let bore = if w.core == 1 { 0. } else { R * 0.78 };
            r.tube(q - axis * half, q + axis * half, R, bore, color);
            for sign in [-1., 1.] {
                let cap = q + axis * (sign * (half + 0.001));
                r.tube(cap, cap + axis * sign * 0.003, R * 0.97, R * 0.88, WHITE);
                if bore == 0. {
                    r.rod(cap, cap + axis * sign * 0.004, 0.018, SLATE);
                    r.rod(cap, cap + mark * R, 0.006, INK);
                }
                r.ball(cap + mark * (R * 0.9), 0.011, WHITE);
            }
            r.rod(
                q - axis * half + mark * R,
                q + axis * half + mark * R,
                0.006,
                INK,
            );
        }
    }
    fn track(&self, r: &mut Rig, w: Rolling, color: u32) {
        let (a, d, n) = (self.axis, self.down, self.up);
        let start = self.at(0.);
        let gate = self.at(LENGTH);
        r.oriented(
            self.middle - n * 0.019,
            d * 0.535,
            n * 0.019,
            a * 0.143,
            STEEL,
        );
        r.oriented(
            self.middle - n * 0.001,
            d * 0.535,
            n * 0.0015,
            a * 0.095,
            SLATE,
        );
        for side in [-1., 1.] {
            let edge = a * 0.128 * side;
            r.rod(
                start + edge - d * 0.056,
                gate + edge + d * 0.056,
                0.008,
                color,
            );
            for step in [0., LENGTH] {
                let p = self.at(step) + edge - n * 0.04;
                let foot = p - self.vertical * (0.403 + (p - self.middle).dot(self.vertical));
                r.rod(foot, p, 0.013, STEEL);
                r.rod(foot, foot + self.vertical * 0.035, 0.028, SLATE);
            }
            let sensor = gate + edge;
            r.oriented(sensor + n * 0.057, a * 0.014, d * 0.018, n * 0.057, INK);
            r.oriented(
                sensor + n * R,
                a * 0.017,
                d * 0.022,
                n * 0.014,
                if w.arrival.is_some() { MINT } else { PINK },
            );
        }
        for k in 0..=20 {
            let p = self.at(k as f64 / 10.) + n * 0.005;
            let tick = if k % 5 == 0 { 0.052 } else { 0.022 };
            r.line(p + a * 0.125, p + a * (0.125 - tick), WHITE);
        }
        r.line(start - a * 0.11, start + a * 0.11, color);
        r.line(
            gate - a * 0.11,
            gate + a * 0.11,
            if w.arrival.is_some() { MINT } else { WHITE },
        );
        self.body(r, w, color);
        let contact = self.at(w.distance);
        r.rod(contact - a * 0.083, contact + a * 0.106, 0.005, RED);
        r.ball(contact + a * 0.106 + n * 0.007, 0.011, RED);
        let p = contact + a * 0.094 + n * 0.007;
        r.arrow(p, p + d * (w.speed as f32 * 0.034), 0.005, MINT);
        r.arrow(p, p - d * ((w.omega * RADIUS) as f32 * 0.034), 0.005, GOLD);
    }
}

fn ramp(g: &Gallery, r: &mut Rig) {
    let frame = &g.frame;
    let wheels = frame.rolling.unwrap();
    let recipe = &g.runs[&2];
    let tilt = recipe.params[0] as f32;
    let old = g
        .comparisons
        .get(&2)
        .filter(|a| a.tick >= g.cursor.unwrap_or(recipe.tick))
        .and_then(|a| a.frame(g.cursor.unwrap_or(recipe.tick)).ok())
        .and_then(|a| a.rolling);
    let colors = if g.palette {
        [BLUE, 0xffff77, 0xc0aaff]
    } else {
        [BLUE, MINT, GOLD]
    };
    for (j, w) in wheels.into_iter().enumerate() {
        let rail = Rail::new(j, tilt);
        let color = colors[w.core];
        rail.track(r, w, color);
        if let Some(a) = old {
            // Short contrasting flag on the rail, normalized by travel even
            // when A used a different angle. It does not roll on B's surface.
            let p = rail.at(a[j].distance) - rail.axis * 0.14;
            r.rod(p, p + rail.up * 0.045, 0.005, WHITE);
            r.label(p + rail.up * 0.083, 0.1, "A", WHITE);
        }
        if j == 0 {
            let mount = rail.at(0.) - rail.axis * 0.195;
            r.rod(rail.at(0.) - rail.up * 0.02, mount, 0.012, STEEL);
            r.ball(mount, 0.04, GOLD);
            r.handle(mount + Z * 0.05, 0, GOLD);
        }
        let name = ["甲", "乙", "丙"][j];
        let pin = rail.at(1.25) - rail.axis * 0.18;
        r.rod(rail.at(1.25), pin, 0.007, STEEL);
        r.rod(pin, pin + rail.up * 0.064, 0.006, STEEL);
        let tag = pin + rail.up * 0.092;
        r.block(tag, vec3(0.088, 0.088, 0.012), INK);
        r.label(tag + Z * 0.013, 0.10, name, color);
        let body = ["球", "柱", "环"][w.core];
        let arrival = w
            .arrival
            .map_or_else(|| "待测".to_owned(), |v| format!("{v:.3} s"));
        let y = 0.15 - j as f32 * 0.19;
        r.rack(
            y,
            format!(
                "{name}{body} {arrival}  {:.2}m  {:.2}rad",
                w.distance, w.angle
            ),
            color,
        );
        // Flat instrument rack independent of table rotation. Mass-section
        // area is a teaching diagram, not a second moving wheel.
        let mut rack = Rig::new(r.b, 0.);
        let x = 1.39 + j as f32 * 0.35;
        let center = vec3(x, 0.29, 0.11);
        let radius = 0.068;
        let bore = if w.core == 2 { radius * 0.76 } else { 0. };
        rack.tube(center - Z * 0.075, center, radius, bore, color);
        if w.core == 0 {
            for k in 1..=4 {
                let edge = k as f32 * 0.013;
                rack.tube(center, center + Z * 0.003, edge, edge - 0.003, WHITE);
            }
        }
        if j == 0 {
            rack.handle(center + Z * 0.012, 1, WHITE);
        }
        rack.label(center + X * 0.13, 0.12, name, color);
        let left = vec3(1.17, (y - 0.16) / 0.88, 0.08);
        let joule = 0.068;
        rack.block(left + X * 0.51, vec3(1.02, 0.038, 0.015), SLATE);
        let len = w.translation as f32 * joule;
        let rot = w.rotation as f32 * joule;
        if len > 0. {
            rack.block(
                left + X * (len * 0.5) + Z * 0.015,
                vec3(len, 0.034, 0.01),
                MINT,
            );
            rack.block(
                left + X * (len + rot * 0.5) + Z * 0.015,
                vec3(rot, 0.034, 0.01),
                GOLD,
            );
            rack.line(
                left + X * len + Z * 0.023 - Y * 0.025,
                left + X * len + Z * 0.023 + Y * 0.025,
                WHITE,
            );
        }
    }
    r.rack(
        0.414,
        if recipe.params[1] == 0. {
            "剖面 · 右拖甲换球环内芯"
        } else {
            "剖面 · 左拖甲还原球芯"
        },
        WHITE,
    );
    r.rack(-0.419, "能量 0–15 J   左平动 / 右转动", WHITE);
    tile(
        r.b,
        -0.49,
        0.681,
        1.76,
        format!(
            "甲接触 v−Rω  {:.3} m/s  ·  白点跟踪",
            wheels[0].contact_speed()
        ),
        None,
        WHITE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::lab::mec;

    #[test]
    fn rim_motion_in_uploaded_geometry_matches_the_encoder() {
        for tilt in [0.27, 0.52, 0.78] {
            for swap in [0., 1.] {
                let mut previous = [None::<(Vec3, Vec3)>; 3];
                for tick in (0..=660).step_by(5) {
                    let f = mec::solve(3, &[tilt, swap], tick as f64 / 300., 0);
                    let mut centers = vec![];
                    for (j, w) in f.rolling.unwrap().into_iter().enumerate() {
                        let rail = Rail::new(j, tilt as f32);
                        let mut b = Board::default();
                        let mut r = Rig::new(&mut b, 0.);
                        rail.body(&mut r, w, BLUE);
                        let q = r.map(rail.center(w));
                        assert!((q.distance(r.map(rail.at(w.distance))) - R * 0.88).abs() < 2e-7);
                        for u in &centers {
                            assert!(q.distance(*u) > 2. * R * 0.88);
                        }
                        centers.push(q);
                        let p = r.b.solids.last().unwrap().0;
                        let mark = (p - q).reject_from_normalized(rail.axis).normalize();
                        if let Some((before, v)) = previous[j] {
                            let delta_angle = v.cross(mark).dot(rail.axis).atan2(v.dot(mark));
                            let arc = R * 0.88 * delta_angle;
                            let travel = (q - before).dot(rail.down);
                            assert!((arc - travel).abs() < 0.000002);
                            if q == before {
                                assert_eq!(v, mark);
                            }
                        }
                        previous[j] = Some((q, mark));
                    }
                }
            }
        }
    }
}

fn projectile(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let run = &g.runs[&1];
    let [speed, h, drag, target] = std::array::from_fn(|j| run.params[j] as f32);
    let pose = Quat::from_rotation_x(0.32) * Quat::from_rotation_y(-0.49);
    let loc = |q| pose * point(q);
    let (x, y, z) = (pose * X, pose * Y, pose * Z);
    let start = loc(f.handles[1].0);
    let slider = loc(f.handles[0].0);
    let basket = loc(f.handles[2].0);
    let origin = pose * vec3(-0.72, -0.48, 0.);
    r.oriented(
        origin + x * 0.68 - y * 0.059 - z * 0.08,
        x * 0.87,
        y * 0.019,
        z * 0.36,
        STEEL,
    );
    for j in 0..=26 {
        let p = origin + x * j as f32 * 0.048 - y * 0.036 + z * 0.22;
        r.line(p, p - z * if j % 5 == 0 { 0.067 } else { 0.032 }, WHITE);
    }
    let mast = origin - x * 0.139;
    r.rod(mast - y * 0.04, mast + y * 1.04, 0.021, STEEL);
    let lock = mast + y * h * 0.5;
    r.oriented(lock, x * 0.053, y * 0.049, z * 0.05, GOLD);
    r.rod(lock, lock + Z * 0.19, 0.011, GOLD);
    r.handle(lock + Z * 0.22, 1, GOLD);
    r.rod(lock, start, 0.012, STEEL);
    let rail = Y * 0.161 - Z * 0.12;
    r.rod(lock, lock + rail, 0.012, STEEL);
    r.rod(lock + rail, start + rail, 0.012, STEEL);
    r.oriented(
        (start + slider) * 0.5 + rail,
        x * start.distance(slider) * 0.5,
        y * 0.013,
        z * 0.042,
        BLUE,
    );
    r.oriented(slider + rail, x * 0.027, y * 0.027, z * 0.06, GOLD);
    r.handle(slider + rail + Z * 0.082, 0, GOLD);
    r.tube(basket - y * 0.038, basket - y * 0.014, 0.082, 0.057, GOLD);
    r.rod(basket - y * 0.037, basket - y * 0.011, 0.056, INK);
    r.rod(basket - y * 0.03, basket + z * 0.18 - y * 0.03, 0.01, GOLD);
    r.handle(basket + z * 0.18, 3, GOLD);
    r.rack(-0.45, "金 · 水平投影    蓝 · 竖直投影", WHITE);
    let n = f.balls.len() - 2;
    let mut previous = None;
    // Orthogonal projections share sample times on the depth axis.
    for (j, pair) in f.balls[..n].chunks_exact(2).enumerate() {
        for &(p, _, c) in pair {
            let q = loc(p);
            r.tube(q - Z * 0.003, q + Z * 0.003, 0.016, 0.010, c);
        }
        let q = point(pair[0].0);
        let t = -0.035 * j as f32;
        let floor = pose * vec3(q.x, -0.511, t);
        let wall = pose * vec3(-0.72, q.y, t);
        r.ball(floor, 0.009, GOLD);
        r.ball(wall, 0.009, BLUE);

        r.line(loc(pair[0].0), floor, SLATE);
        r.line(loc(pair[0].0), wall, SLATE);
        if let Some((a, b)) = previous {
            r.line(a, floor, GOLD);
            r.line(b, wall, BLUE);
        }
        previous = Some((floor, wall));
    }
    for &(p, rad, c) in &f.balls[n..] {
        r.ball(loc(p), rad as f32, c);
    }
    for &(p, q, c) in f.lines.iter().rev().take(2) {
        r.arrow(loc(p), loc(q), 0.007, c);
    }
    r.label(
        vec3(0., 0.635, 0.),
        1.84,
        "拖金色轨端调速，拖接球盘预测落点",
        WHITE,
    );
    r.rack(
        0.09,
        format!("轨端  {speed:.1} m/s  ·  盘心  {target:.2} m"),
        GOLD,
    );
    r.rack(-0.04, "频闪 0.05 s  /  地面每格 0.1 m", WHITE);
    if let Some(t) = sample(f, "落地时刻") {
        let dx = sample(f, "水平位移").unwrap() - target as f64;
        r.rack(-0.18, format!("两球触地  {t:.4} s"), MINT);
        r.rack(
            -0.32,
            format!(
                "{}  偏差 {dx:+.3} m",
                if dx.abs() <= 0.12 { "命中" } else { "落空" }
            ),
            GOLD,
        );
    } else {
        r.rack(
            -0.18,
            if drag > 0. {
                "有阻力 · 请单独记录"
            } else {
                "无阻时翻倍初速，谁先落地？"
            },
            MINT,
        );
    }
}

fn collision(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&3].params;
    let face = Quat::from_rotation_x(-0.53);
    let (u, v, n) = (X, face * Y, face * Z);
    r.oriented(-n * 0.054, u * 0.85, v * 0.39, n * 0.022, SLATE);
    for j in -8..=8 {
        let o = X * (j as f32 * 0.1) - n * 0.027;
        r.line(o - v * 0.38, o + v * 0.38, STEEL);
    }
    let cm = face * point(f.handles[2].0);
    r.rod(cm, cm + n * 0.33, 0.009, WHITE);
    r.ball(cm + n * 0.33, 0.029, WHITE);
    r.handle(cm + n * 0.33 + Z * 0.04, 3, WHITE);
    let mut chain = vec3(-0.26, 0.545, 0.);
    for (j, &(p0, radius, c)) in f.balls.iter().take(2).enumerate() {
        let q = face * point(p0);
        r.rod(q - n * 0.032, q + n * 0.032, radius as f32, c);
        r.tube(
            q + n * 0.032,
            q + n * 0.039,
            radius as f32 * 0.81,
            radius as f32 * 0.65,
            WHITE,
        );
        r.handle(q + n * 0.06, j, c);
        r.label(
            q - v * 0.127 + Z * 0.065,
            0.11,
            if j == 0 { "甲" } else { "乙" },
            WHITE,
        );
        let momentum = face
            * (point(f.lines[j].1) - point(f.lines[j].0))
            * if j == 0 { 1. } else { p[1] as f32 };
        r.arrow(q + n * 0.043, q + n * 0.043 + momentum, 0.007, c);
        r.arrow(chain, chain + momentum, 0.008, c);
        chain += momentum;
    }
    let lever = vec3(0.71, -0.437, 0.12);
    r.dial(lever, 2, p[2] as f32 * TAU, GOLD);
    r.label(lever - X * 0.29, 0.31, "偏心距", GOLD);
    r.label(vec3(-0.62, 0.54, 0.), 0.56, "动量首尾相接", WHITE);
    r.rack(
        0.09,
        if p[3] > 0. {
            "质心系 · 总动量应为零"
        } else {
            "实验室系 · 拖白球换参考系"
        },
        WHITE,
    );
    r.rack(-0.04, "拖青盘调弹性，拖黄盘调质量", MINT);
    r.rack(
        -0.18,
        format!(
            "动量  ({:.3}, {:.3}) kg m/s",
            f.readings[2].1, f.readings[3].1
        ),
        BLUE,
    );
    let before = 0.5 - 0.5 * p[3] / (1. + p[1]);
    r.rack(
        -0.32,
        format!("动能损失  {:.4} J", before - f.readings[4].1),
        GOLD,
    );
}

fn rotor(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let pose = Quat::from_rotation_x(-0.73);
    let (v, n) = (pose * Y, pose * Z);
    let at = |q: [f64; 3]| X * q[0] as f32 + v * q[1] as f32 * (0.5 / 0.28);
    r.rod(-n * 0.22, -n * 0.16, 0.26, STEEL);
    r.rod(-n * 0.16, Vec3::ZERO, 0.071, GOLD);
    r.tube(-n * 0.045, n * 0.005, 0.59, 0.467, SLATE);
    for j in 0..60 {
        let (s, c) = (j as f32 * TAU / 60.).sin_cos();
        let d = X * c + v * s;
        r.line(
            d * 0.578 + n * 0.011,
            d * if j % 5 == 0 { 0.517 } else { 0.551 } + n * 0.011,
            WHITE,
        );
    }
    for &(p, _, c) in f.balls.iter().take(f.balls.len() - 2) {
        let q = at(p) + n * 0.012;
        r.line(q, q * 1.045, c);
    }
    let dir = at(f.handles[0].0).normalize();
    let side = dir.cross(n);
    r.oriented(n * 0.032, dir * 0.545, side * 0.055, n * 0.016, STEEL);
    for s in [-1., 1.] {
        let offset = n * 0.053 + side * s * 0.038;
        r.rod(offset - dir * 0.52, offset + dir * 0.52, 0.007, WHITE);
        // A proposed radial setting is a mechanical stop, not an earlier
        // measurement. Show the paired stops at r/R = sqrt(I_final/I_initial)
        // and the unmodified starting positions in outline until release.
        let target = 0.5 * (g.runs[&4].params[0] as f32).sqrt();
        let reach = if g.previewing {
            target
        } else {
            at(f.handles[0].0).length()
        };
        let q = dir * (s * reach) + n * 0.077;
        r.rod(
            dir * (s * target) - side * 0.065 + n * 0.052,
            dir * (s * target) + side * 0.065 + n * 0.052,
            0.008,
            GOLD,
        );
        if g.previewing {
            let src = dir * (s * 0.5) + n * 0.077;
            r.tube(src, src + n * 0.015, 0.049, 0.044, WHITE);
            r.arrow(src + n * 0.059, q + n * 0.059, 0.006, GOLD);
        }
        r.oriented(q, dir * 0.054, side * 0.062, n * 0.036, MINT);
        r.rod(q, q + n * 0.049, 0.03, GOLD);
        if s > 0. {
            r.handle(q + n * 0.071, 0, GOLD);
        }
    }
    let speed = &g.runs[&4].params;
    r.dial(vec3(0.73, 0.35, 0.), 1, speed[1] as f32, GOLD);
    r.label(vec3(0.71, 0.52, 0.), 0.47, "初角速度", GOLD);
    r.label(
        vec3(-0.03, -0.47, 0.53),
        1.71,
        "左拖配重收回  /  地面角标每 0.1 s",
        BLUE,
    );
    for (j, k) in [5, 3, 4].into_iter().enumerate() {
        let (name, value, unit) = f.readings[k];
        r.rack(
            0.31 - j as f32 * 0.125,
            format!("{name}  {value:.4} {unit}"),
            WHITE,
        );
    }
    r.rack(-0.17, format!("双侧限位  {:.3} m", speed[0].sqrt()), GOLD);
    r.rack(-0.3, "收回时别漏掉径向动能", MINT);
}

fn satellite(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&5].params;
    let center = point(f.handles[0].0);
    let q = point(f.handles[1].0);
    let axis = Quat::from_rotation_x(p[2] as f32) * Z;
    r.rod(center - axis * 0.04, center + axis * 0.04, 0.046, GOLD);
    r.ball(center, 0.057, GOLD);
    let mut j = 0;
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        if c == MINT {
            r.face(
                [center, a, b],
                if (j / p[1] as usize) % 2 == 0 {
                    0x336479
                } else {
                    0x2c455d
                },
            );
            j += 1;
        }
        r.line(a + axis * 0.002, b + axis * 0.002, c);
    }
    r.block(q, vec3(0.062, 0.054, 0.06), GOLD);
    for sign in [-1., 1.] {
        r.block(q + X * 0.076 * sign, vec3(0.086, 0.044, 0.017), BLUE);
    }
    // (x,y) = (cos E, sqrt(1-e²) sin E) up to a common scale. Differentiate
    // the ellipse itself, since focally radial vectors and velocity are not
    // perpendicular away from periapsis and apoapsis.
    let b = (1. - p[0].powi(2)).sqrt() as f32;
    let flat_y = axis.cross(X);
    let tangent = (flat_y * (q.x * b) - X * (q.dot(flat_y) / b)).normalize();
    let arrow = q + tangent * (f.readings[0].1 as f32 * 0.1);
    r.arrow(q + Z * 0.04, arrow + Z * 0.04, 0.009, MINT);
    r.handle(arrow + Z * 0.065, 0, MINT);
    r.rod(center, center + Y * 0.19, 0.01, GOLD);
    r.handle(center + Y * 0.19 + Z * 0.03, 2, GOLD);
    r.dial(vec3(0.758, -0.23, 0.), 1, p[1] as f32 * TAU / 48., GOLD);
    r.label(vec3(0.76, -0.40, 0.), 0.42, "细分", GOLD);
    r.rack(0.19, "拖青箭头改偏心率", MINT);
    r.rack(0.06, "拖中心金杆立起轨道", GOLD);
    let segments = p[1] as usize;
    r.rack(-0.067, format!("已扫  {}/24  段", j / segments), WHITE);
    if j >= 12 * segments {
        // Compare first and twelfth swept sectors face-on. Reflect the far
        // sector about the minor axis. Distances and areas are preserved.
        let mut rack = Rig::new(r.b, 0.);
        let origin = vec3(1.20, -0.425, 0.12);
        for (sector, sign, c) in [(0, 1., MINT), (11, -1., GOLD)] {
            let projection = |q: [f64; 3]| {
                let d = point(q) - center;
                origin + X * (d.x * sign) + Y * d.dot(flat_y)
            };
            for (k, &(a, b, _)) in f
                .lines
                .iter()
                .filter(|l| l.2 == MINT)
                .skip(sector * segments)
                .take(segments)
                .enumerate()
            {
                if k == 0 {
                    rack.line(origin, projection(a), c);
                }
                rack.line(projection(a), projection(b), c);
                if k + 1 == segments {
                    rack.line(projection(b), origin, c);
                }
            }
        }
        let area = |sector: usize| {
            f.lines
                .iter()
                .filter(|l| l.2 == MINT)
                .skip(sector * segments)
                .take(segments)
                .map(|&(a, b, _)| (point(a) - center).cross(point(b) - center).length() as f64 * 2.)
                .sum::<f64>()
        };
        rack.rack(
            -0.402,
            format!("近 {:.5} / 远 {:.5} m²", area(0), area(11)),
            GOLD,
        );
    } else {
        r.rack(
            -0.22,
            format!("半径  {:.4} m", sample(f, "半径").unwrap()),
            BLUE,
        );
        r.rack(-0.36, "扫满半圈后叠合扇区", GOLD);
    }
}

fn double(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let pivot = Y * 0.09;
    r.block(
        pivot + vec3(0., 0.025, -0.16),
        vec3(0.42, 0.045, 0.22),
        STEEL,
    );
    r.rod(pivot - Z * 0.17, pivot + Z * 0.095, 0.026, GOLD);
    r.rod(pivot + Z * 0.095, pivot + Z * 0.115, 0.014, INK);
    for &(a, b, c) in &f.lines {
        let (a, b) = (point(a), point(b));
        let z = -0.072;
        if c == WHITE {
            // Fit the 10⁻⁶ m lower limit above the independent time labels.
            let plot = |mut p: Vec3| {
                p.y = -0.42 + (p.y + 0.43) * 0.56;
                p
            };
            r.line(plot(a), plot(b), WHITE);
        } else if (b.distance(a) - 0.225).abs() > 1e-5 {
            r.line(
                a + Z * z,
                b + Z * z,
                if c == PINK { 0x86445a } else { 0x257374 },
            );
        }
    }
    for (j, color) in [MINT, PINK].into_iter().enumerate() {
        let offset = Vec3::ZERO;
        let elbow = point(f.balls[j * 2 + 1].0) + offset;
        let tip = point(f.balls[j * 2].0) + offset;
        r.rod(pivot + offset, elbow, 0.009, color);
        r.rod(elbow, tip, 0.009, color);
        r.rod(elbow - Z * 0.023, elbow + Z * 0.023, 0.025, STEEL);
        r.ball(tip, 0.026, color);
        if j == 1 {
            r.handle(tip + Z * 0.044, 0, color);
        }
    }
    r.dial(vec3(-0.72, 0.25, 0.), 1, g.runs[&6].params[1] as f32, GOLD);
    r.label(vec3(-0.72, 0.42, 0.), 0.41, "初角", GOLD);
    let threshold = -0.42 + 0.015 * 0.56 * 0.1_f32.ln();
    for j in 0..24 {
        let x = -0.70 + j as f32 * 1.4 / 24.;
        r.line(vec3(x, threshold, 0.), vec3(x + 0.025, threshold, 0.), GOLD);
    }
    r.rack(0.2, "拖粉色摆端微调初角差", PINK);
    let run = &g.runs[&6];
    let time = g.cursor.unwrap_or(run.tick) as f32 * 20. / run.clock.1 as f32;
    let u = -0.7 + time * 0.07;
    r.line(vec3(u, -0.56, 0.07), vec3(u, -0.37, 0.07), MINT);
    for j in 0..5 {
        r.label(
            vec3(-0.7 + 0.35 * j as f32, -0.584, 0.068),
            0.17,
            format!("{}", 5 * j),
            WHITE,
        );
    }
    r.rack(0.06, "对数端距 0–20 s", WHITE);
    r.rack(-0.07, "虚线阈值 0.1 m", GOLD);
    if let Some(t) = sample(f, "首次分离") {
        let p = vec3(-0.7 + t as f32 * 0.07, threshold, 0.);
        r.ball(p, 0.016, GOLD);
        let tick = (t * 60. - 1e-8).ceil() as u64;
        r.socket(p + Z * 0.11, Locate(tick), GOLD);
        r.rack(-0.20, format!("选金圈回看越界  {t:.3} s"), GOLD);
    } else {
        r.rack(-0.20, "未超过杆长一成", WHITE);
    }
    r.rack(-0.33, "加密复查 · 一次分离不足以判混沌", BLUE);
    if let Some(row) = g
        .comparisons
        .get(&6)
        .and_then(|a| a.samples.iter().find(|row| row.tick == g.moment()))
    {
        if let Some((_, distance, _)) = row.readings.iter().find(|(k, _, _)| k == "端点距离") {
            r.rack(-0.445, format!("A 同刻端距 {:.4} m", distance), WHITE);
        }
    }
}

fn attractor(g: &Gallery, r: &mut Rig) {
    let f = &g.frame;
    let p = &g.runs[&7].params;
    let rot = Quat::from_rotation_x(-0.38) * Quat::from_rotation_y(-0.35);
    let local = |v| rot * point(v);
    let origin = local([0., 0., -0.45]);
    for (axis, name) in [(X, "x"), (Y, "y"), (Z, "z")] {
        let tip = origin + rot * axis * if axis == Z { 0.96 } else { 0.52 };
        r.arrow(origin, tip, 0.005, WHITE);
        r.label(tip + rot * axis * 0.06, 0.13, name, WHITE);
    }
    for &(a, b, c) in &f.lines {
        if c != WHITE {
            r.line(
                local(a),
                local(b),
                if c == MINT { 0x339487 } else { 0x7d4860 },
            );
        }
    }
    let (s, c) = (p[2] as f32).sin_cos();
    let u = rot * vec3(-s * 0.46, c * 0.34, 0.);
    let v = rot * Z * 0.43;
    for sign in [-1., 1.] {
        r.rod(u * sign - v, u * sign + v, 0.006, STEEL);
        r.rod(v * sign - u, v * sign + u, 0.006, STEEL);
    }
    for j in -4..=4 {
        let offset = v * j as f32 / 5.;
        r.line(offset - u, offset + u, SLATE);
    }
    let tail = v + u * 0.65;
    r.arrow(tail, tail + u.cross(v).normalize() * 0.21, 0.01, GOLD);
    r.label(tail + Y * 0.078, 0.30, "正向", GOLD);
    r.handle(u + v + Z * 0.025, 2, GOLD);
    for &(q, rad, col) in &f.balls {
        if col == GOLD {
            r.b.beads.push((r.map(local(q)), rad as f32 * 0.88, col));
        } else {
            r.ball(local(q), rad as f32, col);
        }
    }
    r.dial(vec3(-0.78, 0.24, 0.), 0, p[0] as f32 * TAU / 35., GOLD);
    r.label(vec3(-0.77, 0.414, 0.), 0.32, "ρ", GOLD);
    let seed = local([0.023, 0.017, -0.432]);
    r.rod(seed, seed - X * 0.2, 0.006, STEEL);
    r.socket(
        seed - X * 0.2 + Z * 0.047,
        Probe(1 - u16::from(g.probe == 1)),
        BLUE,
    );
    if g.probe == 1 {
        for q in model::lab::mec::neighbors(p, g.moment()) {
            r.ball(local(q), 0.013, BLUE);
        }
    }
    r.rack(
        -0.38,
        if g.probe == 1 {
            "新增四邻点 · 点击收起"
        } else {
            "点蓝圈放入初值团"
        },
        BLUE,
    );
    r.rack(0.18, "无量纲状态空间 · 非粒子路径", WHITE);
    let q = f.balls[0].0;
    let (sin, cos) = p[2].sin_cos();
    let side = cos * q[0] / 0.023 + sin * q[1] / 0.017;
    r.rack(0.04, format!("法向投影 {side:+.3} · 正穿亮点"), GOLD);
    r.rack(-0.10, format!("已正穿  {} 次", f.balls.len() - 2), MINT);
    if let Some(dt) = sample(f, "正穿间隔") {
        r.rack(-0.23, format!("正穿间隔  {dt:.4}"), GOLD);
    } else {
        r.rack(-0.23, "不足两次 · 暂无间隔", BLUE);
    }
}
