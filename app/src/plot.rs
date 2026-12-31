//! The evidence plot contains captured measurements only. In particular it
//! never interpolates through missing data or attributes a reading to A by index.
use super::*;
use model::lab::Capture;

#[derive(Default)]
pub(super) struct Plot {
    sample: usize,
    channel: usize,
}
fn value(row: &Capture, key: &str, unit: &str) -> Option<f64> {
    row.readings
        .iter()
        .find(|(k, _, u)| k == key && u == unit)
        .map(|r| r.1)
}
impl Gallery {
    pub(super) fn pin_label(&self, b: &mut Board) {
        let Some((id, sample, channel)) = self.pin else {
            return;
        };
        let run = &self.runs[&self.index];
        if id != run.run_id {
            return;
        }
        let Some(row) = run.samples.get(sample) else {
            return;
        };
        let Some((key, value, unit)) = row.readings.get(channel) else {
            return;
        };
        if run.withhold(key) || run.forecast(row.tick, key) {
            return;
        }
        let unit = if unit == "1" { "" } else { unit };
        let current = self.cursor == Some(row.tick);
        tile(
            b,
            -1.152,
            1.26,
            0.911,
            format!("钉 #{} {key} {} {unit}", row.seq, fmt(*value)),
            Some(Chart(7)),
            if current { MINT } else { GOLD },
        );
    }
    pub(super) fn chart_action(&mut self, code: u8) {
        let r = &self.runs[&self.index];
        self.playing = false;
        let size = r.samples.len();
        match code {
            0 => {
                self.graph = Some(Plot {
                    sample: size.saturating_sub(1),
                    channel: 0,
                })
            }
            1 => self.graph = None,
            7 => {
                if let Some((id, j, k)) = self.pin
                    && id == r.run_id
                    && let Some(record) = r.samples.get(j)
                    && let Some((name, _, _)) = record.readings.get(k)
                    && !r.withhold(name)
                    && !r.forecast(record.tick, name)
                {
                    self.cursor = Some(record.tick);
                    self.read_page = k / 3;
                    self.graph = None;
                    self.refresh();
                }
            }
            _ if size > 0 => {
                let Some(view) = &mut self.graph else { return };
                match code {
                    2 | 3 => {
                        let prev = &r.samples[view.sample].readings[view.channel];
                        view.sample = (view.sample + if code == 2 { size - 1 } else { 1 }) % size;
                        view.channel = r.samples[view.sample]
                            .readings
                            .iter()
                            .position(|x| x.0 == prev.0 && x.2 == prev.2)
                            .unwrap_or(0);
                    }
                    4 => {
                        let channels = &r.samples[view.sample].readings;
                        for _ in channels {
                            view.channel = (view.channel + 1) % channels.len();
                            if !r.withhold(&channels[view.channel].0) {
                                break;
                            }
                        }
                    }
                    6 => {
                        let row = &r.samples[view.sample];
                        let k = &row.readings[view.channel].0;
                        if !r.withhold(k) && !r.forecast(row.tick, k) {
                            let point = (r.run_id, view.sample, view.channel);
                            self.pin = (self.pin != Some(point)).then_some(point);
                        }
                    }
                    8..=135 => {
                        let n = (code - 8) as usize;
                        let channel = &r.samples[view.sample].readings[view.channel];
                        if let Some(row) = r.samples.get(n)
                            && !r.withhold(&channel.0)
                            && !r.forecast(row.tick, &channel.0)
                            && let Some(idx) = row
                                .readings
                                .iter()
                                .position(|v| v.0 == channel.0 && v.2 == channel.2)
                        {
                            self.cursor = Some(row.tick);
                            self.read_page = idx / 3;
                            self.graph = None;
                            self.refresh();
                        }
                    }
                    5 => {
                        self.read_page = view.channel / 3;
                        self.cursor = Some(r.samples[view.sample].tick);
                        self.graph = None;
                        self.refresh();
                    }
                    _ => (),
                }
            }
            _ => (),
        }
    }
    pub(super) fn plot(&self, b: &mut Board) {
        let Some(view) = &self.graph else { return };
        *b = Board {
            replace: true,
            ..Default::default()
        };
        let r = &self.runs[&self.index];
        let (s, _) = lookup(self.index).unwrap();
        tile(b, -1.15, 0.98, 0.69, "返回装置", Some(Chart(1)), MINT);
        tile(
            b,
            0.004,
            0.98,
            1.519,
            format!("{}   已采样本  /  模拟仪器", r.experiment),
            None,
            WHITE,
        );
        let Some(row) = r.samples.get(view.sample) else {
            tile(
                b,
                0.,
                0.2,
                2.7,
                "尚无记录。返回装置，播放后选取采样。",
                None,
                GOLD,
            );
            tile(b, 0., 0., 2.9, s.question, None, WHITE);
            return;
        };
        let (key, y, u) = &row.readings[view.channel];
        if r.forecast(row.tick, key) {
            b.tiles.last_mut().unwrap().text = format!("{}  /  到达不足 · 模型预测", r.experiment);
        }
        if !r.forecast(row.tick, key) && !r.withhold(key) {
            let on = self.pin == Some((r.run_id, view.sample, view.channel));
            tile(
                b,
                1.153,
                0.98,
                0.68,
                if on {
                    "取消固定"
                } else {
                    "固定此读数"
                },
                Some(Chart(6)),
                GOLD,
            );
        }
        let unit = r.display_unit();
        let symbol = if u == "1" { "" } else { u.as_str() };
        let a = self
            .comparisons
            .get(&self.index)
            .filter(|a| !a.withhold(key));
        let mut max_t = r.tick;
        let (mut low, mut high) = (*y, *y);
        for sample in a.into_iter().chain([r]).flat_map(|x| x.samples.iter()) {
            if let Some(v) = value(sample, key, u) {
                low = low.min(v);
                high = high.max(v);
                max_t = max_t.max(sample.tick);
            }
        }
        // Preserve the actual sample and difference while keeping tiny roundoff
        // inside a readable plotting range.
        if fmt(low) == fmt(high) {
            let span = if low == 0. && high == 0. {
                1.
            } else {
                low.abs().max(high.abs()) * 0.05
            };
            low -= span;
            high += span;
        }
        let pt = |t: u64, v: f64| {
            let x = t as f64 / (max_t.max(1) as f64);
            let frac = if high == low {
                0.5
            } else {
                (v - low) / (high - low)
            };
            vec3(-1.13 + 2.4 * x as f32, -0.18 + 0.74 * frac as f32, 0.)
        };
        let pos = pt(row.tick, *y);
        b.lines.extend([
            (vec3(-1.13, -0.23, 0.), vec3(1.35, -0.23, 0.), WHITE),
            (vec3(-1.13, -0.23, 0.), vec3(-1.13, 0.62, 0.), WHITE),
            (vec3(pos.x, -0.23, 0.), vec3(pos.x, 0.62, 0.), 0x7799b6),
        ]);
        for (run, c) in a.into_iter().map(|q| (q, GOLD)).chain([(r, MINT)]) {
            for q in &run.samples {
                if !run.forecast(q.tick, key)
                    && let Some(v) = value(q, key, u)
                {
                    let mut p = pt(q.tick, v);
                    if c == MINT {
                        p.z += 0.024;
                    }
                    b.beads.push((p, if c == MINT { 0.014 } else { 0.023 }, c))
                }
            }
        }
        // Preserve the actual sampled abscissa. With overlapping markers the
        // group buttons disambiguate the record instead of picking an arbitrary one.
        let mut targets = Vec::<Vec3>::new();
        for (n, item) in r.samples.iter().enumerate() {
            if r.forecast(item.tick, key) || r.withhold(key) {
                continue;
            }
            if let Some(v) = value(item, key, u) {
                let q = pt(item.tick, v) + Vec3::Z * 0.074;
                if targets.iter().all(|other| q.distance(*other) > 0.14) {
                    targets.push(q);
                    b.tiles.push(Tile {
                        at: q,
                        width: 0.096,
                        height: 0.096,
                        text: String::new(),
                        action: Some(Chart(8 + n as u8)),
                        color: if n == view.sample { WHITE } else { MINT },
                    });
                }
            }
        }
        if r.forecast(row.tick, key) {
            b.lines
                .push((pos - Vec3::X * 0.025, pos + Vec3::X * 0.025, GOLD));
        } else {
            b.beads.push((pos + Vec3::Z * 0.04, 0.021, WHITE));
        }
        for (v, h) in [(high, 0.55), (low, -0.18)] {
            tile(b, -1.37, h, 0.4, fmt(v), None, WHITE);
        }
        tile(
            b,
            0.,
            0.77,
            2.99,
            format!(
                "{key}  {symbol}    0 – {} {unit}    {}",
                fmt(s.time(max_t)),
                if r.forecast(row.tick, key) {
                    "金线为预测 · 缺实测"
                } else {
                    "仅显示采样点"
                }
            ),
            None,
            WHITE,
        );
        tile(
            b,
            0.,
            -0.367,
            2.99,
            format!(
                "B #{}   {} {unit}   {} {symbol}    第 {} / {} 组",
                row.seq,
                fmt(s.time(row.tick)),
                fmt(*y),
                view.sample + 1,
                r.samples.len()
            ),
            None,
            MINT,
        );
        let cmp = a.and_then(|x| {
            x.samples
                .iter()
                .rev()
                .filter(|q| {
                    q.tick == row.tick && !x.forecast(q.tick, key) && !r.forecast(row.tick, key)
                })
                .find_map(|q| value(q, key, u).map(|v| (q.seq, v)))
        });
        let line = match (a, cmp) {
            (None, _) => "保留 A 后只改一个条件，再于同一时刻采样".into(),
            (Some(_), None) => "A 同刻同单位缺测，图表只列已采样值".into(),
            (Some(x), Some((seq, v))) => {
                let n = x
                    .params
                    .iter()
                    .zip(&r.params)
                    .enumerate()
                    .filter(|(j, (v, w))| v != w && !(self.index == 48 && *j == 3))
                    .count();
                format!(
                    "A #{seq}  {} {symbol}     B − A  {} {symbol}    {}",
                    fmt(v),
                    fmt(*y - v),
                    if n > 1 {
                        "多量改变，不能归因"
                    } else if n == 0 {
                        "条件相同"
                    } else {
                        "单量对照"
                    }
                )
            }
        };
        tile(b, 0., -0.515, 3., line, None, GOLD);
        let note = match r.predictions.first() {
            Some((t, v)) if *t <= row.tick && view.channel == 0 => {
                let prediction = |v: i8| match v {
                    -1 => "减小",
                    1 => "增大",
                    _ => "不变",
                };
                let change = r
                    .predictions
                    .iter()
                    .rev()
                    .find(|(k, _)| *k <= row.tick)
                    .unwrap()
                    .1;
                format!(
                    "首通道预测  {}   此时修订  {}   请用对照检验",
                    prediction(*v),
                    prediction(change)
                )
            }
            _ => s.limit.to_string(),
        };
        tile(b, 0., -0.663, 3., note, None, WHITE);
        for (j, title) in ["上一组", "下一组", "换通道", "定位这一刻"]
            .iter()
            .enumerate()
        {
            tile(
                b,
                j as f32 * 0.745 - 1.117,
                -0.894,
                0.69,
                *title,
                Some(Chart(j as u8 + 2)),
                BLUE,
            );
        }
    }
}
