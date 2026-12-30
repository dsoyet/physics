//! Student work is kept separate from live runs. The panel uses the same
//! recipes as the CLI. No network use or microphone access in the base app.
use super::Lab;
use anyhow::{Context, Result, ensure};
use glam::{Vec3, vec3};
use model::{
    course::{
        Card, Hom, Lesson, Submission,
        room::{Action, Command, Projection, Room},
    },
    lab::{BLUE, Frame, GOLD, MINT, Recipe, WHITE, lookup},
};
use protocol::{Board, Panel, Tile};
use std::{fs, io::Read, path::PathBuf, thread};

enum Outcome {
    Saved,
    Opened(Lesson),
    ReadOnly(String),
    Scan(Hom),
}
fn open_lesson(data: &[u8]) -> Result<Outcome> {
    ensure!(data.len() <= 2_000_000);
    if let Ok(c) = Lesson::decode(data) {
        return Ok(Outcome::Opened(c));
    }
    let Ok(raw) = serde_json::from_slice::<serde_json::Value>(data) else {
        return Ok(Outcome::ReadOnly("只读  文件损坏，未载入".into()));
    };
    let record = &raw["cards"][0]["frame"];
    // The untrusted fallback only shows a known, short ID and one finite number.
    let experiment = record["experiment"]
        .as_str()
        .filter(|id| id.len() <= 6 && model::lab::CATALOG.iter().any(|c| c.0 == *id))
        .unwrap_or("未知");
    let value = record["samples"][0]["readings"][0][1]
        .as_f64()
        .filter(|v| v.is_finite())
        .map_or_else(|| "缺测".to_string(), |v| format!("{v:.4e}"));
    Ok(Outcome::ReadOnly(format!(
        "只读  {experiment}  首条读数 {value}  不兼容，未载入"
    )))
}
fn ratio_text(h: &Hom, i: usize) -> String {
    h.ratios
        .get(i)
        .map_or_else(|| "未算".into(), |q| format!("{q:.3}"))
}
pub(crate) struct Studio {
    dir: PathBuf,
    page: u8,
    step: usize,
    level: u8,
    course: Option<Lesson>,
    attempt: Option<Submission>,
    answer: Option<String>,
    message: String,
    job: Option<thread::JoinHandle<Result<Outcome>>>,
    hom: Hom,
    room: Option<Room>,
    seat: usize,
    schematic: bool,
    slide: usize,
}
impl Studio {
    pub(crate) fn close(&mut self) {
        self.page = 0;
    }
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            page: 0,
            step: 0,
            level: 0,
            course: None,
            attempt: None,
            answer: None,
            message: String::new(),
            job: None,
            hom: Hom::new(5101),
            room: None,
            seat: 0,
            schematic: false,
            slide: 0,
        }
    }
    fn reset(&mut self) {
        self.answer = None;
        self.attempt = None;
        self.slide = 0;
    }
    fn send(&mut self, name: &'static str, data: Vec<u8>, unique: u64) -> Result<()> {
        ensure!(self.job.is_none());
        let dir = self.dir.clone();
        self.job = Some(thread::spawn(move || {
            fs::create_dir_all(&dir)?;
            let target = dir.join(format!("{name}-{unique}.json"));
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target)?;
            use std::io::Write;
            file.write_all(&data)?;
            file.sync_all()?;
            if name == "lesson" {
                let tmp = dir.join(format!(".lesson-{unique}.tmp"));
                fs::write(&tmp, data)?;
                fs::rename(tmp, dir.join("lesson.json"))?;
            }
            Ok(Outcome::Saved)
        }));
        self.message = "后台保存中，点查看结果".into();
        Ok(())
    }
    fn poll(&mut self) -> Result<()> {
        ensure!(self.job.as_ref().is_some_and(|j| j.is_finished()), "busy");
        match self
            .job
            .take()
            .unwrap()
            .join()
            .map_err(|_| anyhow::anyhow!("worker"))??
        {
            Outcome::Saved => self.message = "已另存至课程目录".into(),
            Outcome::Opened(c) => {
                self.course = Some(c);
                self.reset();
                self.step = 0;
                self.page = 3;
                self.message = "已载入，先做预测".into();
            }
            Outcome::ReadOnly(s) => {
                self.message = s;
                self.page = 1;
            }
            Outcome::Scan(h) => {
                self.hom = h;
                self.message = "扫描完成，按时延逐点复核".into();
            }
        }
        Ok(())
    }
    fn card(&self) -> Result<&Card> {
        self.course
            .as_ref()
            .and_then(|c| c.cards.get(self.step))
            .context("no card")
    }
    fn command(
        &mut self,
        k: u8,
        id: u64,
        live: Option<&Recipe>,
        cursor: Option<u64>,
    ) -> Result<()> {
        if k == 0 {
            self.page = 0;
            return Ok(());
        }
        if k == 1 {
            self.page = 1;
            return Ok(());
        }
        if k == 2 {
            return self.poll();
        }
        ensure!(self.job.is_none(), "busy");
        self.message.clear();
        match k {
            3 => {
                self.course = Some(Lesson::interference()?);
                self.reset();
                self.step = 0;
                self.page = 2;
            }
            4 => {
                self.course = Some(Lesson {
                    schema: 1,
                    version: id,
                    cards: vec![],
                });
                self.reset();
                self.step = 0;
                self.message = "已建立草稿，返回实验台再选取关键帧".into();
            }
            5 => {
                let r = live.context("not active")?;
                let pin = Card::pin(r, cursor.unwrap_or(r.tick))?;
                let lesson = self.course.get_or_insert_with(|| Lesson {
                    schema: 1,
                    version: id,
                    cards: vec![],
                });
                ensure!(lesson.cards.len() < 16);
                self.step = lesson.cards.len();
                lesson.cards.push(pin);
                lesson.version = id;
                self.reset();
                self.page = 2;
            }
            6 => {
                self.card()?;
                self.page = 2;
            }
            7 => {
                self.card()?;
                self.page = 3;
            }
            8 => {
                let dir = self.dir.clone();
                self.job = Some(thread::spawn(move || {
                    let path = dir.join("lesson.json");
                    let mut data = Vec::new();
                    fs::File::open(path)?
                        .take(2_000_001)
                        .read_to_end(&mut data)?;
                    open_lesson(&data)
                }));
                self.message = "读取中，点查看结果".into();
            }
            9 => self.page = 4,
            10 => {
                let r = live.context("select QO-01, OPT-01 or QM-01")?;
                self.room = Some(Room::new(r.clone())?);
                self.page = 5;
                self.seat = 0;
                self.schematic = false;
            }
            11 => {
                let lesson = self.course.as_ref().context("no course")?;
                lesson.check()?;
                self.send("lesson", serde_json::to_vec_pretty(lesson)?, id)?;
            }
            12 => {
                self.card()?;
                self.step =
                    (self.step + 1) % self.course.as_ref().context("no course")?.cards.len();
                self.reset();
            }
            13..=17 => {
                let lesson = self.course.as_mut().context("no course")?;
                let c = lesson.cards.get_mut(self.step).context("no step")?;
                let (s, _) = lookup(c.frame.index()?).context("model unavailable")?;
                let a = &s.params[c.variable];
                match k {
                    13 => c.select((c.variable + 1) % s.params.len())?,
                    14 => {
                        let x = c.frame.params[c.variable];
                        c.range = if c.range == [a.min, a.max] {
                            [(x - 2. * a.step).max(a.min), (x + 2. * a.step).min(a.max)]
                        } else {
                            [a.min, a.max]
                        };
                    }
                    15 => {
                        c.transfer = !c.transfer;
                    }
                    16 => {
                        c.prompt = if c.prompt == s.question {
                            format!("只改变{}，第一项模拟读数怎样变？", a.name)
                        } else {
                            s.question.into()
                        };
                    }
                    _ => {
                        c.min_samples = if c.min_samples == 2 { 3 } else { 2 };
                        c.rubric = format!("复算{}组不同条件，解释由教师评阅。", c.min_samples);
                    }
                }
                lesson.version = id;
                self.reset();
            }
            18 => self.level = (self.level + 1) % 3,
            19..=21 => {
                let guess = k as i8 - 20;
                if let Some(s) = &mut self.attempt {
                    ensure!(s.revised.len() < 20);
                    s.revised.push(guess);
                } else {
                    let version = self.course.as_ref().context("no course")?.version;
                    self.attempt = Some(Submission {
                        version,
                        step: self.step,
                        first: guess,
                        revised: vec![],
                        evidence: vec![],
                        explanation: String::new(),
                    });
                }
                self.answer = None;
            }
            22..=24 => {
                let c = self.card()?;
                let v = match k {
                    22 => c.range[0],
                    23 => c.frame.params[c.variable],
                    _ => c.range[1],
                };
                let run = c.work(id, v)?;
                let s = self.attempt.as_mut().context("predict first")?;
                ensure!(s.evidence.len() < 8);
                s.evidence.push(run);
                self.answer = None;
            }
            25..=27 => {
                self.attempt.as_mut().context("no prediction")?.explanation =
                    ["两次读数一致", "条件改变后读数不同", "证据不足，需独立校准"]
                        [(k - 25) as usize]
                        .into();
                self.answer = None;
            }
            28 => {
                let lesson = self.course.as_ref().context("no course")?;
                let s = self.attempt.as_ref().context("no prediction")?;
                let grade = lesson.grade(s)?;
                ensure!(grade.qualified);
                self.send("submission", serde_json::to_vec(&(s, grade))?, id)?;
            }
            29 => {
                let lesson = self.course.as_ref().context("no course")?;
                self.answer = Some(
                    lesson
                        .reveal(self.attempt.as_ref().context("predict")?)?
                        .to_owned(),
                );
            }
            30 => self.reset(),
            31..=33 => {
                let cell = Some((k - 31) as usize);
                if cell != self.hom.cell {
                    self.hom.ratios.clear();
                    self.hom.cell = cell;
                }
            }
            34 | 35 => self.hom.sample(k == 35)?,
            36 => self.hom.recompute(self.hom.cell.context("choose cell")?)?,
            37 => self.hom.start_fault()?,
            38 => {
                let mut h = self.hom.clone();
                self.job = Some(thread::spawn(move || {
                    h.scan()?;
                    Ok(Outcome::Scan(h))
                }));
                self.message = "正在扫描61个位置，点查看结果".into();
            }
            39 => self.hom.calibrate(),
            40..=42 => {
                self.hom.interpretation = ["谷底左移，偏振正常", "谷底未移，偏振失配", "证据不足"]
                    [(k - 40) as usize]
                    .into();
            }
            43 => {
                self.message = self.hom.reveal()?.into();
            }
            44 => {
                self.message = format!("三项自动、一项教师  {:?}", self.hom.grade()?);
            }
            45 => {
                self.send("hom", serde_json::to_vec(&self.hom)?, id)?;
            }
            46 => {
                self.hom = Hom::new(self.hom.seed + 1);
                self.slide = 0;
            }
            47 => {
                self.slide = (self.slide + 1) % self.hom.diagnostic.len().max(1);
            }
            48 => {
                self.hom.review(true, "教师复核扫描与校准".into())?;
            }
            49 => {
                self.hom.review(false, "请补充控制量和误差分析".into())?;
            }
            50 => self.schematic = !self.schematic,
            51..=57 => {
                let room = self.room.as_mut().context("no room")?;
                match k {
                    51 => {
                        room.join(1)?;
                        self.seat = 1;
                    }
                    52 => self.seat = 1 - self.seat,
                    53 | 54 => {
                        let projection = room.snapshot()?;
                        room.submit(
                            self.seat,
                            Command {
                                seq: room.revision + 1,
                                revision: room.revision,
                                action: if k == 53 {
                                    Action::Advance(projection.tick + 1)
                                } else {
                                    Action::Pass
                                },
                            },
                        )?;
                    }
                    55 => {
                        room.note(self.seat, "这些读数还需复验".into())?;
                        self.message = "已单独记录本席解释".into();
                    }
                    56 => {
                        let copy = room.leave(self.seat)?;
                        self.send("local-copy", serde_json::to_vec(&copy)?, id)?;
                    }
                    57 => {
                        room.join(self.seat)?;
                        self.message = "已同步到最新确认事件，保留离线副本".into();
                    }
                    _ => unreachable!(),
                }
            }
            58 => {
                self.room = None;
                self.page = 1;
            }
            59 => {
                let room = self.room.as_ref().context("no room")?;
                ensure!(room.joined[self.seat], "disconnected");
                self.send("projection", serde_json::to_vec(&room.snapshot()?)?, id)?;
            }
            _ => anyhow::bail!("unknown command"),
        }
        Ok(())
    }
}
fn tile(b: &mut Board, x: f32, y: f32, w: f32, label: impl Into<String>, code: u8, c: u32) {
    b.tiles.push(Tile {
        at: vec3(x, y, 0.24),
        height: 0.115,
        width: w,
        text: label.into(),
        action: if code == 255 {
            None
        } else {
            Some(Panel::Course(code))
        },
        color: c,
    });
}
fn row(b: &mut Board, y: f32, codes: &[(u8, &str)]) {
    let w = 3.06 / codes.len() as f32;
    for (i, &(k, text)) in codes.iter().enumerate() {
        tile(b, -1.53 + w * (i as f32 + 0.5), y, w - 0.035, text, k, BLUE)
    }
}
fn line(b: &mut Board, y: f32, t: impl Into<String>) {
    tile(b, 0., y, 3., t, 255, WHITE)
}
fn geometry(b: &mut Board, frame: &Frame, flat: bool) {
    let pt = |a: [f64; 3]| {
        vec3(0., 0.24, -0.1)
            + Vec3::from_array(a.map(|v| v as f32)) * vec3(0.75, 0.37, if flat { 0. } else { 0.4 })
    };
    for &(a, z, color) in &frame.lines {
        b.lines.push((pt(a), pt(z), color));
    }
    for &(a, r, color) in &frame.balls {
        b.beads.push((pt(a), r as f32 * 0.55, color));
    }
}
impl Lab {
    pub(crate) fn course_action(&mut self, k: u8) {
        self.gallery.playing = false;
        self.exp.pause();
        let g = &self.gallery;
        if self
            .course
            .command(k, self.next_id, g.runs.get(&g.index), g.cursor)
            .is_err()
        {
            self.course.message = if self.course.job.is_some() {
                "后台处理中，稍后查看结果"
            } else {
                "条件未满足，请先选实验、预测或补充不同条件的样本"
            }
            .into();
        }
    }
    pub(crate) fn course_tiles(&self, b: &mut Board) {
        let w = &self.course;
        if w.page == 0 {
            tile(
                b,
                if self.gallery.menu { 0.0 } else { 0.85 },
                if self.gallery.menu { -1.17 } else { -1.14 },
                1.18,
                "课程  /  教师与学生",
                1,
                GOLD,
            );
            return;
        }
        *b = Board {
            replace: true,
            ..Default::default()
        };
        row(
            b,
            0.98,
            &[
                (
                    0,
                    if self.gallery.menu {
                        "实验目录"
                    } else {
                        "回到实验"
                    },
                ),
                (1, "教学首页"),
                (2, "查看结果"),
            ],
        );
        line(b, -0.97, &w.message);
        match w.page {
            1 => {
                line(b, 0.7, "离线课堂  /  探索阶段可跳过预测");
                row(
                    b,
                    0.46,
                    &[
                        (3, "双缝两站课"),
                        (9, "双光子诊断"),
                        (10, "本地双席与投屏预览"),
                    ],
                );
                row(
                    b,
                    0.24,
                    &[(4, "新建草稿"), (5, "取当前关键帧"), (6, "编辑草稿")],
                );
                row(
                    b,
                    0.02,
                    &[(7, "学生预览"), (11, "另存教案"), (8, "重开教案")],
                );
                line(b, -0.22, "先在实验内暂停或回看，再点取当前关键帧");
                line(b, -0.4, "双席支持经典双缝、单粒子双缝与双光子干涉");
                line(b, -0.58, "本地存档  courses / lesson.json");
            }
            2 | 3 => {
                if let (Some(c), Ok(a)) = (&w.course, w.card()) {
                    let (s, _) = lookup(a.frame.index().unwrap()).unwrap();
                    let p = &s.params[a.variable];
                    line(
                        b,
                        0.79,
                        format!("{}  第{}题    {}", a.frame.experiment, w.step + 1, a.prompt),
                    );
                    if w.page == 2 {
                        line(
                            b,
                            0.56,
                            format!(
                                "教案版本 {}  /  检查点 {}  /  共{}题",
                                c.version,
                                a.frame.tick,
                                c.cards.len()
                            ),
                        );
                        line(
                            b,
                            0.4,
                            format!(
                                "{}   {:.4} 至 {:.4} {}   至少{}组",
                                p.name, a.range[0], a.range[1], p.unit, a.min_samples
                            ),
                        );
                        line(
                            b,
                            0.24,
                            format!(
                                "提示   {}",
                                if a.transfer {
                                    "迁移题，隐藏提示"
                                } else {
                                    &a.hint
                                }
                            ),
                        );
                        line(b, 0.08, format!("答案   {}", a.answer));
                        line(b, -0.08, &a.rubric);
                        row(
                            b,
                            -0.3,
                            &[(13, "开放下一参数"), (14, "调整范围"), (15, "切换迁移题")],
                        );
                        row(
                            b,
                            -0.49,
                            &[(16, "变更问题"), (17, "调整解锁条件"), (12, "下一题")],
                        );
                        row(b, -0.68, &[(7, "学生预览"), (11, "导出教案")]);
                    } else {
                        let student = w.attempt.as_ref();
                        let evidence = student.map(|s| s.evidence.as_slice()).unwrap_or_default();
                        let run = evidence.last().unwrap_or(&a.frame);
                        if let Ok(f) = run.frame(run.tick) {
                            geometry(b, &f, false);
                        }
                        let msg = if let Some(ans) = &w.answer {
                            ans.clone()
                        } else if w.level == 2 && !a.transfer {
                            a.hint.clone()
                        } else {
                            format!(
                                "{}  {}  证据 {}/{}   {}",
                                ["直观", "定量", "进阶"][w.level as usize],
                                p.name,
                                evidence.len(),
                                a.min_samples,
                                student.map_or("先做预测", |s| s.explanation.as_str())
                            )
                        };
                        line(b, -0.08, msg);
                        if w.level > 0 {
                            let stats = evidence
                                .iter()
                                .rev()
                                .take(2)
                                .map(|r| {
                                    let s = &r.samples[0];
                                    let (key, v, u) =
                                        &s.readings[if r.experiment == "QM-01" { 3 } else { 0 }];
                                    format!(
                                        "#{}.{} {} {:.4} {}",
                                        r.run_id % 10000,
                                        s.seq,
                                        key,
                                        v,
                                        u
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("    ");
                            line(b, 0.6, stats);
                        }
                        row(
                            b,
                            -0.25,
                            &[
                                (18, "切换层次"),
                                (19, "预测减少"),
                                (20, "不变"),
                                (21, "增加"),
                            ],
                        );
                        row(
                            b,
                            -0.41,
                            &[(22, "下限采样"), (23, "原条件采样"), (24, "上限采样")],
                        );
                        row(
                            b,
                            -0.57,
                            &[(25, "读数相同"), (26, "读数改变"), (27, "证据不足")],
                        );
                        row(
                            b,
                            -0.74,
                            &[(28, "提交"), (29, "复盘"), (30, "重做"), (12, "下一题")],
                        );
                    }
                }
            }
            4 => {
                let h = &w.hom;
                line(b, 0.77, "选择符合格，再做同一时延下的偏振对照");
                row(
                    b,
                    0.61,
                    &[(31, "左双光子"), (32, "两端各一"), (33, "右双光子")],
                );
                row(
                    b,
                    0.45,
                    &[
                        (34, "平行制备"),
                        (35, "正交制备"),
                        (36, "按所选格除总数"),
                        (44, "评分"),
                    ],
                );
                let stats = h
                    .samples
                    .iter()
                    .enumerate()
                    .rev()
                    .take(2)
                    .filter_map(|(i, r)| {
                        Hom::count(r).ok().map(|(k, n)| {
                            format!(
                                "{}  符合 {k}/{n}  所选格比值 {}",
                                if r.params[1] == 0. {
                                    "平行"
                                } else {
                                    "正交"
                                },
                                ratio_text(h, i)
                            )
                        })
                    })
                    .collect::<Vec<_>>();
                line(b, 0.29, stats.join("     "));
                row(
                    b,
                    0.12,
                    &[
                        (37, "未知故障"),
                        (38, "扫时延"),
                        (39, "校准偏振"),
                        (47, "下一采样点"),
                    ],
                );
                if let Some(r) = h.diagnostic.get(w.slide % h.diagnostic.len().max(1))
                    && let Ok((k, n)) = Hom::count(r)
                {
                    line(
                        b,
                        -0.04,
                        format!(
                            "测点{}   {}fs   {k}/{n}   校准 {}",
                            r.run_id,
                            r.params[0],
                            h.calibration.map_or("未测".into(), |v| format!("{v}度"))
                        ),
                    );
                }
                for (j, r) in h.diagnostic.iter().skip(1).enumerate() {
                    if let Ok((k, n)) = Hom::count(r) {
                        let x = (j as f32 - 30.) * 0.034;
                        b.lines.push((
                            vec3(x, -0.29, 0.),
                            vec3(x, -0.29 + 0.28 * k as f32 / n as f32, 0.),
                            MINT,
                        ));
                    }
                }
                row(
                    b,
                    -0.39,
                    &[
                        (40, "谷底左移"),
                        (41, "偏振失配"),
                        (42, "证据不足"),
                        (43, "揭开故障"),
                    ],
                );
                row(
                    b,
                    -0.55,
                    &[
                        (45, "保存作业"),
                        (46, "换种子"),
                        (48, "教师通过"),
                        (49, "教师待补"),
                    ],
                );
                line(b, -0.73, &h.interpretation);
            }
            5 => {
                if let Some(room) = &w.room
                    && let Ok(Projection {
                        active,
                        tick,
                        revision,
                        lines,
                        points,
                        samples,
                        ..
                    }) = room.snapshot()
                {
                    line(
                        b,
                        0.74,
                        format!(
                            "本席{}   操作席{}  同步序号{}  时刻{}  本地预览",
                            w.seat + 1,
                            active + 1,
                            revision,
                            tick
                        ),
                    );
                    geometry(
                        b,
                        &Frame {
                            balls: points,
                            lines,
                            ..Default::default()
                        },
                        w.schematic,
                    );
                    line(
                        b,
                        -0.08,
                        samples
                            .iter()
                            .take(3)
                            .map(|(k, v, u)| format!("{k} {v:.3}{u}"))
                            .collect::<Vec<_>>()
                            .join("   "),
                    );
                    row(
                        b,
                        -0.27,
                        &[(50, "原理图切换"), (51, "加入第二席"), (52, "换席")],
                    );
                    row(b, -0.44, &[(53, "单步"), (54, "交接"), (55, "记录待复验")]);
                    row(
                        b,
                        -0.61,
                        &[(56, "断线另存"), (57, "重连"), (58, "结束课堂")],
                    );
                    row(b, -0.78, &[(59, "导出只读投屏帧")]);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incompatible_lesson_is_only_bounded_text() -> Result<()> {
        let mut lesson = Lesson::interference()?;
        lesson.schema += 1;
        let bytes = serde_json::to_vec(&lesson)?;
        let Outcome::ReadOnly(text) = open_lesson(&bytes)? else {
            anyhow::bail!("unexpected runnable lesson");
        };
        assert!(text.contains("OPT-01") && text.chars().count() < 48);
        let fake = serde_json::json!({"cards":[{"frame":{
            "experiment":"A".repeat(4096),
            "samples":[{"readings":[["",{"answer":"private"}]]}]
        }}]});
        let Outcome::ReadOnly(text) = open_lesson(&serde_json::to_vec(&fake)?)? else {
            anyhow::bail!("unexpected runnable lesson");
        };
        assert!(text.contains("未知") && text.contains("缺测") && text.chars().count() < 48);
        assert!(open_lesson(&vec![0; 2_000_001]).is_err());
        Ok(())
    }
    #[test]
    fn hom_counts_are_not_ratios() -> Result<()> {
        let mut s = Studio::new(PathBuf::new());
        for k in [32, 34] {
            s.command(k, 1, None, None)?;
        }
        assert_eq!(ratio_text(&s.hom, 0), "未算");
        s.command(36, 1, None, None)?;
        assert_eq!(ratio_text(&s.hom, 0), "0.000");
        s.command(33, 1, None, None)?;
        assert_eq!(ratio_text(&s.hom, 0), "未算");
        Ok(())
    }
}
