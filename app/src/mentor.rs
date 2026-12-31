//! Local cards and explicitly initiated inference share a read-only selection.
use super::Lab;
use anyhow::{Result, ensure};
use glam::vec3;
#[cfg(feature = "enhanced")]
use model::mentor::inference::Job;
use model::{
    lab::{BLUE, GOLD, MINT, PINK, WHITE},
    mentor::{Draft, Evidence, Proposal, Scan},
};
use protocol::{Action, Board, Panel, Source, Tile};

#[derive(Default)]
pub(crate) struct Tutor {
    open: bool,
    selection: Option<Evidence>,
    text: String,
    seq: u64,
    channel: usize,
    revision: u64,
    proposal: Proposal,
    scan: Option<Scan>,
    scan_live: bool,
    scan_preview: bool,
    draft: Option<Draft>,
    cue: usize,
    page: usize,
    ten: bool,
    #[cfg(feature = "enhanced")]
    job: Option<Job>,
    #[cfg(feature = "enhanced")]
    permit: bool,
    #[cfg(feature = "enhanced")]
    dictation: crate::speech::Dictation,
    #[cfg(feature = "enhanced")]
    speech_question: Option<String>,
}

impl Lab {
    #[cfg(feature = "enhanced")]
    pub(crate) fn speech_input(&mut self, input: &protocol::Input) {
        let u = &mut self.mentor;
        if let Some(msg) = u.dictation.update(input, u.open) {
            u.text = msg;
            u.page = 0;
        }
        if !input.focused || input.interrupted || input.recenter {
            u.speech_question = None;
            u.permit = false;
            u.job = None;
        }
    }
    fn selected_evidence(&self) -> Result<Evidence> {
        let g = &self.gallery;
        let u = &self.mentor;
        if g.index == 0 {
            let t = self.exp.track();
            let events: Vec<usize> = if u.ten {
                let picks: Vec<_> = t
                    .events
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| x.negative)
                    .take(11)
                    .map(|(j, _)| j)
                    .collect();
                if picks.len() == 11 { picks } else { vec![] }
            } else {
                self.exp.selected.iter().flatten().copied().collect()
            };
            Evidence::gates(t, &events, u.revision, g.hidden)
        } else {
            let mut e = Evidence::selected(&g.runs[&g.index], u.seq, u.revision, false)?;
            if !e.samples.is_empty() {
                let cursor = u.channel % e.samples.len();
                e.samples.rotate_left(cursor);
            }
            Ok(e)
        }
    }
    fn mentor_focus(&mut self) {
        self.mentor.revision += 1;
        self.mentor.selection = self.selected_evidence().ok();
        self.mentor.proposal.reject();
        self.mentor.page = 0;
        self.mentor.draft = None;
        self.mentor.scan = None;
        self.mentor.scan_live = false;
        self.mentor.scan_preview = false;
        #[cfg(feature = "enhanced")]
        {
            self.mentor.permit = false;
            self.mentor.job = None;
            self.mentor.dictation = Default::default();
            self.mentor.speech_question = None;
        }
    }
    fn compare_evidence(&self, e: &Evidence) -> String {
        let g = &self.gallery;
        let Some(b) = g
            .runs
            .get(&g.index)
            .filter(|r| r.run_id == e.run && !e.locked)
        else {
            return "当前选区已失效，请重新选择测量。".into();
        };
        let Some(a) = g
            .comparisons
            .get(&g.index)
            .filter(|r| r.model == b.model && r.clock == b.clock)
        else {
            return "请先在原条件采样并保留 A，再改变一项条件测量 B。".into();
        };
        let Some(y) = e.samples.first() else {
            return "证据不足。请在 B 中选择公开测量。".into();
        };
        let Some((seq, x)) = a
            .samples
            .iter()
            .rev()
            .filter(|row| {
                row.tick == y.tick && !a.withhold(&y.name) && !a.forecast(row.tick, &y.name)
            })
            .find_map(|row| {
                row.readings
                    .iter()
                    .find(|(name, _, unit)| name == &y.name && unit == &y.unit)
                    .map(|r| (row.seq, r.1))
            })
        else {
            return format!(
                "A 缺少第 {} 步的{}读数。请回到同一时刻采样，不能用邻近帧代替。",
                y.tick, y.name
            );
        };
        let diff: Vec<_> = a
            .params
            .iter()
            .zip(&b.params)
            .enumerate()
            .filter(|(j, (x, z))| x != z && !(g.index == 48 && *j == 3))
            .collect();
        let cause = match diff.as_slice() {
            [] => "未改变物理条件，先核对重复性。".to_owned(),
            [(j, (x, z))] if a.seed == b.seed => {
                let def = &model::lab::lookup(g.index).unwrap().0.params[*j];
                format!(
                    "仅改{}，{x:.4e} 至 {z:.4e} {}。一次对照不足以确定一般规律。",
                    def.name, def.unit
                )
            }
            _ => "多量或随机种子改变，无法单独归因。请只改一个条件。".to_owned(),
        };
        format!(
            "第 {} 步，{}。A #{} 为 {:.5e} {}，B #{} 为 {:.5e} {}。差值 {:.5e} {}。{}",
            y.tick,
            y.name,
            seq,
            x,
            y.unit,
            y.id,
            y.value,
            y.unit,
            y.value - x,
            y.unit,
            cause
        )
    }
    fn mentor_preview(&mut self) -> Result<String> {
        let u = &mut self.mentor;
        let Some(e) = &u.selection else {
            anyhow::bail!("先选样本")
        };
        if self.gallery.index == 0 {
            ensure!(self.manual.is_none(), "只读示例无法派生");
            u.proposal.preview(e, self.exp.track().params)
        } else {
            ensure!(self.gallery.index == 56, "在单摆或双光子实验使用");
            let r = &self.gallery.runs[&56];
            let s = Scan::new(r, (-30..=30).map(|j| j as f64 * 10.).collect(), 4096)?;
            u.scan = Some(s);
            u.scan_live = false;
            u.scan_preview = true;
            Ok("预览。固定偏振和制备，扫描正负300 fs，每10 fs 一点，共61组，每组4096次。可中止并保留已完成点。".into())
        }
    }
    fn mentor_confirm(&mut self) -> Result<String> {
        let e = self.selected_evidence()?;
        ensure!(self.mentor.selection.as_ref() == Some(&e), "选区已改变");
        if self.gallery.index == 56 {
            ensure!(
                self.mentor.scan.is_some() && self.mentor.scan_preview,
                "请先预览"
            );
            self.mentor.scan_preview = false;
            self.mentor.scan_live = true;
            return Ok("正在逐点采集，关闭此页仍可操作".into());
        }
        ensure!(self.gallery.index == 0 && self.manual.is_none());
        let base = self
            .exp
            .b
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("请先释放"))?;
        let source = if cfg!(feature = "scripted") {
            Source::Script
        } else {
            Source::Manual
        };
        self.next_id += 1;
        let (_, result) = self
            .mentor
            .proposal
            .confirm(&e, base, self.next_id, source)?;
        if let Some(mut run) = result {
            run.apply(Action::Gate)?;
            let p = run.track(None).params;
            self.exp.a = self.exp.b.take();
            self.gallery.reset_watch();
            self.exp.b = Some(run);
            self.exp.params = p;
            self.exp.reset_cursor();
            self.fraction = 0;
            self.mentor = Tutor::default();
            self.say("已建立对照，开门采集十周期");
        }
        Ok("已保留父运行，请比较同向过门".into())
    }
    fn mentor_seek(&mut self, tick: u64) {
        if self.gallery.index == 0 {
            self.exp.pause();
            self.exp.cursor = Some(tick);
        } else {
            self.gallery.playing = false;
            self.gallery.cursor = Some(tick);
            self.gallery.refresh();
        }
        self.mentor.open = false;
    }
    pub(crate) fn mentor_action(&mut self, code: u8) {
        #[cfg(feature = "enhanced")]
        if code != 11 && code != 12 {
            self.mentor.permit = false;
        }
        if code != 6 && code != 12 {
            self.mentor.proposal.reject();
            self.mentor.scan_preview = false;
        }
        let i = self.gallery.index;
        if code == 0 {
            self.mentor.open = !self.mentor.open;
            if self.mentor.open
                && i != 0
                && self.mentor.seq == 0
                && !self.gallery.runs[&i].samples.is_empty()
            {
                self.mentor.selection = None;
            }
            if self.mentor.open && self.mentor.selection.is_none() {
                if i != 0 {
                    self.mentor.seq = self.gallery.runs[&i].samples.len() as u64;
                }
                self.mentor_focus();
                self.mentor.text = self
                    .mentor
                    .selection
                    .as_ref()
                    .map(|e| e.hint(0))
                    .unwrap_or_else(|| "无有效选区".into());
            }
            return;
        }
        if code == 18 && i != 0 {
            self.mentor.channel = self.mentor.channel.wrapping_add(1);
            self.mentor_focus();
        }
        if code == 1 {
            self.mentor.channel = 0;
            if i == 0 {
                self.mentor.ten = !self.mentor.ten;
            } else {
                let n = self.gallery.runs[&i].samples.len() as u64;
                self.mentor.seq = if n == 0 { 0 } else { self.mentor.seq % n + 1 };
            }
            self.mentor_focus();
        }
        if code == 13 {
            self.mentor = Tutor::default();
            return;
        }
        if code == 12 {
            self.mentor.page += 1;
            return;
        }
        let Some(e) = self.mentor.selection.clone() else {
            return;
        };
        if self.selected_evidence().ok() != Some(e.clone()) {
            self.mentor = Tutor::default();
            self.say("选区已过期");
            return;
        }
        self.mentor.page = 0;
        let text = match code {
            1..=3 => e.hint(usize::from(code - 1)),
            17 => self.compare_evidence(&e),
            18 => e.hint(0),
            4 => {
                if let Some(r) = e.samples.first() {
                    self.mentor_seek(r.tick);
                    return;
                } else {
                    "请先选取一条测量".into()
                }
            }
            5 => self.mentor_preview().unwrap_or_else(|err| err.to_string()),
            6 => self
                .mentor_confirm()
                .unwrap_or_else(|_| "没有有效预览，请重新选取".into()),
            7 => {
                self.mentor.proposal.reject();
                self.mentor.scan_live = false;
                self.mentor.scan_preview = false;
                #[cfg(feature = "enhanced")]
                {
                    self.mentor.job = None;
                    self.mentor.permit = false;
                    self.mentor.dictation = Default::default();
                    self.mentor.speech_question = None;
                }
                if let Some(s) = &self.mentor.scan {
                    format!("已停止，缺测保留为空。{}", s.diagnosis())
                } else {
                    "已取消，实验状态未改变".into()
                }
            }
            8 => match Draft::from_selection(&e, &e.question) {
                Ok(d) => {
                    let t = d.cues[0].caption.clone();
                    self.mentor.cue = 0;
                    self.mentor.draft = Some(d);
                    format!("本地讲解草稿。{t}")
                }
                Err(_) => "先选取可见样本".into(),
            },
            9 => {
                if let Some(d) = &self.mentor.draft {
                    self.mentor.cue = (self.mentor.cue + 1) % d.cues.len();
                    let cue = &d.cues[self.mentor.cue];
                    format!(
                        "{} / {} · {} · t={}。{}",
                        self.mentor.cue + 1,
                        d.cues.len(),
                        cue.anchor,
                        cue.tick,
                        cue.caption
                    )
                } else {
                    "请先起草".into()
                }
            }
            10 => {
                if let Some(d) = &self.mentor.draft {
                    self.mentor_seek(d.cues[self.mentor.cue].tick);
                    return;
                } else {
                    "请先起草".into()
                }
            }
            #[cfg(feature = "enhanced")]
            11 => {
                if e.locked {
                    "已锁定，不可发送".into()
                } else if self.mentor.job.is_some() {
                    "已有推理，点取消可撤销".into()
                } else if !self.mentor.permit {
                    self.mentor.permit = true;
                    let q = self
                        .mentor
                        .speech_question
                        .as_deref()
                        .unwrap_or(&e.question);
                    format!(
                        "本机 Ollama / {}，限180词元和20秒。发送题目、模型版本、适用条件、公开参数、所选{}个模拟读数及单位和时刻。提问内容为「{q}」。再点一次授权。",
                        provider(),
                        e.samples.len()
                    )
                } else {
                    self.mentor.permit = false;
                    let question = self
                        .mentor
                        .speech_question
                        .as_deref()
                        .unwrap_or(&e.question);
                    match Job::start(&e, question, provider(), 11434, true) {
                        Ok(job) => {
                            self.mentor.job = Some(job);
                            "本机推理中，可返回继续实验".into()
                        }
                        Err(_) => "模型未启动，可使用本地提示".into(),
                    }
                }
            }
            #[cfg(feature = "enhanced")]
            14 => {
                self.mentor.speech_question = None;
                self.mentor.dictation.start(self.controls.side)
            }
            #[cfg(feature = "enhanced")]
            15 => self.mentor.dictation.edit(),
            #[cfg(feature = "enhanced")]
            16 => {
                if let Some(q) = self.mentor.dictation.take() {
                    if !view::displayable(&q) {
                        self.mentor.speech_question = None;
                        self.mentor.permit = false;
                        self.mentor.text =
                            "转写包含无法显示的字符，已取消。请重试或选用本地问题。".into();
                        return;
                    }
                    let reply = if (q.contains("翻倍") && i == 0) || (q.contains("扫描") && i == 56)
                    {
                        self.mentor_preview().unwrap_or_else(|err| err.to_string())
                    } else {
                        e.hint(1)
                    };
                    let caption = format!("本地问题。{q}。{reply}");
                    self.mentor.speech_question = Some(q);
                    caption
                } else {
                    "请先选择转写结果".into()
                }
            }

            _ => "本地教学，无外发".into(),
        };
        self.mentor.text = text;
    }
    pub(crate) fn mentor_poll(&mut self) {
        let Some(e) = self.mentor.selection.as_ref() else {
            return;
        };
        if self.selected_evidence().ok().as_ref() != Some(e) {
            self.mentor = Tutor::default();
            return;
        }
        let u = &mut self.mentor;
        if u.scan_live
            && let Some(s) = u.scan.as_mut()
        {
            if s.step() {
                u.text = format!(
                    "已采 {} / {}。{}",
                    s.results.iter().flatten().count(),
                    s.results.len(),
                    s.diagnosis()
                );
            } else {
                u.scan_live = false;
            }
        }
        #[cfg(feature = "enhanced")]
        if let Some(job) = &u.job
            && let Some(response) = job.poll()
        {
            u.job = None;
            u.text = response.unwrap_or_else(|_| "模型离线或引用无效。可继续本地教学。".into());
            u.page = 0;
        }
    }
    pub(crate) fn mentor_tiles(&self, b: &mut Board) {
        if self.gallery.menu {
            return;
        }
        let u = &self.mentor;
        let tile =
            |b: &mut Board, x: f32, y: f32, width: f32, text: &str, id: Option<u8>, color: u32| {
                b.tiles.push(Tile {
                    at: vec3(x, y, 0.11),
                    width,
                    height: 0.124,
                    text: text.into(),
                    action: id.map(Panel::Mentor),
                    color,
                });
            };
        let mec = self.gallery.index == 0;
        if !u.open {
            tile(
                b,
                -1.15,
                if mec { 1.26 } else { 1.12 },
                0.82,
                "证据助教",
                Some(0),
                MINT,
            );
            return;
        }
        b.replace = true;
        b.wave = None;
        b.demo_tick = None;
        b.faces.clear();
        b.solids.clear();
        b.lines.clear();
        b.tiles.clear();
        b.beads.clear();
        tile(b, -1.18, 0.91, 0.76, "返回实验", Some(0), MINT);
        tile(b, 0., 0.91, 1.37, "选区助教  /  模拟数据", None, WHITE);
        tile(b, 1.18, 0.91, 0.76, "清除并关闭", Some(13), PINK);
        #[cfg(feature = "enhanced")]
        for (j, (id, label)) in [(14, "按住说话"), (15, "更正候选"), (16, "确认提问")]
            .into_iter()
            .enumerate()
        {
            tile(b, j as f32 * 0.87 - 0.87, 1.08, 0.8, label, Some(id), MINT);
        }
        if let Some(e) = &u.selection {
            let text = format!(
                "{}   {}    {}",
                e.experiment,
                e.question,
                if e.samples.is_empty() {
                    "未选样本"
                } else {
                    "本地引用"
                }
            );
            tile(b, 0., 0.72, 3.13, &text, None, GOLD);
            if let Some(s) = e.samples.first() {
                tile(
                    b,
                    if mec { 0. } else { -0.4 },
                    0.56,
                    if mec { 3.1 } else { 2.28 },
                    &format!(
                        "#{}   {}   {:.5e} {}     tick {}",
                        s.id, s.name, s.value, s.unit, s.tick
                    ),
                    None,
                    MINT,
                );
            }
        }
        if !mec {
            tile(b, 1.17, 0.56, 0.76, "核对 A/B", Some(17), GOLD);
        }
        let chars = u.text.chars().collect::<Vec<_>>();
        let start = u.page % chars.len().div_ceil(104).max(1) * 104;
        for (j, line) in chars[start..].chunks(26).take(4).enumerate() {
            tile(
                b,
                0.,
                0.37 - j as f32 * 0.143,
                3.1,
                &line.iter().collect::<String>(),
                None,
                WHITE,
            );
        }
        if let Some(s) = &u.scan {
            for (j, r) in s.results.iter().enumerate() {
                if let Some(k) = r {
                    let x = -1.19 + j as f32 * 0.04;
                    b.lines.push((
                        vec3(x, -0.37, 0.09),
                        vec3(x, -0.37 + k[1] as f32 / s.trials as f32 * 0.39, 0.09),
                        MINT,
                    ));
                }
            }
        }
        let actions = [
            (
                1,
                if mec {
                    if u.ten {
                        "选两次标记"
                    } else {
                        "选十周期"
                    }
                } else {
                    "下个样本"
                },
            ),
            (2, "讲解"),
            (3, "推导"),
            (4, "定位样本"),
            (
                5,
                if mec {
                    "预览周期翻倍"
                } else {
                    "预览时延扫描"
                },
            ),
            (6, "确认应用"),
            (7, "拒绝或中止"),
            (12, "翻页"),
            (8, "起草讲解"),
            (9, "下一镜"),
            (10, "回到镜次"),
            #[cfg(feature = "enhanced")]
            (
                11,
                if u.permit {
                    "同意并发送"
                } else {
                    "预览本机推理"
                },
            ),
        ];
        if !mec {
            tile(b, -1.14, -1.052, 0.72, "切换读数", Some(18), BLUE);
        }
        for (j, (k, label)) in actions.into_iter().enumerate() {
            if [5, 6].contains(&k) && !(mec || self.gallery.index == 56) {
                continue;
            }
            tile(
                b,
                -1.14 + (j % 4) as f32 * 0.76,
                -0.53 - (j / 4) as f32 * 0.174,
                0.72,
                label,
                Some(k),
                if k == 6 { GOLD } else { BLUE },
            );
        }
    }
}
#[cfg(feature = "enhanced")]
fn provider() -> &'static str {
    option_env!("PHYSICS_LOCAL_MODEL").unwrap_or("qwen2.5:1.5b")
}

#[cfg(all(test, not(feature = "scripted")))]
#[test]
fn mentor_preview_cancel_switch() {
    let root =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/mentor-synthetic");
    let mut lab = Lab::new(root, false);
    lab.panel(Panel::Open(0));
    lab.release();
    lab.operate(protocol::Target::Gate);
    lab.exp.b.as_mut().unwrap().advance(3 * 240);
    lab.operate(protocol::Target::Mark(0));
    lab.operate(protocol::Target::Mark(1));
    let parent = lab.exp.track().now.run_id;
    lab.panel(Panel::Mentor(0));
    assert!(lab.mentor.text.contains("方向相反"));
    for code in [5, 7, 6] {
        lab.panel(Panel::Mentor(code));
    }
    assert_eq!(lab.exp.track().now.run_id, parent);
    for code in [5, 6] {
        lab.panel(Panel::Mentor(code));
    }
    assert_eq!(lab.exp.track().params.gravity_m_s2, 2.4525);
    assert_eq!(lab.exp.a.as_ref().unwrap().track(None).now.run_id, parent);
    lab.panel(Panel::Open(56));
    for code in [0, 5, 6] {
        lab.panel(Panel::Mentor(code));
    }
    lab.mentor_poll();
    lab.panel(Panel::Mentor(7));
    lab.panel(Panel::Mentor(6));
    lab.mentor_poll();
    let s = lab.mentor.scan.as_ref().unwrap();
    assert_eq!(s.results.iter().flatten().count(), 1);
    lab.panel(Panel::Open(8));
    assert!(lab.mentor.selection.is_none());
}

#[cfg(all(test, not(feature = "scripted")))]
#[test]
#[ignore = "Requires task paths data. Synthetic activation of the actual tutor controls."]
fn catalogue_cards() -> Result<()> {
    use model::lab::{CATALOG, Recipe};
    use protocol::Target;
    use std::fs;
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist");
    let mut lab = Lab::new(root.join("fork-cards"), false);
    fn press(lab: &mut Lab, id: u8) {
        lab.rebuild();
        let tgt = Target::PanelAction(Panel::Mentor(id));
        let s = lab.scene();
        let c = view::center(&s, tgt);
        let hit = view::hit(&s, c + glam::Vec3::Z, glam::Vec3::NEG_Z)
            .unwrap()
            .0;
        assert_eq!(tgt, hit);
        lab.operate(hit);
    }
    let mut reports = vec![];
    for (i, &(id, _)) in CATALOG.iter().enumerate().skip(1) {
        let row: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join(format!("paths/{id}.json")))?)?;
        let a = Recipe::restore(&row["a"].to_string())?;
        let b = Recipe::restore(&row["b"].to_string())?;
        lab.panel(Panel::Open(i));
        assert!(lab.mentor.selection.is_none());
        press(&mut lab, 0);
        assert!(lab.mentor.text.contains("证据不足"), "{id}");
        press(&mut lab, 13);
        lab.gallery
            .restore_pair(b.clone(), Some(Box::new(a.clone())));
        press(&mut lab, 0);
        let evidence = lab.mentor.selection.clone().unwrap();
        let cite = &evidence.samples[0];
        assert_eq!(evidence.run, b.run_id);
        assert!(Evidence::selected(&b, 1, 1, true)?.samples.is_empty());
        press(&mut lab, 2);
        let note = lab.mentor.text.clone();
        press(&mut lab, 3);
        let derivation = lab.mentor.text.clone();
        assert!(
            derivation.contains(&cite.id)
                && derivation.contains(&note)
                && derivation.len() > note.len()
                && !note.contains("单个条件不足以归因"),
            "{id} {derivation}"
        );
        assert!(view::displayable(&derivation), "{id} {derivation}");
        press(&mut lab, 17);
        let compare = lab.mentor.text.clone();
        assert!(
            compare.contains("A #") || compare.contains("A 缺少"),
            "{id} {compare}"
        );
        press(&mut lab, 18);
        if evidence.samples.len() > 1 {
            assert!(lab.mentor.text.contains(&evidence.samples[1].id))
        }
        press(&mut lab, 4);
        assert_eq!(lab.gallery.cursor, Some(cite.tick));
        assert_eq!(lab.gallery.runs[&i], b);
        assert_eq!(lab.gallery.comparisons[&i], a);
        reports.push(serde_json::json!({"id":id,"run":evidence.run,"sample":cite.id,"tick":cite.tick,"note":note,"derivation":derivation,"comparison":compare}));
    }
    fs::write(
        root.join("fork-cards.json"),
        serde_json::to_vec_pretty(&reports)?,
    )?;
    Ok(())
}
