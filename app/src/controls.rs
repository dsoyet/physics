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
    scrub: Option<(usize, Vec3, Option<u64>)>,
    mount: Option<(usize, u8, Vec3, Vec3)>,
    clamp: Option<([Vec3; 2], i32)>,
    trace: Option<(usize, Vec3)>,
    crank: Option<(usize, Vec3, u64, f32)>,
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
            .chain(self.clamp.map(|(_, n)| (0, n)))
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
        if let Some((_, _, prior)) = self.controls.scrub.take() {
            self.gallery.cursor = prior;
            self.gallery.refresh();
        }
        self.controls.mount = None;
        self.controls.clamp = None;
        self.controls.trace = None;
        if let Some((_, _, prior, _)) = self.controls.crank.take() {
            if let Some(run) = self.gallery.runs.get_mut(&30) {
                run.tick = prior;
                self.gallery.refresh();
            }
        }
        self.gallery.drawing.clear();
        self.gallery.fitting = None;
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
                        // Two physical selectors can adjust the same parameter
                        // (e.g. the basis dial and highlighted tomography axis).
                        let center = if let PanelAction(action) = target {
                            self.board
                                .tiles
                                .iter()
                                .filter(|t| t.action == Some(action))
                                .min_by(|a, b| {
                                    a.at.distance_squared(p)
                                        .total_cmp(&b.at.distance_squared(p))
                                })
                                .map_or(p, |t| t.at)
                        } else {
                            view::center(&scene, target)
                        };
                        view::visible(&scene, p, eyes) && view::visible(&scene, center, eyes)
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
        let stops_visible = self.controls.mount.and_then(|(_, _, a, b)| {
            views.map(|eyes| [a, b].map(|v| view::visible(&scene, v, eyes)))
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
        if self.gallery.index == 42 && !self.gallery.menu && !self.restoring {
            if let [
                Some((PanelAction(protocol::Panel::Probe(a @ (4310 | 4311))), p)),
                Some((PanelAction(protocol::Panel::Probe(b @ (4310 | 4311))), q)),
            ] = hits
                && a != b
                && (press[0][0] || press[1][0])
                && hands.iter().all(|h| h.trigger > 0.66)
                && c.clamp.is_none()
            {
                c.clamp = Some(([p, q], 0));
                self.gallery.playing = false;
            }
            if let Some((anchors, _)) = c.clamp {
                let [Some((a, p)), Some((b, q))] = [0, 1].map(|j| {
                    let (origin, dir) = hands[j].aim?;
                    let z = anchors[j].z;
                    (dir.z < -0.001 && origin.z > z && !hands[j].secondary)
                        .then(|| (origin, origin + dir * ((z - origin.z) / dir.z)))
                }) else {
                    self.cancel();
                    return;
                };
                let delta = (p.y - q.y).abs() - (anchors[0].y - anchors[1].y).abs();
                let n = (delta / 0.1).round() as i32;
                self.gallery.drawing = vec![a, p, b, q];
                c.clamp = Some((anchors, n));
                if hands.iter().any(|h| h.trigger < 0.32) {
                    c.clamp = None;
                    self.gallery.drawing.clear();
                    self.panel(protocol::Panel::Handle(0));
                    if n != 0 {
                        self.panel(protocol::Panel::Change(n));
                    }
                }
                return;
            }
        }
        if let Some((side, center, old, accumulated)) = c.crank {
            let hand = hands[side];
            let line = hand.aim.filter(|(o, d)| {
                d.z < -0.001
                    && o.z > center.z
                    && !hand.secondary
                    && !press[1 - side].contains(&true)
            });
            if let Some((o, d)) = line {
                let p = o + d * ((center.z - o.z) / d.z);
                let delta = p - center;
                let r = self.gallery.runs.get_mut(&30).unwrap();
                // Hand advances the angular coordinate, not angular speed.
                // All meters remain the steady solution for the selected rate.
                let per_tick =
                    (std::f64::consts::TAU * r.params[0] * r.clock.0 / r.clock.1 as f64) as f32;
                let current = per_tick * old as f32 + accumulated;
                let diff = delta.y.atan2(delta.x) - current;
                let step = diff.sin().atan2(diff.cos());
                if (0.055..0.26).contains(&delta.length()) && step.abs() < 1.45 {
                    let travel = (accumulated + step).max(0.);
                    r.tick = (old + (travel / per_tick).round() as u64).min(r.clock.1);
                    c.crank = Some((side, center, old, travel));
                    self.gallery.refresh();
                }
                c.ray = Some((o, p));
                if hand.trigger < 0.32 {
                    c.crank = None;
                }
            } else {
                self.cancel();
            }
            return;
        }
        if let Some((side, start)) = c.trace {
            let hand = hands[side];
            let line = hand.aim.filter(|(o, d)| {
                d.z < -0.001 && o.z > start.z && !hand.secondary && !press[1 - side].contains(&true)
            });
            if let Some((o, d)) = line {
                let p = o + d * ((start.z - o.z) / d.z);
                c.ray = Some((o, p));
                let points = &mut self.gallery.drawing;
                if points.len() < 384 && points.last().is_none_or(|v| v.distance(p) > 0.008) {
                    points.push(p);
                }
                if hand.trigger < 0.32 {
                    let selected = crate::gallery::trace_path(points);
                    points.clear();
                    c.trace = None;
                    if let Some(mode) = selected {
                        let change = mode - self.gallery.runs[&26].params[0] as i32;
                        self.panel(protocol::Panel::Parameter(0));
                        if change != 0 {
                            self.panel(protocol::Panel::Change(change));
                        }
                        self.say(if mode == 0 {
                            "吸附到直线 · 同起终点"
                        } else {
                            "吸附到弧线 · 同起终点"
                        });
                    } else {
                        self.say("沿青色或金色轨道连续画到右端，原路线未变");
                    }
                }
            } else {
                self.cancel();
            }
            return;
        }
        if let Some((side, id, a, b)) = c.mount {
            let h = hands[side];
            let line = h.aim.filter(|(o, d)| {
                d.z < -0.001
                    && o.z > a.z.max(b.z)
                    && !h.secondary
                    && !press[1 - side].contains(&true)
            });
            if let Some((o, d)) = line {
                // Project the two stops onto the same plane from the actual
                // controller. This preserves the grasp when turning the rig.
                let on_plane = |v: Vec3| v * ((a.z - o.z) / v.z) + o;
                let axis = on_plane(b - o) - a;
                let hit = on_plane(d);
                let u = ((hit - a).dot(axis) / axis.length_squared().max(1e-8)).clamp(0., 1.);
                let at = a.lerp(b, u);
                self.gallery.fitting = Some((id, u));
                c.ray = Some((o, at));
                c.hover = Some(PanelAction(protocol::Panel::Mount(id)));
                if h.trigger < 0.32 {
                    let bit = 1u32 << id;
                    let dest = if self.gallery.mounted & bit == 0 {
                        b
                    } else {
                        a
                    };
                    let close = (on_plane(dest - o) - hit).length() < 0.065 && axis.length() > 0.09;
                    if close && stops_visible.is_none_or(|allowed| allowed[usize::from(dest == b)])
                    {
                        self.gallery.mounted ^= bit;
                        if self.gallery.index == 23 && id == 2 {
                            let run = &self.gallery.runs[&23];
                            // A centered narrow aperture passes only DC. The
                            // existing detector model already has that setting.
                            let value = if dest == b { 0. } else { 1. };
                            if run.params[0] != value {
                                self.next_id += 1;
                                if let Ok(branch) = run.branch(
                                    self.next_id,
                                    self.gallery.cursor.unwrap_or(run.tick),
                                    0,
                                    value,
                                ) {
                                    self.gallery
                                        .comparisons
                                        .entry(23)
                                        .or_insert_with(|| run.clone());
                                    self.gallery.runs.insert(23, branch);
                                    self.gallery.cursor = None;
                                    self.gallery.refresh();
                                } else {
                                    self.gallery.mounted ^= bit;
                                }
                            }
                        }
                        if self.gallery.index == 56
                            && id == 3
                            && dest == b
                            && let code @ 5700..=5891 = self.gallery.probe
                            && let Some((_, run)) = self
                                .gallery
                                .sweep
                                .get(&56)
                                .and_then(|rows| rows.get((code - 5700) as usize))
                        {
                            let mut restored = run.clone();
                            self.next_id += 1;
                            restored.parent = Some((run.run_id, run.tick));
                            restored.run_id = self.next_id;
                            self.gallery.cursor = Some(restored.tick);
                            self.gallery.runs.insert(56, restored);
                            self.gallery.playing = false;
                            self.gallery.refresh();
                        }
                        if self.gallery.index == 34 && (8..=11).contains(&id) {
                            self.gallery.commit_stroke(id);
                        }
                    }
                    c.mount = None;
                    self.gallery.fitting = None;
                }
            } else {
                self.cancel();
            }
            return;
        }
        // Rewind also serves as a continuous time ruler. Only replay already
        // recorded ticks. Moving or losing a hand must not edit the source run.
        if let Some((side, start, prior)) = c.scrub {
            let h = hands[side];
            let point = h.aim.and_then(|(o, d)| {
                (d.z < -0.001 && o.z > start.z).then(|| (o, o + d * ((start.z - o.z) / d.z)))
            });
            if let Some((o, p)) = point.filter(|_| !h.secondary && !press[1 - side].contains(&true))
            {
                let g = &mut self.gallery;
                let end = g.runs[&g.index].tick;
                let dx = p.x - start.x;
                if dx.abs() > 0.014 {
                    let from = prior.unwrap_or(end) as f64;
                    let dest = (from + dx as f64 * end as f64 / 1.1)
                        .round()
                        .clamp(0., end as f64) as u64;
                    g.cursor = Some(dest);
                    g.refresh();
                }
                c.ray = Some((o, p));
                if h.trigger < 0.32 {
                    c.scrub = None;
                }
            } else {
                self.cancel();
            }
            return;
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
                            && hits[side].is_some_and(|(target, p)| {
                                target == PanelAction(protocol::Panel::Handle(field))
                                    && (p.z - t.at.z).abs() < 0.0001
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
                let pitch = if active == 20 && a.field == 0 && self.gallery.probe == 1 {
                    0.10
                } else if active == 16 && a.field == 3 {
                    // One 0.2 mm detector cell in the same rig coordinates as
                    // the screen. A full hand sweep reaches the central maximum.
                    0.88 * 0.021 * def.step as f32
                } else if active == 8 && (1..=2).contains(&a.field) {
                    0.88 * 2.2 * def.step as f32
                } else {
                    0.05
                };
                a.steps = ((p.x - a.start.x) / pitch).round() as i32;
                if (if a.near { h.squeeze } else { h.trigger }) < 0.32 {
                    commits.push((a.field, a.steps, side));
                } else {
                    let y = def.detent(x, a.steps);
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
            if let Some(views) = self.views {
                self.placement.fit(views)
            }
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
        if target == PanelAction(protocol::Panel::Probe(4101))
            && self.gallery.index == 30
            && let Some(center) = self.gallery.crank
        {
            self.gallery.playing = false;
            self.gallery.cursor = None;
            self.controls.crank = Some((i, center, self.gallery.runs[&30].tick, 0.));
            self.say("转动手轮控制角度 · 读数按设定转频换算 · 播放切恒速");
            return;
        }
        if target == PanelAction(protocol::Panel::Probe(4100)) && self.gallery.index == 26 {
            self.gallery.playing = false;
            self.gallery.drawing = vec![p];
            self.controls.trace = Some((i, p));
            self.say("沿青色直线或金色弧线描到右端 · 松开吸附");
            return;
        }
        if let PanelAction(protocol::Panel::Mount(id)) = target {
            if let Some(&(_, a, b)) = self.board.mounts.iter().find(|t| t.0 == id) {
                self.gallery.playing = false;
                self.controls.mount = Some((i, id, a, b));
                self.gallery.fitting = Some((
                    id,
                    if self.gallery.mounted & (1u32 << id) == 0 {
                        0.
                    } else {
                        1.
                    },
                ));
                self.say("沿虚线拖到标环后松开 · 次键取消");
            }
            return;
        }
        // An instrument-local time grip starts at its current recorded
        // position. Tapping the separate rewind key still advances back 10%.
        let grip_time = target == PanelAction(protocol::Panel::Probe(4000));
        if grip_time || target == PanelAction(protocol::Panel::Rewind) {
            self.controls.scrub = Some((i, p, self.gallery.cursor));
            if grip_time {
                let g = &mut self.gallery;
                g.playing = false;
                g.cursor = Some(g.cursor.unwrap_or(g.runs[&g.index].tick));
            } else {
                self.panel(protocol::Panel::Rewind);
            }
            self.say("按住回看左右拖动 · 仅在已有记录内选时刻 · 次键取消");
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
