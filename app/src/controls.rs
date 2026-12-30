use crate::Lab;
use glam::Vec3;
use protocol::{Input, Params, Target, Target::*};

#[derive(Clone, Copy)]
struct Drag {
    target: Target,
    near: bool,
    before: Params,
    offset: Vec3,
    z: f32,
    last: Vec3,
    fine: bool,
    cursor: Option<u64>,
    selected: [Option<usize>; 2],
}

#[derive(Default)]
pub(super) struct Controls {
    neutral: [[bool; 2]; 2],
    stick: [bool; 2],
    click: [bool; 2],
    drag: Option<Drag>,
    pub side: usize,
    pub hover: Option<Target>,
    pub ray: Option<(Vec3, Vec3)>,
}
impl Controls {
    pub fn held(&self) -> Option<Target> {
        self.drag.map(|d| d.target)
    }
}

impl Lab {
    pub(super) fn cancel(&mut self) {
        if let Some(d) = self.controls.drag.take() {
            self.exp.params = d.before;
            self.exp.cursor = d.cursor;
            self.exp.selected = d.selected;
            self.say("已取消，请松开后重新抓取");
        }
    }
    pub(super) fn handle(&mut self, input: Input, dt: f32) {
        let inv = self.placement.matrix().inverse();
        let hands = input.hands.map(|mut h| {
            h.aim = h.aim.map(|(o, d)| {
                (
                    inv.transform_point3(o),
                    inv.transform_vector3(d).normalize_or_zero(),
                )
            });
            h.grip = h.grip.map(|p| inv.transform_point3(p));
            h
        });
        // Let a newly aimed hand take over before a click. A light trigger
        // pull also selects it when both rays are over valid controls.
        let pointing = hands.map(|h| {
            h.aim
                .is_some_and(|(o, d)| view::hit(&self.scene(), o, d).is_some())
        });
        let c = &mut self.controls;
        if c.drag.is_none() && !pointing[c.side] && pointing[1 - c.side] {
            c.side = 1 - c.side;
        }
        let mut press = [[false; 2]; 2];
        let mut clicks = [false; 2];
        let mut nudges = [false; 2];
        for (i, h) in hands.iter().enumerate() {
            for (j, (valid, value)) in [(h.aim.is_some(), h.trigger), (h.grip.is_some(), h.squeeze)]
                .into_iter()
                .enumerate()
            {
                let armed = &mut c.neutral[i][j];
                if !valid || h.secondary {
                    *armed = false;
                } else if value < 0.32 {
                    *armed = true;
                } else if value > 0.66 && *armed {
                    press[i][j] = true;
                    *armed = false;
                }
            }
            let tracked = h.aim.is_some() || h.grip.is_some();
            clicks[i] = tracked && h.click && !c.click[i];
            c.click[i] = !tracked || h.click;
            nudges[i] = tracked && h.stick[0].abs() > 0.68 && !c.stick[i];
            if h.stick[0].abs() < 0.3 {
                c.stick[i] = false;
            } else if nudges[i] {
                c.stick[i] = true;
            }
            if c.drag.is_none()
                && tracked
                && (press[i].contains(&true)
                    || clicks[i]
                    || h.primary
                    || h.trigger > 0.15
                    || h.stick.iter().any(|s| s.abs() > 0.3)
                    || (hands[c.side].aim.is_none() && h.aim.is_some()))
            {
                c.side = i;
            }
        }
        let i = c.side;
        let h = hands[i];
        c.hover = None;
        c.ray = None;
        if let Some(mut drag) = c.drag {
            // Lock the input side and channel until explicit release. Tracking
            // loss is a cancellation, including a mid-grab switch of hands.
            if h.secondary || press[1 - i].contains(&true) {
                self.cancel();
                return;
            }
            let point = if drag.near {
                h.grip
            } else {
                h.aim.and_then(|(o, d)| {
                    if d.z >= -1e-4 || o.z <= drag.z {
                        return None;
                    }
                    let p = o + d * ((drag.z - o.z) / d.z);
                    c.ray = Some((o, p));
                    Some(p)
                })
            };
            let Some(p) = point else {
                self.cancel();
                return;
            };
            let released = if drag.near { h.squeeze } else { h.trigger } < 0.32;
            if !released {
                if nudges[i] {
                    let sign = h.stick[0].signum() as f64;
                    let params = &mut self.exp.params;
                    match drag.target {
                        Length => {
                            params.length_m = (params.length_m * 2f64.powf(sign)).clamp(0.25, 1.0)
                        }
                        Ball => {
                            params.angle_rad = (params.angle_rad.to_degrees().round() + sign)
                                .clamp(-60., 60.)
                                .to_radians()
                        }
                        _ => (),
                    }
                    drag.last = p;
                    drag.fine = true;
                } else if !drag.fine || p.distance(drag.last) > 0.035 {
                    drag.fine = false;
                    match drag.target {
                        Length => self.exp.params.length_m = view::length(p + drag.offset),
                        Ball => self.exp.params.angle_rad = view::angle(p + drag.offset),
                        Seek(_) => {
                            self.operate(Seek(view::seek(&self.scene(), p.with_y(drag.last.y))))
                        }
                        _ => (),
                    }
                }
                self.controls.drag = Some(drag);
            } else {
                self.controls.drag = None;
                match drag.target {
                    Ball => self.release(),
                    Length => self.say(format!("吸附到 {:.2} m", self.exp.params.length_m)),
                    _ => (),
                }
            }
            return;
        }

        if clicks[i] {
            self.placement.anchor(input.head);
            return;
        }
        if h.grip.is_some() || h.aim.is_some() {
            let adjust = |v: f32| if v.abs() > 0.22 { v * dt * 0.55 } else { 0. };
            let [x, y] = h.stick.map(adjust);
            let p = &mut self.placement;
            if h.primary {
                p.scale = (p.scale + y).clamp(0.38, 1.0);
            } else {
                p.height = (p.height + y).clamp(-0.6, 0.55);
                p.distance = (p.distance + x).clamp(0.44, 2.0);
            }
        }
        let hit = h.aim.and_then(|(o, d)| view::hit(&self.scene(), o, d));
        if let Some((o, d)) = h.aim {
            self.controls.ray = Some((o, hit.map_or(o + 3. * d, |(_, p)| p)));
        }
        let near = h.grip.and_then(|p| {
            if self.exp.b.is_some() || self.board.replace {
                return None;
            }
            [Ball, Length]
                .into_iter()
                .find(|&t| {
                    view::center(&self.scene(), t).distance(p) * self.placement.scale < 0.085
                })
                .map(|t| (t, p))
        });
        let grip = near.is_some() && !press[i][0];
        let Some((target, p)) = (if grip { near } else { hit }) else {
            if press[i].contains(&true) {
                self.say("未选中，请对准亮起的目标");
            }
            return;
        };
        self.controls.hover = Some(target);
        if self.restoring || !press[i][grip as usize] {
            return;
        }
        if matches!(target, Ball | Length | Seek(_)) {
            let offset = if matches!(target, Seek(_)) {
                Vec3::ZERO
            } else {
                view::center(&self.scene(), target) - p
            };
            self.controls.drag = Some(Drag {
                target,
                near: grip,
                before: self.exp.params,
                offset,
                z: p.z,
                last: p,
                fine: false,
                cursor: self.exp.cursor,
                selected: self.exp.selected,
            });
            match target {
                Seek(_) => self.operate(target),
                Ball => self.say("沿弧线拉动，松手释放"),
                _ => self.say("上下拖动，吸附摆长"),
            }
        } else {
            self.operate(target);
        }
    }
}
