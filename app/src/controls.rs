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

#[derive(Clone, Copy)]
struct Adjust {
    field: usize,
    start: Vec3,
    steps: i32,
    near: bool,
}

#[derive(Default)]
pub(super) struct Controls {
    adjustments: [Option<Adjust>; 2],
    interrupted: [bool; 2],
    scale_start: Option<(f32, f32)>,
    neutral: [[bool; 2]; 2],
    stick: [bool; 2],
    click: [bool; 2],
    drag: Option<Drag>,
    pub side: usize,
    pub hover: Option<Target>,
    pub ray: Option<(Vec3, Vec3)>,
}
impl Controls {
    pub(super) fn edits(&self) -> impl Iterator<Item = (usize, i32)> + '_ {
        self.adjustments
            .iter()
            .flatten()
            .map(|a| (a.field, a.steps))
    }
    pub fn held(&self) -> Option<Target> {
        self.drag.map(|d| d.target)
    }
}

impl Lab {
    pub(super) fn cancel(&mut self) {
        if let Some((_, original)) = self.controls.scale_start.take() {
            self.placement.scale = original;
        }
        self.controls.adjustments = [None; 2];
        self.controls.interrupted = [false; 2];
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
        let world = self.placement.matrix();
        let views = self
            .views
            .map(|eyes| eyes.map(|(vp, eye)| (vp * world, inv.transform_point3(eye))));
        let scene = self.scene();
        let hits = hands.map(|h| {
            h.aim
                .and_then(|(o, d)| view::hit(&scene, o, d))
                .filter(|&(target, p)| {
                    views.is_none_or(|eyes| {
                        view::visible(&scene, p, eyes)
                            && view::visible(&scene, view::center(&scene, target), eyes)
                    })
                })
        });
        let pointing = hits.map(|hit| hit.is_some());
        let near_visible = self
            .board
            .tiles
            .iter()
            .filter(|t| {
                matches!(t.action, Some(protocol::Panel::Handle(_)))
                    && views.is_none_or(|eyes| view::visible(&scene, t.at, eyes))
            })
            .map(|t| t.at)
            .collect::<Vec<_>>();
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
        // Independent hands own separate targets. Only explicit releases
        // commit, and crossing a panel while dragging never presses it.
        if c.drag.is_none() {
            if let [Some(a), Some(b)] = hands.map(|h| h.grip)
                && hands.iter().all(|h| h.primary && !h.secondary)
            {
                let d = a.distance(b) * self.placement.scale;
                if d > 0.05 {
                    let (before, scale) = *c.scale_start.get_or_insert((d, self.placement.scale));
                    self.placement.scale = (scale * d / before).clamp(0.38, 1.);
                }
                c.adjustments = [None; 2];
                c.interrupted = [false; 2];
                return;
            }
            if let Some((_, original)) = c.scale_start.take() {
                if hands.iter().any(|h| h.grip.is_none() || h.secondary) {
                    self.placement.scale = original
                }
                return;
            }
        }
        let active = self.gallery.index;
        if active != 0 && !self.gallery.menu && !self.restoring {
            let mut handled = false;
            let mut commits = vec![];
            let mut hint = None;
            for (side, h) in hands.iter().enumerate() {
                let hit = self
                    .board
                    .tiles
                    .iter()
                    .filter_map(|t| {
                        let Some(protocol::Panel::Handle(field)) = t.action else {
                            return None;
                        };
                        if press[side][1]
                            && near_visible.contains(&t.at)
                            && h.grip
                                .is_some_and(|p| p.distance(t.at) * self.placement.scale < 0.065)
                        {
                            return Some((field, h.grip.unwrap(), true));
                        }
                        if press[side][0]
                            && hits[side].is_some_and(|(target, _)| {
                                target == PanelAction(protocol::Panel::Handle(field))
                            })
                            && let Some((o, d)) = h.aim
                            && d.z < -0.01
                            && o.z > t.at.z
                        {
                            let p = o + d * ((t.at.z - o.z) / d.z);
                            if p.distance(t.at) < 0.062 {
                                return Some((field, p, false));
                            }
                        }
                        None
                    })
                    .max_by(|a, b| a.1.z.total_cmp(&b.1.z));
                if c.adjustments[side].is_none()
                    && let Some((field, start, near)) = hit
                {
                    handled = true;
                    if !c.adjustments.iter().flatten().any(|a| a.field == field) {
                        c.interrupted[side] = false;
                        c.adjustments[side] = Some(Adjust {
                            field,
                            start,
                            steps: 0,
                            near,
                        });
                        self.gallery.playing = false;
                    }
                }
                let Some(mut a) = c.adjustments[side].take() else {
                    continue;
                };
                handled = true;
                let pos = if a.near {
                    h.grip
                } else {
                    h.aim.and_then(|(o, d)| {
                        (d.z < -0.001 && o.z > a.start.z).then(|| o + d * ((a.start.z - o.z) / d.z))
                    })
                };
                let Some(p) = pos.filter(|_| !h.secondary) else {
                    c.interrupted[side] = true;
                    continue;
                };
                if let Some((o, _)) = h.aim {
                    c.ray = Some((o, p))
                }
                let (s, _) = model::lab::lookup(active).unwrap();
                let def = &s.params[a.field];
                let x = self.gallery.runs[&active].params[a.field];
                let pitch = if active == 8 && (1..=2).contains(&a.field) {
                    0.88 * 2.2 * def.step as f32
                } else {
                    0.05
                };
                a.steps = ((p.x - a.start.x) / pitch).round() as i32;
                if (if a.near { h.squeeze } else { h.trigger }) < 0.32 {
                    commits.push((a.field, a.steps, side));
                } else {
                    let y = (x + def.step * a.steps as f64).clamp(def.min, def.max);
                    hint = Some(
                        if active == 88 && a.field < 2 && self.gallery.runs[&active].params[2] == 0.
                        {
                            format!("{} · 隐藏参数 / 松开采用", def.name)
                        } else if active == 2 && a.field == 1 {
                            format!(
                                "预览 · 甲与丙  /  {}  /  松开采用",
                                if y == 0. { "原内芯" } else { "交换内芯" }
                            )
                        } else {
                            format!(
                                "{}  {:.5e} {}   左右拖动  /  松开采用",
                                def.name,
                                y,
                                if def.unit == "1" { "" } else { def.unit }
                            )
                        },
                    );
                    c.adjustments[side] = Some(a);
                }
            }
            if handled {
                let cancelled = match c.interrupted {
                    [true, true] => "双手",
                    [true, false] => "左手",
                    [false, true] => "右手",
                    _ => "",
                };
                if c.adjustments.iter().all(Option::is_none) {
                    c.interrupted = [false; 2];
                }
                for (j, steps, side) in commits {
                    self.panel(protocol::Panel::Handle(j));
                    if steps != 0 {
                        self.panel(protocol::Panel::Change(steps));
                    }
                    if self.haptics {
                        self.pulse = Some(side)
                    }
                }
                if !cancelled.is_empty() {
                    self.say(format!(
                        "{cancelled}追踪中断或取消，未提交  {}",
                        hint.unwrap_or_default()
                    ))
                } else if let Some(s) = hint {
                    self.say(s)
                }
                return;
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
        let hit = hits[i];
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
                        && views.is_none_or(|eyes| {
                            view::visible(&self.scene(), view::center(&self.scene(), t), eyes)
                        })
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
