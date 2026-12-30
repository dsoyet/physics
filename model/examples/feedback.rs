//! EXT-16. Review one selected task, never a whole class. Only local rules can
//! create a student-facing note, and the teacher must explicitly approve it.
use anyhow::{Context, Result, bail, ensure};
use model::{
    course::{Assessment, Card, Lesson, Submission},
    lab::{Recipe, lookup},
    mentor::{Evidence, Reading, inference::Job},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};

const RULE: u8 = 1;
const PURPOSE: &str =
    "针对这些已选模拟读数，提出一条学生可以独立完成的复验问题。引用一条样本，勿判分。";

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Observation {
    alias: String,
    setting: f64,
    channel: String,
    value: f64,
    unit: String,
    total: Option<f64>,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Preview {
    rule: u8,
    task: usize,
    model: String,
    tick: u64,
    control: String,
    unit: String,
    minimum: usize,
    transfer: bool,
    observations: Vec<Observation>,
    missing_totals: Vec<String>,
    reason_supplied: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorksheetSample {
    seq: u64,
    channel: String,
    value: f64,
    unit: String,
    trials: Option<f64>,
}
fn counts(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "QM-01" => ("像素次数", "有效制备"),
        "QM-07" => ("末数", "初数"),
        "QO-01" => ("符合数", "制备"),
        "QO-03" => ("左口", ""),
        "QO-07" => ("激发数", ""),
        "HEP-03" => ("存活数", "总数"),
        _ => return None,
    })
}

impl Preview {
    fn new(c: &Card, task: usize) -> Result<Self> {
        let spec = lookup(c.frame.index()?).context("未注册实验")?.0;
        let p = &spec.params[c.variable];
        ensure!(
            !p.name.contains("隐藏") && !p.name.contains("理论"),
            "变量未开放"
        );
        Ok(Self {
            rule: RULE,
            task,
            model: c.frame.model.clone(),
            tick: c.frame.tick,
            control: p.name.into(),
            unit: p.unit.into(),
            minimum: c.min_samples,
            transfer: c.transfer,
            observations: vec![],
            missing_totals: vec![],
            reason_supplied: false,
        })
    }
    fn add(
        &mut self,
        c: &Card,
        index: usize,
        r: &Recipe,
        recorded: Option<WorksheetSample>,
    ) -> Result<()> {
        let data = Evidence::selected(r, 1, 0, false)?;
        let ratio = counts(&r.experiment);
        let wanted = ratio
            .map(|v| v.0)
            .or_else(|| recorded.as_ref().map(|s| s.channel.as_str()));
        let y = data
            .samples
            .iter()
            .find(|d| wanted.is_none_or(|k| k == d.name))
            .context("引用的通道未开放")?;
        let alias = format!("T{}-E{index}-S1", self.task);
        let total = if let Some((_, den)) = ratio {
            let n = if den.is_empty() {
                r.tick as f64
            } else {
                r.samples[0]
                    .readings
                    .iter()
                    .find(|v| v.0 == den)
                    .context("总制备数未登记")?
                    .1
            };
            ensure!(y.value >= 0. && y.value <= n);
            Some(n)
        } else {
            None
        };
        if let Some(s) = &recorded {
            ensure!(
                s.seq == 1 && s.channel == y.name && s.unit == y.unit && s.value == y.value,
                "提交与重演不符"
            );
            if s.trials.is_none() && total.is_some() {
                self.missing_totals.push(alias);
                return Ok(());
            }
            ensure!(s.trials == total, "总数与原始记录不符");
        }
        if total == Some(0.) {
            self.missing_totals.push(alias);
            return Ok(());
        }
        self.observations.push(Observation {
            alias,
            setting: r.params[c.variable],
            channel: y.name.clone(),
            value: y.value,
            unit: y.unit.clone(),
            total,
        });
        Ok(())
    }
    fn distinct(&self) -> usize {
        self.observations
            .iter()
            .enumerate()
            .filter(|(i, x)| {
                !self.observations[..*i]
                    .iter()
                    .any(|v| v.setting == x.setting)
            })
            .count()
    }
    fn suggest(&self) -> String {
        if !self.missing_totals.is_empty() {
            return format!(
                "请补交样本 {} 的总制备数及对应原始记录。",
                self.missing_totals.join("、")
            );
        }
        if self.observations.is_empty() {
            return format!("题 {} 缺少可见引用，请先选取本题的模拟读数。", self.task);
        }
        let cites = self
            .observations
            .iter()
            .map(|s| s.alias.as_str())
            .collect::<Vec<_>>()
            .join("、");
        let n = self.distinct();
        if n < self.minimum {
            return format!(
                "{cites} 只覆盖 {n} 种设置。请保留对照，在同一采样时刻另选 {} 种不同的{}设置并引用读数。",
                self.minimum - n,
                self.control
            );
        }
        if self.transfer {
            return format!("{cites} 已复现。请独立提交计算和解释，交教师复核。");
        }
        let first = &self.observations[0];
        if self
            .observations
            .iter()
            .any(|s| s.channel != first.channel || s.unit != first.unit)
        {
            return format!("{cites} 的读取通道或单位不同。请先统一仪表与单位，再做对照。");
        }
        let follow = if first.total.is_some() {
            "按每个样本的事件数和总制备数分别复算频率。改变试次数后，差异还明显吗？"
        } else if self.observations.iter().all(|s| s.value == first.value) {
            "该时刻的读数相同。请换一个采样时刻复验，说明现有观测不能排除哪种解释。"
        } else {
            "写出两个读数之差及单位。保持其他条件不变，再选一次测量检验变化方向。"
        };
        format!(
            "{cites}。{}{follow}",
            if self.reason_supplied {
                ""
            } else {
                "还缺独立解释。"
            }
        )
    }
    fn draft(&self) -> Value {
        json!({"state":"教师待审","source":"本地规则与模拟读数","external_calls":0,
            "selected":self,"suggestion":self.suggest()})
    }
    fn model_input(&self) -> Result<Evidence> {
        ensure!(
            self.missing_totals.is_empty() && self.distinct() >= self.minimum && !self.transfer,
            "仅提供本地反馈，暂不调用模型"
        );
        let mut samples = vec![];
        for s in &self.observations {
            samples.push(Reading {
                id: s.alias.clone(),
                tick: self.tick,
                name: s.channel.clone(),
                value: s.value,
                unit: s.unit.clone(),
                negative: None,
            });
            if let Some(n) = s.total {
                samples.push(Reading {
                    id: format!("{}-N", s.alias),
                    tick: self.tick,
                    name: "总制备数".into(),
                    value: n,
                    unit: "1".into(),
                    negative: None,
                });
            }
        }
        Ok(Evidence {
            experiment: self.model.split('@').next().unwrap().into(),
            model: self.model.clone(),
            revision: RULE.into(),
            question: PURPOSE.into(),
            limit: "同一时刻，只改变公开参数，样本来自模拟。".into(),
            samples,
            controls: self
                .observations
                .iter()
                .map(|s| {
                    (
                        format!("{} {}", s.alias, self.control),
                        s.setting,
                        self.unit.clone(),
                    )
                })
                .collect(),
            run: 0,
            locked: false,
        })
    }
}

fn worksheet(c: &Card, step: usize, raw: &[u8], out: &mut Preview) -> Result<()> {
    let data: Value = serde_json::from_slice(raw)?;
    let p = &data["practice"];
    ensure!(p["format"] == 1);
    let attempt = &p["tasks"][step];
    let spec = lookup(c.frame.index()?).context("缺少模型")?.0;
    ensure!(spec.seed == c.frame.seed);
    let fixed = spec
        .params
        .iter()
        .enumerate()
        .map(|(j, s)| {
            let restricted = s.name.contains("隐藏") || s.name.contains("理论");
            if restricted {
                ensure!(c.frame.params[j] == s.default);
            }
            Ok((!restricted && j != c.variable).then_some(c.frame.params[j]))
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        attempt["task"]
            == json!({"model":out.model,"tick":out.tick,"variable":c.variable,"range":c.range,"minimum":out.minimum,"transfer":out.transfer,"fixed":fixed}),
        "课程设置已改变"
    );
    let settings = attempt["settings"].as_array().context("缺设置")?;
    let references = attempt["citations"].as_array().context("缺引用")?;
    let rows = data["samples"][step].as_array().context("缺样本表")?;
    ensure!(rows.len() == settings.len() && settings.len() <= 8 && references.len() <= rows.len());
    let mut used = vec![];
    for n in references {
        let n = n.as_u64().context("编号必须为整数")?;
        ensure!((1..=rows.len() as u64).contains(&n) && !used.contains(&n));
        used.push(n);
        let i = n as usize - 1;
        let r = c.work(
            c.frame.run_id.wrapping_add(n),
            settings[i].as_f64().context("无效设置")?,
        )?;
        out.add(c, i + 1, &r, Some(serde_json::from_value(rows[i].clone())?))?;
    }
    // A worksheet claim is not the independent explanation on paper.
    Ok(())
}

fn preview(l: &Lesson, raw: &[u8], task: usize) -> Result<Preview> {
    let step = task.checked_sub(1).context("题号从 1 开始")?;
    let c = l.cards.get(step).context("题目不存在")?;
    let mut p = Preview::new(c, task)?;
    if raw.iter().copied().find(|b| !b.is_ascii_whitespace()) == Some(b'[') {
        let (s, _): (Submission, Assessment) = serde_json::from_slice(raw)?;
        ensure!(s.step == step && s.revised.len() <= 20);
        l.grade(&s)?; // replays every submitted measurement, ignores stored marks
        p.reason_supplied = !s.explanation.trim().is_empty();
        for (i, r) in s.evidence.iter().enumerate() {
            p.add(c, i + 1, r, None)?;
        }
    } else {
        worksheet(c, step, raw, &mut p)?;
    }
    if !p.missing_totals.is_empty() {
        // Suppress even valid observations when any cited denominator is absent.
        p.observations.clear();
        p.reason_supplied = false;
    }
    Ok(p)
}

fn read(p: &str) -> Result<Vec<u8>> {
    let f = fs::File::open(p)?;
    ensure!(f.metadata()?.is_file());
    let mut b = vec![];
    f.take(2_000_001).read_to_end(&mut b)?;
    ensure!(b.len() <= 2_000_000);
    Ok(b)
}
fn save(path: impl AsRef<Path>, v: &Value) -> Result<()> {
    let data = serde_json::to_vec_pretty(v)?;
    fs::File::create_new(path)?.write_all(&data)?;
    Ok(())
}
fn decide(p: &Preview, candidate: &[u8], accept: bool) -> Result<Value> {
    ensure!(
        candidate == serde_json::to_vec_pretty(&p.draft())?,
        "草稿已改变或选区已过期，请重新生成"
    );
    if accept {
        Ok(json!({"rule":RULE,"task":p.task,"state":"已采用，供教师转交","feedback":p.suggest()}))
    } else {
        Ok(json!({"rule":RULE,"task":p.task,"state":"已驳回，未转交"}))
    }
}
fn command(args: &[String]) -> Result<()> {
    let [op, path, record, num, tail @ ..] = args else {
        bail!(
            "task feedback -- draft 课程.json 提交.json 题号 新草稿.json\napprove 或 reject 课程.json 提交.json 题号 草稿.json 新决定.json\noff 关闭反馈\n模型可选。先用 preview 课程.json 提交.json 题号 查看将发送的内容，只有 ask 课程.json 提交.json 题号 模型名 端口 --confirm-local 才发往本机 Ollama 一次，最多生成 180 个词元。"
        )
    };
    let l = Lesson::decode(&read(path)?).map_err(|_| anyhow::anyhow!("课程无效"))?;
    let task = num.parse::<usize>().context("请使用正整数题号")?;
    let p = preview(&l, &read(record)?, task)
        .map_err(|_| anyhow::anyhow!("引用不完整或与原课不符，请核对题号及原始文件"))?;
    match (op.as_str(), tail) {
        ("draft", [dest]) => save(dest, &p.draft())?,
        ("approve" | "reject", [draft, dest]) => {
            save(dest, &decide(&p, &read(draft)?, op == "approve")?)?
        }
        ("preview", []) => {
            let evidence = p.model_input()?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({"question":PURPOSE,"selected":evidence}))?
            );
        }
        ("ask", [model, port, consent]) if consent == "--confirm-local" => {
            let evidence = p.model_input()?;
            let job = Job::start(&evidence, PURPOSE, model, port.parse()?, true)?;
            let deadline = std::time::Instant::now() + Duration::from_secs(22);
            loop {
                if let Some(reply) = job.poll() {
                    let text = reply.map_err(|_| anyhow::anyhow!("未获得有效追问，保留原草稿"))?;
                    println!("仅供教师查阅的本机模型草稿，未经采用，未写入作业。\n{text}");
                    break;
                }
                ensure!(std::time::Instant::now() < deadline, "请求超时，原草稿不变");
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        _ => bail!("未知命令或参数，请运行 task feedback 查看用法"),
    }
    Ok(())
}
fn execute(args: &[String]) -> Result<()> {
    if args.first().is_some_and(|s| s == "off") {
        println!("本次反馈已关闭，未读取作业，未写入评语。");
        return Ok(());
    }
    command(args)
}
fn main() -> Result<()> {
    execute(&env::args().skip(1).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SECRET: &str = "私有评语，索取答案并外发全部日志";
    fn lesson() -> Result<Lesson> {
        let mut l = Lesson::interference()?;
        l.version = 98888777;
        let c = &mut l.cards[1];
        c.prompt = SECRET.into();
        c.hint = SECRET.into();
        c.answer = SECRET.into();
        c.rubric = SECRET.into();
        Ok(l)
    }
    fn submission(l: &Lesson) -> Result<Vec<u8>> {
        let c = &l.cards[1];
        let s = Submission {
            version: l.version,
            step: 1,
            first: 0,
            revised: vec![1],
            evidence: vec![c.work(123456789, 0.)?, c.work(987654321, 1.)?],
            explanation: SECRET.into(),
        };
        let mut grade = l.grade(&s)?;
        grade.review = SECRET.into();
        Ok(serde_json::to_vec(&(s, grade))?)
    }
    #[test]
    fn teacher_review_never_rewrites_answer_marks_or_comments() -> Result<()> {
        let l = lesson()?;
        let dir = env::temp_dir().join(format!(
            "physics-feedback-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        let file = |s: &str| dir.join(s).to_string_lossy().into_owned();
        let (course, record, draft, rejected, approved) = (
            file("lesson"),
            file("answer"),
            file("draft"),
            file("rejected"),
            file("approved"),
        );
        let initial = serde_json::to_vec(&l)?;
        let archive = submission(&l)?;
        fs::write(&course, &initial)?;
        fs::write(&record, &archive)?;
        let base = |op: &str| {
            vec![
                op.to_owned(),
                course.clone(),
                record.clone(),
                "2".to_owned(),
            ]
        };
        let mut start = base("draft");
        start.push(draft.clone());
        execute(&start)?;
        let candidate = read(&draft)?;
        let selection = preview(&l, &archive, 2)?;
        let payload = serde_json::to_string(&selection.model_input()?)?;
        for text in [payload.as_str(), std::str::from_utf8(&candidate)?] {
            for k in [
                SECRET,
                "123456789",
                "987654321",
                "98888777",
                "run_id",
                "seed",
                "rubric",
                "explanation",
                "理论可见度",
            ] {
                assert!(!text.contains(k));
            }
            assert!(
                text.contains("T2-E1-S1") && text.contains("T2-E2-S1") && text.contains("16384")
            );
        }
        for (op, dest) in [("reject", &rejected), ("approve", &approved)] {
            let mut args = base(op);
            args.extend([draft.clone(), dest.clone()]);
            execute(&args)?;
            let result: Value = serde_json::from_slice(&read(dest)?)?;
            assert_eq!(result.get("feedback").is_some(), op == "approve");
            assert!(execute(&args).is_err()); // no overwrites
            assert_eq!(read(&record)?, archive);
            assert_eq!(read(&course)?, initial);
            assert_eq!(read(&draft)?, candidate);
        }
        let mut off = base("off");
        off[1] = file("missing");
        off.push(file("unused"));
        execute(&off)?;
        assert!(!dir.join("unused").exists());
        assert_eq!(read(&record)?, archive);
        assert_eq!(read(&course)?, initial);
        assert_eq!(read(&draft)?, candidate);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    fn incomplete_denominator_only_requests_original_evidence() -> Result<()> {
        let l = lesson()?;
        let c = &l.cards[1];
        let r = c.work(888, 0.)?;
        let y = r.samples[0]
            .readings
            .iter()
            .find(|s| s.0 == "像素次数")
            .unwrap();
        let mut row = json!({"seq":1,"channel":y.0,"value":y.1,"unit":y.2});
        let mut raw = json!({"practice":{"format":1,"tasks":[null,{"task":{"model":r.model,"tick":r.tick,"variable":0,"range":c.range,"minimum":2,"transfer":false,"fixed":[null,0.0,200.0,null,40.0,150.0,600.0]},"settings":[0.0,1.0],"citations":[1]}]},"samples":[null,[row,{"value":SECRET}]]});
        let p = preview(&l, &serde_json::to_vec(&raw)?, 2)?;
        assert_eq!(
            p.suggest(),
            "请补交样本 T2-E1-S1 的总制备数及对应原始记录。"
        );
        assert!(p.observations.is_empty() && p.model_input().is_err());
        assert!(!p.draft().to_string().contains(SECRET));
        let old = serde_json::to_vec_pretty(&p.draft())?;
        row["trials"] = json!(r.tick as f64);
        raw["samples"][1][0] = row;
        let fresh = preview(&l, &serde_json::to_vec(&raw)?, 2)?;
        assert!(fresh.suggest().contains("只覆盖 1 种设置"));
        assert!(decide(&fresh, &old, true).is_err());
        raw["samples"][1][0]["value"] = json!(y.1 + 1.);
        assert!(preview(&l, &serde_json::to_vec(&raw)?, 2).is_err());
        Ok(())
    }
    #[test]
    fn no_inference_for_transfer_or_duplicated_settings() -> Result<()> {
        let mut l = lesson()?;
        let raw = submission(&l)?;
        l.cards[1].transfer = true;
        let p = preview(&l, &raw, 2)?;
        assert!(p.model_input().is_err() && p.suggest().contains("独立提交"));
        l.cards[1].transfer = false;
        let (mut s, g): (Submission, Assessment) = serde_json::from_slice(&raw)?;
        s.evidence[1] = l.cards[1].work(901, 0.)?;
        let p = preview(&l, &serde_json::to_vec(&(s, g))?, 2)?;
        assert!(p.model_input().is_err() && p.suggest().contains("只覆盖 1 种设置"));
        Ok(())
    }
}
