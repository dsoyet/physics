#[path = "astro.rs"]
mod astro;
#[path = "electromagnetism.rs"]
mod electromagnetism;
#[path = "fluids.rs"]
mod fluids;
#[path = "matter.rs"]
mod matter;
#[path = "mechanics.rs"]
mod mechanics;
#[path = "optics.rs"]
mod optics;
#[path = "particles.rs"]
mod particles;
#[path = "plot.rs"]
mod plot;
#[path = "quantum.rs"]
mod quantum;
#[path = "quantum_optics.rs"]
mod quantum_optics;
#[path = "relativity.rs"]
mod relativity;
#[path = "rig.rs"]
mod rig;
#[path = "thermal.rs"]
mod thermal;
#[path = "waves.rs"]
mod waves;
use super::{Lab, Source, Target, Work};
use glam::{Vec3, vec3};
use model::lab::{BLUE, CATALOG, Frame, GOLD, MINT, PINK, Recipe, WHITE, lookup};
use protocol::{Board, Panel, Panel::*, Tile};
use std::collections::BTreeMap;
const DOMAINS: [&str; 12] = [
    "经典力学",
    "波与声",
    "经典光学",
    "电磁场",
    "热力学",
    "流体",
    "量子力学",
    "量子光学",
    "相对论",
    "凝聚态",
    "粒子与场",
    "天体物理",
];

#[derive(Default)]
pub(crate) struct Gallery {
    histograms: [Option<Recipe>; 3],
    // Instrument memory for sweeps through separately prepared conditions.
    // Always retain measured run identities, never recompute a prior point
    // using the active slider setting.
    pub(super) sweep: BTreeMap<usize, Vec<(i64, Recipe)>>,
    pub index: usize,
    domain: usize,
    pub menu: bool,
    pub(super) lesson: bool,
    stored: std::collections::BTreeSet<usize>,
    visited: bool,
    search: bool,
    page: usize,
    query: String,
    pub playing: bool,
    pub repeat: bool,
    pub basic_grid: bool,
    graph: Option<plot::Plot>,
    pub(super) pin: Option<(u64, usize, usize)>,
    cycles: u64,
    slow: bool,
    station_speed: BTreeMap<usize, bool>,
    reduced: bool,
    palette: bool,
    dark: bool,
    spin: f32,
    pub cursor: Option<u64>,
    accumulator: u64,
    selected: usize,
    read_page: usize,
    help: bool,
    pub runs: BTreeMap<usize, Recipe>,
    pub(crate) comparisons: BTreeMap<usize, Recipe>,
    pub frame: Frame,
    pub(super) probe: u16,
    pub(crate) mounted: u32,
    pub(crate) drawing: Vec<Vec3>,
    pub(crate) crank: Option<Vec3>,
    pub(crate) fitting: Option<(u8, f32)>,
    previewing: bool,
    #[cfg(test)]
    pub preview: Option<(u64, Vec<f64>, Frame)>,
    watch: Option<u64>,
    stopwatch: f64,
    energy: bool,
    pub hidden: bool,
    fit: Vec<(f64, f64, f64)>,
}
fn fmt(v: f64) -> String {
    if v != 0. && !(0.001..10000.).contains(&v.abs()) {
        format!("{v:.4e}")
    } else {
        format!("{v:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}
fn tile(
    b: &mut Board,
    x: f32,
    y: f32,
    w: f32,
    text: impl Into<String>,
    action: Option<Panel>,
    color: u32,
) {
    b.tiles.push(Tile {
        at: vec3(x, y, 0.09),
        width: w,
        height: if action.is_some() { 0.117 } else { 0.109 },
        text: text.into(),
        action,
        color,
    });
}
// Changing an instrument re-evaluates the existing physical prefix.
fn readout_only(id: &str, j: usize) -> bool {
    matches!(
        (id, j),
        ("QM-01", 3)
            | ("THM-04", 0)
            | ("THM-05", 1)
            | ("THM-06", 2)
            | ("THM-08", 2)
            | ("FLU-03", 3)
            | ("FLU-06", 2 | 3)
            | ("FLU-07", 1)
            | ("FLU-08", 2)
            | ("AST-04", 1 | 2)
            | ("HEP-05", 1..=3)
            | ("QO-01", 2)
            | ("QO-08" | "QO-02", 1)
            | ("QO-05", 1 | 2)
    )
}
/// Project a hand-drawn stroke onto one of EM-03's two calibrated paths.
/// Both ends and the interior must be traced, and the maximum deviation is
/// bounded. The integrator uses only the snapped, nonsingular guide curve.
pub(super) fn trace_path(points: &[Vec3]) -> Option<i32> {
    if points.len() < 6 || points.windows(2).any(|s| s[1].distance(s[0]) > 0.235) {
        return None;
    }
    let start = points.first()?;
    let span = 0.88 * 0.79 * 1.4;
    if (points.last()? - *start - Vec3::X * span).length() > 0.082 {
        return None;
    }
    (0..=1).find(|mode| {
        points.iter().all(|p| {
            let v = *p - *start;
            let u = v.x / span;
            (-0.07..=1.07).contains(&u)
                && (v.y - (*mode as f32) * 0.88 * 0.79 * 0.36 * (std::f32::consts::PI * u).sin())
                    .abs()
                    < 0.091
        })
    })
}
impl Gallery {
    pub(super) fn start(dir: &std::path::Path, demo: bool) -> Self {
        let mut g = Self {
            menu: !demo,
            ..Default::default()
        };
        if let Ok(files) = dir.join("runs").read_dir() {
            for entry in files.flatten() {
                let name = entry.file_name();
                if let Some(i) = CATALOG.iter().position(|(id, _)| {
                    name == std::ffi::OsStr::new(&format!(
                        "{}.json",
                        if *id == "MEC-01" { "recent" } else { id }
                    ))
                }) {
                    g.stored.insert(i);
                }
            }
        }
        g
    }
    pub fn reset_watch(&mut self) {
        self.watch = None;
        self.stopwatch = 0.;
    }
    fn matches(&self) -> Vec<usize> {
        CATALOG
            .iter()
            .enumerate()
            .filter(|(i, (id, title))| {
                if self.search {
                    title.contains(&self.query) || id.contains(&self.query)
                } else {
                    i / 8 == self.domain
                }
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn keys(&self) -> Vec<char> {
        let mut keys = vec![];
        for i in self.matches() {
            for s in [CATALOG[i].0, CATALOG[i].1] {
                let mut rest = s;
                while let Some((_, end)) = rest.split_once(&self.query) {
                    let Some(c) = end.chars().next() else { break };
                    if !keys.contains(&c) {
                        keys.push(c)
                    }
                    rest = &end[c.len_utf8()..];
                }
            }
        }
        keys.sort();
        keys
    }
    fn catalog(&self, b: &mut Board) {
        tile(
            b,
            0.,
            1.04,
            3.0,
            "实验目录  ·  12 个领域  ·  96 个实验",
            None,
            WHITE,
        );
        b.tiles.last_mut().unwrap().height = 0.16;
        if !self.search {
            tile(
                b,
                0.,
                0.39,
                2.0,
                format!("{}  /  8 个实验", DOMAINS[self.domain]),
                None,
                MINT,
            );
        }
        let found = self.matches();
        if self.search {
            let keys = self.keys();
            tile(
                b,
                -0.8,
                0.76,
                1.48,
                format!("查找  {}    {} 项", self.query, found.len()),
                None,
                MINT,
            );
            for (j, (k, label)) in [(Back, "退格"), (Clear, "清空"), (Page, "换页")]
                .into_iter()
                .enumerate()
            {
                tile(b, 0.27 + j as f32 * 0.51, 0.76, 0.47, label, Some(k), BLUE);
            }
            for (j, &c) in keys
                .iter()
                .skip((self.page % keys.len().div_ceil(30).max(1)) * 30)
                .take(30)
                .enumerate()
            {
                tile(
                    b,
                    -1.45 + (j % 15) as f32 * 0.207,
                    0.57 - (j / 15) as f32 * 0.15,
                    0.185,
                    c.to_string(),
                    Some(Key(c)),
                    GOLD,
                );
            }
        } else {
            for (i, name) in DOMAINS.iter().enumerate() {
                tile(
                    b,
                    -1.30 + (i % 6) as f32 * 0.52,
                    0.74 - (i / 6) as f32 * 0.17,
                    0.49,
                    format!("{}{} 8", if self.domain == i { "▶ " } else { "" }, name),
                    Some(Domain(i)),
                    if self.domain == i { GOLD } else { BLUE },
                );
            }
        }
        for (j, &i) in found
            .iter()
            .skip((self.page % found.len().div_ceil(8).max(1)) * 8)
            .take(8)
            .enumerate()
        {
            let (id, title) = CATALOG[i];
            let live = if i == 0 {
                self.visited
            } else {
                self.runs.contains_key(&i)
            };
            let disk = !live && self.stored.contains(&i);
            let saved = live || disk;
            tile(
                b,
                if j % 2 == 0 { -0.79 } else { 0.79 },
                0.22 - (j / 2) as f32 * 0.20,
                1.53,
                format!(
                    "{id}    {title}{}",
                    if live {
                        " · 继续"
                    } else if disk {
                        " · 有存档"
                    } else {
                        ""
                    }
                ),
                Some(Open(i)),
                if saved { GOLD } else { WHITE },
            );
        }
        if found.is_empty() {
            tile(b, 0., 0., 1.4, "没有匹配 · 清空查找", Some(Clear), GOLD);
        }
        tile(
            b,
            0.,
            -0.61,
            3.,
            if self.search {
                "选择下一个字或编号  /  换页浏览字符与结果"
            } else {
                "每个领域 8 项  /  选题继续  /  有存档可进入后恢复"
            },
            None,
            BLUE,
        );
        tile(
            b,
            -1.,
            -0.82,
            0.9,
            if self.search {
                "返回领域"
            } else {
                "按中文名或编号查找"
            },
            Some(Search),
            MINT,
        );
        tile(
            b,
            0.,
            -0.82,
            0.9,
            "三站课  ·  从水波开始",
            Some(OpenLesson),
            GOLD,
        );
        tile(b, 1., -0.82, 0.9, "退出应用", Some(Exit), PINK);
    }
    pub fn refresh(&mut self) -> bool {
        if self.index == 0 || self.menu {
            return true;
        }
        let r = &self.runs[&self.index];
        if let Ok(f) = r.frame(self.cursor.unwrap_or(r.tick)) {
            self.frame = f;
            true
        } else {
            false
        }
    }
    pub fn advance(&mut self, ns: u64) -> bool {
        if self.menu || !self.playing || self.index == 0 {
            return true;
        }
        let r = self.runs.get_mut(&self.index).unwrap();
        let end = r.clock.1;
        let scale = if self.slow { 4 } else { 1 };
        self.accumulator += ns * end * (4 / scale);
        let delta = self.accumulator / 40_000_000_000;
        self.accumulator %= 40_000_000_000;
        if delta == 0 {
            return true;
        }
        let old = r.tick;
        if self.repeat && old == end {
            self.cycles += 1;
            r.tick = delta.min(end);
        } else {
            r.tick = (old + delta).min(end);
        }
        if r.tick == end && !self.repeat {
            self.playing = false
        }
        if !self.refresh() {
            self.runs.get_mut(&self.index).unwrap().tick = old;
            self.playing = false;
            return false;
        }
        true
    }
    pub fn restore_pair(&mut self, r: Recipe, a: Option<Box<Recipe>>) {
        if let Ok(i) = r.index() {
            self.comparisons.remove(&i);
            if let Some(a) = a {
                self.comparisons.insert(i, *a);
            }
        }
        self.loaded(r);
    }
    pub fn loaded(&mut self, r: Recipe) {
        if let Ok(i) = r.index() {
            self.runs.insert(i, r);
            if self.index == i {
                self.cursor = None;
                self.playing = false;
                self.refresh();
            }
        }
    }
    fn enter(&mut self, i: usize, id: u64) -> bool {
        if i != 0 && !self.runs.contains_key(&i) {
            let Some(r) = Recipe::new(
                i,
                id,
                if cfg!(feature = "scripted") {
                    Source::Script
                } else {
                    if cfg!(test) {
                        Source::Headless
                    } else {
                        Source::Manual
                    }
                },
            ) else {
                return false;
            };
            if r.frame(0).is_err() {
                return false;
            }
            self.runs.insert(i, r);
        }
        self.station_speed.insert(self.index, self.slow);
        self.slow = self.station_speed.get(&i).copied().unwrap_or(self.reduced);
        self.graph = None;
        self.pin = None;
        self.repeat = false;
        self.cycles = 0;
        self.domain = i / 8;
        self.index = i;
        self.cursor = None;
        self.accumulator = 0;
        self.playing = false;
        self.selected = 0;
        self.read_page = 0;
        self.help = false;
        self.menu = false;
        self.visited |= i == 0;
        self.probe = 0;
        self.mounted = 0;
        self.fitting = None;
        self.drawing.clear();
        self.crank = None;
        self.spin = 0.;
        self.refresh()
    }
    fn bench(&self, b: &mut Board, msg: &str) {
        let i = self.index;
        let (id, name) = CATALOG[i];
        let (s, _) = lookup(i).unwrap();
        let r = &self.runs[&i];
        let tick = self.cursor.unwrap_or(r.tick);
        let a = self.comparisons.get(&i);
        if i == 8 && !self.basic_grid {
            b.wave = Some((
                r.run_id,
                tick,
                [
                    r.params[0] as f32,
                    r.params[1] as f32,
                    r.params[2] as f32,
                    r.params[5] as f32,
                    s.time(tick) as f32,
                    self.spin,
                ],
            ));
        }
        if self.playing && self.repeat {
            b.demo_tick = Some((i, self.cycles * s.ticks() + tick))
        }
        let time = fmt(s.time(tick));
        let unit = r.display_unit();
        let status = if self.cursor.is_some() {
            "回看"
        } else if self.playing {
            "运行"
        } else {
            "暂停"
        };
        tile(b, -0.42, 0.97, 2.37, format!("{id}    {name}"), None, WHITE);
        tile(
            b,
            1.17,
            0.97,
            0.94,
            format!("{status}   {time} {unit}"),
            None,
            MINT,
        );
        tile(
            b,
            0.,
            0.83,
            3.16,
            if msg.is_empty() { s.question } else { msg },
            None,
            GOLD,
        );
        let f = &self.frame;
        let drawn = match i {
            1..=7 => mechanics::draw(self, b),
            8..=15 => waves::draw(self, b),
            16..=23 | 48 => optics::draw(self, b),
            24..=31 => electromagnetism::draw(self, b),
            32..=39 => thermal::draw(self, b),
            40..=47 => fluids::draw(self, b),
            49..=55 => quantum::draw(self, b),
            56..=63 => quantum_optics::draw(self, b),
            64..=71 => relativity::draw(self, b),
            72..=79 => matter::draw(self, b),
            80..=87 => particles::draw(self, b),
            88..=95 => astro::draw(self, b),
            _ => false,
        };
        debug_assert!(drawn, "missing apparatus {id}");
        let blind = i == 59 && self.probe == 1;
        let uncoupled = matches!(i, 15 | 16 | 22 | 23)
            && (self.mounted & 3 != 0 || self.fitting.is_some())
            || i == 64 && (self.mounted & 2 != 0 || self.fitting.is_some_and(|(id, _)| id == 1));
        for (j, d) in s.params.iter().take(8).enumerate() {
            if blind && matches!(j, 2 | 3) {
                continue;
            }
            tile(
                b,
                1.08,
                0.665 - j as f32 * 0.133,
                1.1,
                if i == 88 && j < 2 && r.params[2] == 0. {
                    format!("{} · 揭开后读数", d.name)
                } else if i == 2 && j == 1 {
                    if r.params[j] == 0. {
                        "原芯 · 甲球 丙环"
                    } else {
                        "换芯 · 甲环 丙球"
                    }
                    .to_owned()
                } else {
                    format!(
                        "{}   {} {}",
                        d.name,
                        fmt(r.params[j]),
                        if d.unit == "1" { "" } else { d.unit }
                    )
                },
                Some(Parameter(j)),
                if j == self.selected { GOLD } else { BLUE },
            );
        }
        let public;
        let readings = if blind || uncoupled {
            &[][..]
        } else if i == 88 && r.params[2] == 0. {
            public = f
                .readings
                .iter()
                .copied()
                .filter(|(k, _, _)| !r.withhold(k))
                .collect::<Vec<_>>();
            &public[..]
        } else {
            &f.readings[..]
        };
        let compare = a
            .filter(|old| old.tick >= tick)
            .and_then(|old| old.frame(tick).ok());
        if let Some(at) = self.cursor {
            // Complete prefixes, including stochastic experiments. The ruler
            // refers to the same tick used by the instrument snapshot above.
            // Stay inside the space between the caption and the course button
            // (x >= 0.26 at z=0.24), including marker widths and stereo parallax.
            let mark = |n: u64| {
                vec3(
                    -1.165 + 1.285 * n as f32 / r.tick.max(1) as f32,
                    -1.137,
                    0.21,
                )
            };
            b.lines.push((mark(0), mark(r.tick.max(1)), BLUE));
            for s in &r.samples {
                let p = mark(s.tick);
                b.lines
                    .push((p - Vec3::Y * 0.033, p + Vec3::Y * 0.033, GOLD));
            }
            b.beads.push((mark(at) + Vec3::Z * 0.009, 0.018, MINT));
            tile(b, -1.45, -1.132, 0.29, "回看轴", None, WHITE);
        }
        let mut info = f.note.to_owned();
        if let Some(old) = a {
            let changed: Vec<_> = s
                .params
                .iter()
                .enumerate()
                .filter(|(j, _)| old.params[*j] != r.params[*j] && !(i == 48 && *j == 3))
                .map(|(_, d)| d.name)
                .collect();
            info = format!(
                "A/B 模型  {}  {}",
                changed.join("、"),
                if changed.len() > 1 {
                    "多量改变，无法单独归因"
                } else if compare.is_none() {
                    "A 此刻缺测"
                } else {
                    "按同一时刻或试次对齐"
                }
            );
        }
        let page = self.read_page % readings.len().div_ceil(3).max(1);
        for (j, &(k, v, u)) in readings.iter().skip(page * 3).take(3).enumerate() {
            let other = compare
                .as_ref()
                .filter(|_| a.is_none_or(|old| !old.withhold(k)))
                .and_then(|f| f.readings.iter().find(|x| x.0 == k && x.2 == u))
                .map(|x| format!("A {} / B ", fmt(x.1)))
                .unwrap_or_default();
            tile(
                b,
                -1.06 + j as f32 * 1.06,
                -0.59,
                1.02,
                format!(
                    "{}{k}  {other}{} {}",
                    if i == 56 && r.params[2] > 0.5 && k.starts_with("双光子") {
                        "模拟分流 · "
                    } else if r.forecast(tick, k) {
                        "预测"
                    } else if i == 60 && k.starts_with("保真") {
                        "条件模型"
                    } else {
                        ""
                    },
                    fmt(v),
                    if u == "1" { "" } else { u }
                ),
                None,
                MINT,
            );
            // On deep benches mount the readout in front of the projecting
            // hardware. Preserve the seated angular position and text size.
            if matches!(i, 1 | 8 | 9 | 10 | 40 | 44 | 45 | 46 | 51) {
                let eye = vec3(0., 0.10 / 0.62, 1.25 / 0.62);
                let meter = b.tiles.last_mut().unwrap();
                let ratio = (eye.z - 0.60) / (eye.z - meter.at.z);
                meter.at = eye + (meter.at - eye) * ratio;
                meter.height *= ratio;
                meter.width *= ratio;
                // Keep the text clear of bright bench surfaces in either eye.
                let at = meter.at - Vec3::Z * 0.004;
                let x = Vec3::X * (meter.width * 0.5);
                let y = Vec3::Y * (meter.height * 0.46);
                let [a, b0, c, d] = [at - x - y, at + x - y, at + x + y, at - x + y];
                b.faces.push(([a, b0, c], 0x10243b));
                b.faces.push(([a, c, d], 0x10243b));
            }
        }
        if self.help {
            info = match r.samples.last().and_then(|c| {
                c.readings
                    .iter()
                    .find(|(k, _, _)| !r.forecast(c.tick, k) && !r.withhold(k))
                    .map(|v| (c, v))
            }) {
                Some((c, (k, v, u))) => format!(
                    "本地提示  #{}  {} {} {} · 仅凭一点不能归因。{} ",
                    c.seq,
                    k,
                    fmt(*v),
                    u,
                    s.limit
                ),
                None => format!("证据不足，请先采样  /  {}", s.limit),
            };
        }
        if info.is_empty() {
            info = format!(
                "模拟数据 · 已采 {} 组  /  选圆环或右侧参数，增减建立新分支",
                r.samples.len()
            )
        }
        // Screened or singular samples must retain their physical explanation
        // even when comparison or help text is also present.
        if !f.note.is_empty() && (a.is_some() || self.help) {
            info = format!("{}  /  {info}", f.note);
        }
        if uncoupled {
            info = "装配中 · 测量已停用 · 现有样本保留".into();
        }
        if blind {
            info = "只看甲端的单侧频率 · 先猜乙端选择，再揭示双端配对".into();
        }
        tile(b, 0., -0.705, 3.18, info, None, BLUE);
        let buttons = [
            (
                Next,
                if self.lesson {
                    "三站轮换"
                } else {
                    "下一项"
                },
            ),
            (Change(-1), "− 减少"),
            (Change(1), "+ 增加"),
            (Run, if self.playing { "暂停" } else { "播放" }),
            (Advance, "单步"),
            (Rewind, "回看"),
            (Slow, if self.slow { "慢放 ×¼" } else { "常速" }),
            (Reset, "复位"),
            (Sample, "采样"),
            (More, "翻读数"),
            (Compare, if a.is_some() { "移除 A" } else { "保留 A" }),
            (Save, "保存导出"),
            (Load, "恢复"),
            (
                Help,
                if self.help {
                    "关闭提示"
                } else {
                    "证据提示"
                },
            ),
            (Rotate, "旋转"),
            (
                Previous,
                if self.lesson {
                    "上一站"
                } else {
                    "上一项"
                },
            ),
        ];
        for (j, (k, label)) in buttons.into_iter().enumerate() {
            tile(
                b,
                -1.40 + (j % 8) as f32 * 0.4,
                -0.848 - (j / 8) as f32 * 0.145,
                0.38,
                label,
                Some(k),
                if matches!(k, Run | Sample | Menu) {
                    MINT
                } else {
                    WHITE
                },
            );
        }
        for (j, k) in [Guess(-1), Guess(0), Guess(1), Palette, Motion]
            .into_iter()
            .enumerate()
        {
            tile(
                b,
                -1.55,
                0.54 - j as f32 * 0.19,
                0.22,
                ["猜减", "不变", "猜增", "色板", "减动"][j],
                Some(k),
                GOLD,
            );
        }
    }
}
impl Lab {
    pub(crate) fn rebuild(&mut self) {
        // Preview the same solver on a temporary parameter set. Never sample or
        // change the run, its tick, or the A reference while the hand is held.
        let g = &mut self.gallery;
        #[cfg(test)]
        {
            g.preview = None;
        }
        let mut original = None;
        let mut prior = None;
        if !g.menu && g.index > 0 && self.controls.edits().any(|(_, steps)| steps != 0) {
            let r = g.runs.get_mut(&g.index).unwrap();
            let defs = &lookup(g.index).unwrap().0.params;
            original = Some((r.params.clone(), r.tick, g.cursor));
            for (j, n) in self.controls.edits() {
                let d = &defs[j];
                r.params[j] = d.detent(r.params[j], n);
            }
            // Preparing a different experiment is a new run at rest.
            // Readout-only changes preserve the measured prefix.
            if !self
                .controls
                .edits()
                .all(|(j, _)| readout_only(&r.experiment, j))
            {
                r.tick = 0;
                g.cursor = None;
            }
            if let Ok(frame) = r.frame(g.cursor.unwrap_or(r.tick)) {
                #[cfg(test)]
                {
                    g.preview = Some((g.cursor.unwrap_or(r.tick), r.params.clone(), frame.clone()));
                }
                g.previewing = true;
                prior = Some(std::mem::replace(&mut g.frame, frame));
            } else {
                (r.params, r.tick, g.cursor) = original.take().unwrap();
            }
        }
        if let Some((id, u)) = g.fitting
            && g.index == 34
            && (8..=11).contains(&id)
            && original.is_none()
            && let Some(r) = g.runs.get_mut(&34)
        {
            let at = (r.tick + (u * 300.).round() as u64).min(r.clock.1);
            if let Ok(frame) = r.frame(at) {
                original = Some((r.params.clone(), r.tick, g.cursor));
                r.tick = at;
                g.cursor = None;
                #[cfg(test)]
                {
                    g.preview = Some((r.tick, r.params.clone(), frame.clone()));
                }
                g.previewing = true;
                prior = Some(std::mem::replace(&mut g.frame, frame));
            }
        }
        let g = &self.gallery;
        let mut b = Board {
            hide_gravity: g.hidden,
            replace: g.menu || g.index != 0,
            ..Board::default()
        };
        if g.menu {
            g.catalog(&mut b)
        } else if g.index != 0 {
            g.bench(
                &mut b,
                if self.now < self.deadline {
                    &self.message
                } else {
                    ""
                },
            );
            if g.index == 32 && g.probe == 2 && g.graph.is_none() {
                thermal::hand_cloud(&mut b, &g.frame, self.controls.ray);
            }
        } else {
            let t = self.exp.track();
            tile(&mut b, 0.42, 1.26, 0.41, "上一项", Some(Previous), BLUE);
            tile(&mut b, 0.88, 1.26, 0.41, "下一项", Some(Next), BLUE);
            let watch = if let Some(start) = g.watch {
                format!(
                    "停表 {:.2}",
                    self.exp
                        .b
                        .as_ref()
                        .map_or(0, |r| r.track(None).now.tick)
                        .saturating_sub(start) as f64
                        / protocol::HZ as f64
                )
            } else {
                format!("秒表 {:.2}", g.stopwatch)
            };
            for (j, (k, title)) in [
                (Watch, watch.as_str()),
                (Energy, "能量"),
                (Fit, "收集拟合"),
                (
                    Hide,
                    if g.hidden {
                        "揭示重力"
                    } else {
                        "隐藏重力"
                    },
                ),
            ]
            .into_iter()
            .enumerate()
            {
                tile(
                    &mut b,
                    -1.35 + j as f32 * 0.45,
                    1.11,
                    0.42,
                    title,
                    Some(k),
                    BLUE,
                );
            }
            if g.energy {
                let ke = 0.5 * (t.params.length_m * t.now.omega).powi(2);
                let pe = t.params.gravity_m_s2 * t.params.length_m * (1. - t.now.theta.cos());
                tile(
                    &mut b,
                    0.98,
                    1.11,
                    1.25,
                    format!("左 动能 {ke:.5} J  /  右 势能 {pe:.5} J"),
                    None,
                    MINT,
                );
                if let Some((time, kinetic)) = model::turning_event(t) {
                    tile(
                        &mut b,
                        -0.665,
                        -1.119,
                        1.34,
                        format!("折返插值 {time:.5} s · 动能 {kinetic:.6} J"),
                        None,
                        GOLD,
                    );
                    b.tiles.last_mut().unwrap().at.z = 0.24;
                }
                for (j, v) in [ke, pe].iter().enumerate() {
                    let p = vec3(-1.28 + j as f32 * 0.06, -0.5, 0.05);
                    b.lines.push((
                        p,
                        p + Vec3::Y * (*v / (ke + pe).max(1e-15)) as f32 * 0.5,
                        if j == 0 { MINT } else { GOLD },
                    ));
                }
            }
            for &(l, t2, _) in &g.fit {
                b.beads.push((
                    vec3(-1.3 + l as f32 * 0.32, 0.19 + t2 as f32 * 0.02, 0.12),
                    0.018,
                    MINT,
                ));
            }
            if !g.fit.is_empty() {
                tile(&mut b, -1.15, 0.12, 0.4, "T²(s²) / L(m)", None, BLUE);
            }
        }
        if g.menu {
            for (j, (k, title, active)) in [
                (Haptics, "触觉", self.haptics),
                (Theme, "深色", g.dark),
                (Hands, "裸手", self.hands_enabled),
                (Background, "透视", self.background),
            ]
            .into_iter()
            .enumerate()
            {
                if j >= 2 && !cfg!(feature = "enhanced") {
                    continue;
                }
                tile(
                    &mut b,
                    -1.36 + j as f32 * 0.46,
                    -1.01,
                    0.43,
                    format!("{title} {}", if active { "开" } else { "关" }),
                    Some(k),
                    if active { GOLD } else { BLUE },
                );
            }
        }
        if g.dark {
            for t in &mut b.tiles {
                if t.color == WHITE {
                    t.color = 0xb6c8eb
                }
            }
        }
        self.theme_tiles(&mut b);
        if g.menu && b.tiles.iter().any(|t| t.action == Some(Quality(6))) {
            tile(
                &mut b,
                -0.54,
                1.15,
                0.95,
                if self.stereo {
                    "请求多视图"
                } else {
                    "逐眼绘制"
                },
                Some(Stereo),
                BLUE,
            );
            tile(
                &mut b,
                0.54,
                1.15,
                0.73,
                format!("固定中心 {}", self.focus),
                Some(Focus),
                GOLD,
            );
        }
        if !g.menu && g.index > 0 {
            tile(&mut b, 1.10, 1.12, 0.86, "快进 1/4 程", Some(Skip), BLUE);
            tile(&mut b, 0., 1.12, 1.12, "测量图与对照", Some(Chart(0)), GOLD);
            g.pin_label(&mut b);
        }
        self.mentor_tiles(&mut b);
        if g.graph.is_some() && !g.menu {
            g.plot(&mut b);
        }
        self.course_tiles(&mut b);
        if !g.menu && g.index == 59 && g.probe == 1 {
            b.tiles
                .retain(|t| !matches!(t.action, Some(Chart(_) | Help | More | Change(_))));
        }
        if !g.menu {
            tile(
                &mut b,
                -0.23,
                1.26,
                0.78,
                if g.lesson {
                    "退出课程 · 实验目录"
                } else {
                    "实验目录"
                },
                Some(Menu),
                GOLD,
            );
            if g.lesson {
                let station = match g.index {
                    8 => 1,
                    16 => 2,
                    _ => 3,
                };
                tile(
                    &mut b,
                    0.75,
                    1.26,
                    1.1,
                    format!("三站课  {station} / 3"),
                    None,
                    MINT,
                );
            }
            if g.stored.contains(&g.index)
                && b.tiles.iter().any(|t| t.action == Some(Menu))
                && !g.lesson
                && (g.index != 0 || self.exp.b.is_none())
            {
                tile(
                    &mut b,
                    1.36,
                    1.26,
                    0.46,
                    "恢复存档",
                    Some(Resume(g.index)),
                    GOLD,
                );
            }
        }
        if let Some((params, tick, cursor)) = original {
            let g = &mut self.gallery;
            let r = g.runs.get_mut(&g.index).unwrap();
            (r.params, r.tick, g.cursor) = (params, tick, cursor);
            g.frame = prior.unwrap();
            g.previewing = false;
            if let Some((_, end)) = self.controls.ray {
                for (j, _) in self.controls.edits() {
                    if let Some(t) = b.tiles.iter().find(|t| t.action == Some(Handle(j))) {
                        let start = t.at;
                        for n in (0..10).step_by(2) {
                            b.lines.push((
                                start.lerp(end, n as f32 / 10.),
                                start.lerp(end, (n + 1) as f32 / 10.),
                                GOLD,
                            ));
                        }
                    }
                }
            }
        }
        self.gallery.crank = if self.gallery.index == 30 && !self.gallery.menu {
            Some(vec3(-0.46, 0.08, -0.08) + 0.88 * vec3(-0.664, 0.121, 0.375))
        } else {
            None
        };
        self.board = b;
    }
    pub(crate) fn panel(&mut self, k: Panel) {
        self.next_id += 1;
        let id = self.next_id;
        let g = &mut self.gallery;
        let i = g.index;
        if !matches!(k, Open(_)) {
            g.repeat = false;
        }
        self.deadline = 0;
        if matches!(i, 16 | 22 | 23)
            && g.mounted & 3 != 0
            && matches!(k, Run | Advance | Skip | Sample)
        {
            self.say("当前为装配或失效示意，请先复原光路");
            return;
        }
        if i == 64 && g.mounted & 2 != 0 && matches!(k, Run | Advance | Skip | Sample) {
            self.say("插回光脉冲再发射");
            return;
        }
        if i == 15 && g.mounted & 1 != 0 && matches!(k, Run | Advance | Skip | Sample) {
            self.say("八元组件已取下，装回刻度架再采样");
            return;
        }
        if i == 56
            && matches!(
                k,
                Run | Advance
                    | Rewind
                    | Skip
                    | Change(_)
                    | Load
                    | Reset
                    | Locate(_)
                    | Probe(5602..=5604)
            )
        {
            g.mounted &= !(1 << 2);
        }
        if i == 48 && matches!(k, Change(_) | Compare) {
            optics::remember(g);
        }
        match k {
            Probe(n @ 2001..=2032) if !g.menu && i == 20 => {
                if let Some((_, saved)) = g
                    .sweep
                    .get(&20)
                    .and_then(|points| points.get((n - 2001) as usize))
                {
                    let mut view = saved.clone();
                    view.parent = Some((saved.run_id, saved.tick));
                    view.run_id = id;
                    g.cursor = Some(saved.tick);
                    g.runs.insert(i, view);
                    g.playing = false;
                    g.refresh();
                    g.probe = n;
                }
            }
            Probe(n @ (5600 | 5601)) if !g.menu && i == 56 => {
                let low = if g.mounted & 1 == 0 { -300 } else { -100 };
                let high = if g.mounted & 2 == 0 { 300 } else { 100 };
                let current = g.runs[&i].params[0] as i32;
                let next = if n == 5600 {
                    low
                } else {
                    (current + 10).max(low)
                };
                g.playing = false;
                if next > high {
                    self.say("已到扫描上限，未更改");
                } else {
                    if current != next {
                        self.panel(Parameter(0));
                        self.panel(Change((next - current) / 10));
                    }
                    self.gallery.probe = 5640;
                }
            }
            Probe(n @ 5700..=5891) if !g.menu && i == 56 => {
                if g.sweep
                    .get(&i)
                    .is_some_and(|s| s.len() > (n - 5700) as usize)
                {
                    g.playing = false;
                    g.probe = n;
                    g.mounted &= !(1 << 3);
                }
            }
            Probe(n @ 1..=30) if !g.menu && i == 84 => {
                let run = &g.runs[&84];
                let tick = g.cursor.unwrap_or(run.tick);
                let ids = model::lab::hep::members(&run.params, run.seed, tick, n as usize - 1);
                if ids.is_empty() {
                    self.say("此箱未入选事例");
                    return;
                }
                let pos = if g.probe == n {
                    ids.iter()
                        .position(|&id| id == run.params[3] as u64)
                        .map_or(0, |x| (x + 1) % ids.len())
                } else {
                    0
                };
                let value = ids[pos] as f64;
                let delta = (value - run.params[3]) as i32;
                g.playing = false;
                if delta != 0 {
                    self.panel(Parameter(3));
                    self.panel(Change(delta));
                }
                self.gallery.probe = n;
                self.say(format!(
                    "箱 {n} · 第 {} / {} 对 · 再选查看下一对",
                    pos + 1,
                    ids.len()
                ));
            }
            Probe(n @ 101..=102) if !g.menu && i == 79 => {
                let delta = i32::from(n) - 94 - g.runs[&i].params[4] as i32;
                self.panel(Parameter(4));
                if delta != 0 {
                    self.panel(Change(delta));
                }
            }
            Probe(n) if !g.menu && i > 0 => {
                g.probe = n;
                g.playing = false;
            }
            Locate(t) if !g.menu && i > 0 => {
                if t <= g.runs[&i].tick {
                    g.playing = false;
                    g.cursor = Some(t);
                    g.refresh();
                } else {
                    self.say("此刻尚无记录");
                }
            }
            Stereo => {
                self.stereo = !self.stereo;
                self.focus = 0;
            }
            Focus => {
                self.focus = (self.focus + 1) % 3;
                self.stereo = false;
            }
            Quality(code) => self.theme_action(code),
            Course(code) => {
                self.mentor = Default::default();
                self.course_action(code)
            }
            Mentor(code) => self.mentor_action(code),
            Chart(code) if i > 0 => g.chart_action(code),
            Hands => self.hands_enabled = !self.hands_enabled,
            Background => self.background = !self.background,
            Haptics => self.haptics = !self.haptics,
            Theme => g.dark = !g.dark,
            Resume(0) => self.operate(Target::Restore),
            Resume(j) if j == i => self.panel(Load),
            Menu => {
                self.course.close();
                self.controls = Default::default();
                g.lesson = false;
                g.graph = None;
                g.repeat = false;
                self.mentor = Default::default();
                g.playing = false;
                g.menu = true;
                g.domain = i / 8;
                g.frame = Frame::default();
                self.exp.pause();
                self.fraction = 0;
            }
            Search => {
                g.search = !g.search;
                g.query.clear();
                g.page = 0
            }
            Key(c) => {
                g.query.push(c);
                g.page = 0
            }
            Back => {
                g.query.pop();
                g.page = 0
            }
            Clear => {
                g.query.clear();
                g.page = 0
            }
            Page => g.page += 1,
            Domain(d) => {
                g.domain = d;
                g.page = 0;
            }
            Open(_) | OpenLesson | Next | Previous => {
                self.exp.pause();
                self.fraction = 0;
                self.mentor = Default::default();
                let to = match k {
                    Open(t) => t,
                    OpenLesson => 8,
                    Previous if g.lesson => match i {
                        8 => 48,
                        16 => 8,
                        _ => 16,
                    },
                    Next if g.lesson => match i {
                        8 => 16,
                        16 => 48,
                        _ => 8,
                    },
                    Previous => (i + CATALOG.len() - 1) % CATALOG.len(),
                    _ => (i + 1) % CATALOG.len(),
                };
                if !g.enter(to, id) {
                    self.say("本实验暂不可用");
                    return;
                }
                g.lesson = k == OpenLesson || (g.lesson && matches!(k, Next | Previous));
                self.controls = Default::default();
            }
            Exit => self.operate(Target::Exit),
            Watch => {
                if let Some(start) = g.watch.take() {
                    g.stopwatch = self
                        .exp
                        .b
                        .as_ref()
                        .map_or(0, |r| r.track(None).now.tick)
                        .saturating_sub(start) as f64
                        / protocol::HZ as f64;
                } else if let Some(r) = &self.exp.b {
                    g.watch = Some(r.track(None).now.tick)
                } else {
                    self.say("请先释放摆球")
                }
            }
            Energy => g.energy = !g.energy,
            Hide => g.hidden = !g.hidden,
            Fit => {
                let t = self.exp.track();
                let p = t.params;
                let Some(period) = t.period else {
                    self.say("需要十一枚同向标记");
                    return;
                };
                if (p.angle_rad.abs().to_degrees() - 5.).abs() > 0.0001 {
                    self.say(format!(
                        "仅用五度组拟合。小角残差 {:+.5} s",
                        period - t.prediction
                    ));
                    return;
                }
                g.fit
                    .retain(|&(l, _, gravity)| gravity == p.gravity_m_s2 && l != p.length_m);
                g.fit.push((p.length_m, period * period, p.gravity_m_s2));
                if g.fit.len() < 3 {
                    self.say("已收集，请补齐三种不同摆长");
                    return;
                }
                let slope = g.fit.iter().map(|(l, y, _)| l * y).sum::<f64>()
                    / g.fit.iter().map(|(l, _, _)| l * l).sum::<f64>();
                let gravity = std::f64::consts::TAU.powi(2) / slope;
                let residual = g
                    .fit
                    .iter()
                    .map(|(l, y, _)| (y - l * slope).abs())
                    .fold(0., f64::max);
                self.say(format!(
                    "斜率 {slope:.4} s²/m  g≈{gravity:.4} m/s²  最大残差 {residual:.5} s²"
                ));
            }
            _ if i == 0 => (),
            _ => {
                let r = g.runs.get_mut(&i).unwrap();
                let (s, _) = lookup(i).unwrap();
                let tick = g.cursor.unwrap_or(r.tick);
                match k {
                    Parameter(j) | Handle(j) => {
                        g.selected = j;
                        let d = &s.params[j];
                        if i == 88 && j < 2 && r.params[2] == 0. {
                            self.say("当前仅看合成观测，拖中心揭开参数");
                            return;
                        }
                        self.say(format!(
                            "{}  [{} , {}] {} · 步长 {}",
                            d.name,
                            fmt(d.min),
                            fmt(d.max),
                            d.unit,
                            fmt(d.step)
                        ));
                        return;
                    }
                    Change(sign) => {
                        let j = g.selected;
                        let d = &s.params[j];
                        let value = d.detent(r.params[j], sign);
                        if value == r.params[j] {
                            self.say("已达限位，未更改");
                            return;
                        }
                        // Theoretical bars are an overlay on a fixed event list.
                        // Unlike a new preparation this never consumes an event.
                        if r.experiment == "QM-01" && j == 3 {
                            r.params[j] = value;
                            if !g.refresh() {
                                g.playing = false;
                                self.say("理论叠加失败");
                            }
                            return;
                        }
                        match r.branch(id, tick, j, value) {
                            Ok(mut next) => {
                                // Detector resolution is a view of the same event prefix.
                                // Never copy measured values under the new readout mode.
                                if readout_only(&r.experiment, j) {
                                    next.tick = tick;
                                }
                                g.comparisons.entry(i).or_insert_with(|| r.clone());
                                *r = next;
                                g.playing = false;
                                g.cursor = None;
                                // The map, micrometer pitch and white-light analyzer are
                                // instrument settings, independent of slider detents.
                                if !(matches!(i, 8 | 20 | 21 | 77) || (i == 88 && j == 2)) {
                                    g.probe = 0;
                                }
                                if i == 23 && j == 0 && value == 1. {
                                    g.mounted &= !(1 << 2);
                                }
                                if i == 20 && g.probe >= 2000 {
                                    g.probe = 0;
                                }
                                g.accumulator = 0;
                            }
                            Err(_) => {
                                self.say("条件无效，保留原记录");
                                return;
                            }
                        }
                    }
                    Run => {
                        g.cursor = None;
                        if r.tick == s.ticks() {
                            self.say("已到终点，请复位或回看");
                            return;
                        }
                        g.playing = !g.playing;
                        g.accumulator = 0;
                    }
                    Skip => {
                        g.playing = false;
                        let next = (tick + (s.ticks() / 4).max(1)).min(s.ticks());
                        if g.cursor.is_some() {
                            g.cursor = Some(next.min(r.tick))
                        } else {
                            r.tick = next
                        }
                    }
                    Advance => {
                        g.playing = false;
                        if g.cursor.is_some() {
                            g.cursor = Some((tick + 1).min(r.tick))
                        } else {
                            r.tick = (tick + 1).min(s.ticks())
                        }
                    }
                    Rewind => {
                        g.playing = false;
                        g.cursor = Some(tick.saturating_sub((s.ticks() / 10).max(1)))
                    }
                    Slow => g.slow = !g.slow,
                    Reset => {
                        g.playing = false;
                        g.cursor = None;
                        g.accumulator = 0;
                        g.comparisons.entry(i).or_insert_with(|| r.clone());
                        let Ok(next) = r.branch(id, tick, 0, r.params[0]) else {
                            self.say("缺少初态，无法复位");
                            return;
                        };
                        *r = next;
                    }
                    Sample => {
                        if g.cursor.is_some() {
                            self.say("回看只读");
                            return;
                        }
                        let msg = if r.measure().is_ok() {
                            if matches!(i, 19 | 20 | 56) {
                                let points = g.sweep.entry(i).or_default();
                                if i == 20 {
                                    points.retain(|(t, _)| *t < self.now);
                                    if g.probe >= 2000 {
                                        g.probe = 2000;
                                    }
                                }
                                if i == 56 {
                                    points.retain(|(_, prior)| prior.run_id != r.run_id);
                                }
                                if points.len() >= if i == 56 { 192 } else { 32 } {
                                    points.remove(0);
                                }
                                points.push((self.now, r.clone()));
                            }
                            format!("已记录 #{} · 模拟数据", r.samples.len())
                        } else {
                            "缺测或样本已满".into()
                        };
                        self.say(msg);
                        return;
                    }
                    More => g.read_page += 1,
                    Compare => {
                        if g.comparisons.remove(&i).is_none() {
                            g.comparisons.insert(i, r.clone());
                        }
                    }
                    Save => {
                        let a = g
                            .comparisons
                            .get(&i)
                            .filter(|a| *a != r)
                            .cloned()
                            .map(Box::new);
                        if !self.archive.submit(Work::Capture(Box::new(r.clone()), a)) {
                            self.say("队列已满，未保存")
                        }
                        return;
                    }
                    Load => {
                        g.playing = false;
                        self.restoring = self.archive.submit(Work::ReadLab(i));
                        if !self.restoring {
                            self.say("队列已满")
                        }
                        return;
                    }
                    Help => g.help = !g.help,
                    Rotate => g.spin += std::f32::consts::PI / 12.,
                    Palette => g.palette = !g.palette,
                    Motion => {
                        g.reduced = !g.reduced;
                        g.playing = false;
                        g.slow = g.reduced;
                    }
                    Guess(v) => {
                        if g.cursor.is_some() || r.predictions.len() >= 128 {
                            self.say("回看只读或记录已满");
                            return;
                        }
                        r.predictions.push((tick, v));
                        self.say("已记录首个通道的预测或修订");
                        return;
                    }
                    _ => return,
                }
                if !g.refresh() {
                    g.playing = false;
                    self.say("运算异常，已暂停")
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "gravity_tests.rs"]
mod gravity_tests;
#[cfg(test)]
#[path = "lesson_tests.rs"]
mod lesson_tests;
#[cfg(all(test, not(feature = "scripted")))]
#[path = "paths.rs"]
mod paths;
#[cfg(test)]
#[path = "readout_tests.rs"]
mod readout_tests;
