//! Offline worksheet editor. The public format is deliberately independent of
//! Lesson, Submission and Recipe. Never serialize a teacher object into it.
#[path = "handout/audit.rs"]
mod audit;
#[path = "handout/gates.rs"]
mod gates;
use anyhow::{Context, Result, bail, ensure};
use model::{
    course::{Assessment, Card, Lesson, Submission},
    lab::{CATALOG, Recipe, lookup},
    mentor::Evidence,
};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{Read, Write},
    path::Path,
};

const RULE: u8 = 1;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    model: String,
    tick: u64,
    variable: usize,
    range: [f64; 2],
    fixed: Vec<Option<f64>>,
    minimum: usize,
    transfer: bool,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
enum Claim {
    支持,
    反驳,
    证据不足,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    task: Question,
    first: Option<i8>,
    revisions: Vec<i8>,
    settings: Vec<f64>,
    citations: Vec<usize>,
    claim: Option<Claim>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Practice {
    format: u8,
    tasks: Vec<Attempt>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Datum {
    seq: u64,
    channel: String,
    value: f64,
    unit: String,
    trials: Option<f64>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    practice: Practice,
    samples: Vec<Vec<Datum>>,
}

// Treat the archive and all free text as private. Only transfer controlled
// settings. A private RNG stream or fault cannot be represented by this format.
fn project(c: &Card) -> Result<Question> {
    let (spec, _) = lookup(c.frame.index()?).context("缺少模型")?;
    ensure!(spec.seed == c.frame.seed, "自定义随机流仅限原课复验");
    let mut fixed = vec![];
    for (j, p) in spec.params.iter().enumerate() {
        let hidden = p.name.contains("隐藏") || p.name.contains("理论");
        if hidden {
            ensure!(
                j != c.variable && c.frame.params[j] == p.default,
                "含受限设置，请在原课操作"
            );
        }
        fixed.push((!hidden && j != c.variable).then_some(c.frame.params[j]));
    }
    Ok(Question {
        model: c.frame.model.clone(),
        tick: c.frame.tick,
        variable: c.variable,
        range: c.range,
        fixed,
        minimum: c.min_samples,
        transfer: c.transfer,
    })
}

fn prepare(l: &Lesson) -> Result<Practice> {
    l.check()?;
    let tasks = l
        .cards
        .iter()
        .map(|c| {
            Ok(Attempt {
                task: project(c)?,
                first: None,
                revisions: vec![],
                settings: vec![],
                citations: vec![],
                claim: None,
            })
        })
        .collect::<Result<_>>()?;
    Ok(Practice {
        format: RULE,
        tasks,
    })
}

fn restore(q: &Question) -> Result<Card> {
    let i = CATALOG
        .iter()
        .position(|(code, _)| format!("{code}@1") == q.model)
        .context("模型版本不可用，保留纸本记录")?;
    let mut r = Recipe::new(i, 1, protocol::Source::Example).context("模型未注册")?;
    ensure!(q.fixed.len() == r.params.len() && q.variable < r.params.len() && q.tick <= r.clock.1);
    for (x, fixed) in r.params.iter_mut().zip(&q.fixed) {
        if let Some(v) = fixed {
            *x = *v;
        }
    }
    // The variable is never sent as a private initial value. Find a legal
    // in-range start before re-pinning, including discrete selector ranges.
    let [lo, hi] = q.range;
    let spec = lookup(i).context("缺少模型")?.0;
    ensure!(lo >= spec.params[q.variable].min && hi <= spec.params[q.variable].max && lo < hi);
    ensure!(
        [r.params[q.variable], lo, hi, lo.ceil(), hi.floor()]
            .into_iter()
            .any(|v| {
                r.params[q.variable] = v;
                (lo..=hi).contains(&v) && spec.valid(&r.params)
            }),
        "范围内无有效设置"
    );
    r.tick = q.tick;
    let mut c = Card::pin(&r, q.tick)?;
    c.select(q.variable)?;
    c.range = q.range;
    c.min_samples = q.minimum;
    c.transfer = q.transfer;
    c.check()?;
    ensure!(project(&c)? == *q, "公开设置不匹配");
    Ok(c)
}

fn sample(r: &Recipe) -> Result<Datum> {
    sample_at(r, 0)
}
fn sample_at(r: &Recipe, index: usize) -> Result<Datum> {
    let entry = r.samples.get(index).context("缺少读数")?;
    let public = Evidence::selected(r, entry.seq, 1, false)?;
    let channel = match r.experiment.as_str() {
        "MEC-02" => Some("水平位移"),
        "MEC-06" => Some("最近扫面"),
        "EM-05" => Some("环量"),
        "THM-01" => Some("甲平均动能"),
        "THM-04" => Some("分箱熵"),
        "FLU-05" => Some("剪应力"),
        "OPT-01" => Some("像素均强"),
        "QM-01" => Some("像素次数"),
        "QM-07" => Some("末数"),
        "QO-01" => Some("符合数"),
        "REL-08" => Some("差分"),
        "MAT-08" => Some("最小隙"),
        "HEP-03" => Some("存活数"),
        "HEP-07" => Some("局域荷"),
        _ => None,
    };
    let y = public
        .samples
        .iter()
        .find(|s| channel.is_none_or(|k| k == s.name))
        .context("该帧无公开读数")?;
    let trials = match r.experiment.as_str() {
        "QM-01" | "QO-01" | "QM-07" | "HEP-03" => {
            let key = match r.experiment.as_str() {
                "QM-01" => "有效制备",
                "QM-07" => "初数",
                "HEP-03" => "总数",
                _ => "制备",
            };
            let n = entry
                .readings
                .iter()
                .find(|x| x.0 == key)
                .context("请补总制备数")?
                .1;
            ensure!(
                (r.experiment == "HEP-03" || n == entry.tick as f64)
                    && y.value >= 0.
                    && y.value <= n
            );
            Some(n)
        }
        "QO-03" | "QO-07" => {
            let n = entry.tick as f64;
            ensure!(y.value >= 0. && y.value <= n);
            Some(n)
        }
        _ => None,
    };
    Ok(Datum {
        seq: entry.seq,
        channel: y.name.clone(),
        value: y.value,
        unit: y.unit.clone(),
        trials,
    })
}
fn work(c: &Card, i: usize, x: f64) -> Result<Recipe> {
    let run = c.work(c.frame.run_id.wrapping_add(1 + i as u64), x)?;
    Recipe::restore(&serde_json::to_string(&run)?)
}
fn compute(c: &Card, a: &Attempt) -> Result<Vec<Datum>> {
    ensure!(project(c)? == a.task && a.settings.len() <= 8 && a.revisions.len() <= 20);
    ensure!(a.first.is_some() || a.revisions.is_empty());
    ensure!(
        a.first
            .iter()
            .chain(&a.revisions)
            .all(|x| (-1..=1).contains(x))
    );
    ensure!(
        a.citations.len() <= a.settings.len()
            && a.citations
                .iter()
                .enumerate()
                .all(|(i, n)| (1..=a.settings.len()).contains(n) && !a.citations[..i].contains(n))
    );
    a.settings
        .iter()
        .enumerate()
        .map(|(i, &x)| sample(&work(c, i, x)?))
        .collect()
}
fn repeat(p: Practice) -> Result<Log> {
    ensure!(
        p.format == RULE && (1..=16).contains(&p.tasks.len()),
        "不兼容的练习单，请保留可读记录"
    );
    let samples = p
        .tasks
        .iter()
        .map(|a| compute(&restore(&a.task)?, a))
        .collect::<Result<_>>()?;
    Ok(Log {
        practice: p,
        samples,
    })
}

fn reference(step: usize, i: usize, s: &Datum) -> String {
    format!("T{}-E{}-S{}", step + 1, i + 1, s.seq)
}
fn rows(step: usize, settings: &[f64], data: &[Datum]) -> String {
    let mut out =
        String::from("|题号与运行样本|设置|仪表|读数|单位|总制备|\n|---|---:|---|---:|---|---:|\n");
    for (i, (x, s)) in settings.iter().zip(data).enumerate() {
        let n = s.trials.map_or_else(|| "—".into(), |n| n.to_string());
        out += &format!(
            "|{}|{x}|{}|{}|{}|{n}|\n",
            reference(step, i, s),
            s.channel,
            s.value,
            s.unit
        );
    }
    out.push('\n');
    out
}
fn heading(step: usize, c: &Card) -> Result<String> {
    let i = c.frame.index()?;
    let (s, _) = lookup(i).context("缺少模型")?;
    let p = &s.params[c.variable];
    let kind = if c.transfer { "迁移" } else { "探究" };
    let when = if s.trials {
        format!("第 {} 次制备", c.frame.tick)
    } else {
        format!("{} s", s.time(c.frame.tick))
    };
    let mut text = format!(
        "## T{} · {kind} · {} · {}\n\n在 {when} 读表。只调节{}，范围 {} 至 {} {}。至少比较 {} 组不同设置。\n\n",
        step + 1,
        c.frame.model,
        CATALOG[i].1,
        p.name,
        c.range[0],
        c.range[1],
        p.unit,
        c.min_samples
    );
    for (v, a) in project(c)?.fixed.iter().zip(&s.params) {
        if let Some(x) = v {
            let unit = if a.unit == "1" { "" } else { a.unit };
            text += &format!("{} {x} {unit}　", a.name);
        }
    }
    text += "\n\n";
    Ok(text)
}

const RUBRIC: &str = "本地规则第 1 版。T 表示题号，E 表示本题第几次调参，S 表示该运行内的样本序号，均为本稿别名。\n\n- 记录首次预测及修订，预测方向不计对错。\n- 按不同设置数检查证据。统计题需同时给出事件数与总制备数。证据不足时补测，不能按概念错误扣分。\n- 教师核对引用、单位、计算、竞争解释与变式。判断是否采用反馈，签注理由并另存新稿。教师保留原课及评语。\n\n";

fn draft(l: &Lesson) -> Result<(Practice, String, String)> {
    let p = prepare(l)?;
    let mut sheet = String::from(
        "# 匿名实验练习单\n\n可在纸面作答，或在 practice.json 中只编辑作答字段。请勿填写身份信息。\n\n先填 first，再把不超过八个设置填进 settings，运行 task handout -- repeat practice.json 新目录。修改预测时依次追加到 revisions。方向用 -1、0、1 表示下降、难以区分、上升。跳过预测时保留 null。\n\n根据测得的样本填写 citations，例如 [1, 2] 引用本题前两次测量。claim 可填 \"支持\"、\"反驳\" 或 \"证据不足\"。再次复验请用新目录。另在纸面写明推理。\n\n",
    );
    let mut key = format!(
        "# 教师复核草稿\n\n来源为本地课程关键帧与登记的物理模型。以下为重新制备的模拟样本，仅供教师审阅，不计入作答。未调用模型服务。请结合原课目标编辑、检查后，只发放 student 目录。修改条件须从原教案另存后重新生成。\n\n{RUBRIC}"
    );
    for (step, c) in l.cards.iter().enumerate() {
        let h = heading(step, c)?;
        sheet += &h;
        key += &h;
        let (s, _) = lookup(c.frame.index()?).context("模型未注册")?;
        let param = &s.params[c.variable];
        let [lo, hi] = c.range;
        let mut values = Vec::new();
        for x in [lo, hi, lo.ceil(), hi.floor(), c.frame.params[c.variable]] {
            let mut settings = c.frame.params.clone();
            settings[c.variable] = x;
            if (lo..=hi).contains(&x) && s.valid(&settings) && !values.contains(&x) {
                values.push(x);
            }
            if values.len() == 2 {
                break;
            }
        }
        let readings = values
            .iter()
            .enumerate()
            .map(|(i, &x)| sample(&work(c, i, x)?))
            .collect::<Result<Vec<_>>>()?;
        let y = readings.first().context("无有效设置")?;
        let target = if y.trials.is_some() {
            format!("{}占总制备的比例", y.channel)
        } else {
            y.channel.clone()
        };
        if c.transfer {
            sheet += &format!(
                "独立完成变式。改变{}后，{}怎样变化？用新的测量说明先前结论在哪些条件下仍成立。\n\n",
                param.name, target
            );
        } else {
            sheet += &format!(
                "**直观**  从第一组设置改到第二组，你预期{}怎样变化？\n\n**定量**  比较两次结果，引用样本编号并写出差值、计算过程与单位。\n\n**进阶**  {} 现有两组数据能回答这个问题吗？再设计一次观测，排除另一种解释。\n\n",
                target, s.question
            );
            let hint = match c.frame.experiment.as_str() {
                "OPT-01" => "记录屏坐标。只测一个位置能判断整块屏上的亮纹移动了吗？",
                "QM-01" => "先在同一像素比较事件数，再核对两轮有效制备次数。下一次落点有多确定？",
                "QO-01" => "确认两轮使用同一读出模式。检查三格计数之和再比较两轮。",
                _ => "先写下哪些控制量保持不变，再确认第二次读数来自相同的仪表与时刻。",
            };
            sheet += &format!(
                "提示一　把两次测量分开记录，先不要改写第一次预测。\n\n提示二　{hint}\n\n"
            );
        }
        sheet += &format!(
            "|样本编号|{}（{}）|{}（{}）|总制备（适用时）|复算|\n|---|---|---|---|---|\n",
            param.name, param.unit, y.channel, y.unit
        );
        for _ in 0..c.min_samples {
            sheet += "|　　　|　　　|　　　|　　　|　　　|\n";
        }
        sheet += "\n首次预测 ______　修订及原因 ______　引用样本 ______\n\n计算与解释 ______________________________________________\n\n";
        key += &format!("原理适用范围　{}\n\n", s.limit);
        key += &rows(step, &values, &readings);
        if readings.iter().any(|d| d.trials == Some(0.)) {
            key += "总制备为零，请先延后检查点。暂缓解释。\n\n";
        }
        if values.len() < 2 {
            key += "当前范围不足以做两次独立设置，请重新编排。\n\n";
        }
        key += "空间批注草案　";
        if let Some((pos, _)) = c
            .frame
            .frame(c.frame.tick)?
            .handles
            .iter()
            .find(|(_, j)| *j == c.variable)
        {
            key += &format!(
                "在原关键帧的{}控件旁标记「只改变此量」。实验台局部坐标为 ({:.3}, {:.3}, {:.3})，无长度标定。\n\n",
                param.name, pos[0], pos[1], pos[2]
            );
        } else {
            key += "未找到对应的空间控件，请在参数栏标记。\n\n";
        }
        key += "[ ] 题意明确　[ ] 范围可操作　[ ] 学生稿已审阅　[ ] 采纳　[ ] 驳回\n\n理由与调整 __________________________\n\n";
    }
    Ok((p, sheet, key))
}

fn counts(a: &Attempt, observed: &[Datum]) -> String {
    let mut distinct = vec![];
    for &x in &a.settings {
        if !distinct.contains(&x) {
            distinct.push(x);
        }
    }
    let mut notes = format!(
        "共 {} 个不同设置，要求至少 {} 个。\n\n",
        distinct.len(),
        a.task.minimum
    );
    if observed.iter().any(|s| s.trials == Some(0.)) {
        notes += "总制备为零。请先补测，再比较事件频率。\n\n";
    } else if distinct.len() < a.task.minimum {
        notes += "保留已有观测，在允许范围另选不同设置补测。\n\n";
    }
    notes
}
fn report(log: &Log, lesson: Option<&Lesson>) -> Result<String> {
    let p = &log.practice;
    ensure!(
        p.format == RULE && (1..=16).contains(&p.tasks.len()) && log.samples.len() == p.tasks.len()
    );
    let mut text = if let Some(l) = lesson {
        ensure!(p.tasks.len() == l.cards.len());
        format!(
            "# 匿名作业复核\n\n{RUBRIC}按所选教案逐题复算。匿名记录不证明身份、作答顺序或原课归属，文字推理请另行审阅。\n\n"
        )
    } else {
        String::from(
            "# 我的离线模拟读数\n\n每个样本均由新的参数分支生成。相同设置重做会复现同一随机流，请勿把复现当成独立试验。\n\n",
        )
    };
    for (step, (a, observed)) in p.tasks.iter().zip(&log.samples).enumerate() {
        let c = if let Some(l) = lesson {
            let c = &l.cards[step];
            let expected = compute(c, a)?;
            ensure!(expected.len() == observed.len());
            for (i, (got, want)) in observed.iter().zip(&expected).enumerate() {
                if got.trials.is_none() && want.trials.is_some() {
                    bail!("{} 缺总制备数，请补原始证据", reference(step, i, want));
                }
                ensure!(
                    got == want,
                    "{} 读数与教案复算不符",
                    reference(step, i, want)
                );
            }
            c.clone()
        } else {
            restore(&a.task)?
        };
        text += &heading(step, &c)?;
        text += &rows(step, &a.settings, observed);
        text += &counts(a, observed);
        let first = a.first.map_or_else(|| "跳过".into(), |n| n.to_string());
        text += &format!("首次预测 {first}，修订 {:?}。引用", a.revisions);
        let mut cited = vec![];
        for &n in &a.citations {
            text += &format!(" {} ", reference(step, n - 1, &observed[n - 1]));
            let v = a.settings[n - 1];
            if !cited.contains(&v) {
                cited.push(v);
            }
        }
        if cited.len() < a.task.minimum {
            text += "待补足不同条件的引用";
        }
        text += "。\n\n";
        let conclusion = match a.claim {
            Some(Claim::支持) => "支持",
            Some(Claim::反驳) => "反驳",
            Some(Claim::证据不足) => "证据不足",
            None => "尚未填写",
        };
        text += &format!("对首次预测的判断为{conclusion}。\n\n");
        if lesson.is_some() {
            text += "[ ] 样本引用充分　[ ] 计算与单位正确　[ ] 解释可信　[ ] 退回复验\n\n教师理由与修订 ______________________\n\n";
        }
    }
    Ok(text)
}

fn original(l: &Lesson, s: &Submission) -> Result<String> {
    // Ignore the archived grade. Only the original course can authorize evidence.
    ensure!(s.revised.len() <= 20);
    let grade = l.grade(s)?;
    let c = &l.cards[s.step];
    let values = s
        .evidence
        .iter()
        .map(|r| r.params[c.variable])
        .collect::<Vec<_>>();
    let data = s.evidence.iter().map(sample).collect::<Result<Vec<_>>>()?;
    let msg = if data.iter().any(|v| v.trials == Some(0.)) {
        "需补总制备数"
    } else if grade.qualified {
        "原课证据门槛已达，推理待审"
    } else {
        "补充不同条件的样本及解释"
    };
    Ok(format!(
        "# 原课匿名复核\n\n{RUBRIC}{}{}首次预测 {}，修订 {:?}。\n\n{msg}。原解释仅保存在教师原件。\n\n教师采纳或驳回及理由 ___________________\n",
        heading(s.step, c)?,
        rows(s.step, &values, &data),
        s.first,
        s.revised
    ))
}

fn read(path: &str) -> Result<Vec<u8>> {
    let f = fs::File::open(path)?;
    ensure!(f.metadata()?.is_file());
    let mut raw = vec![];
    f.take(2_000_001).read_to_end(&mut raw)?;
    ensure!(raw.len() <= 2_000_000);
    Ok(raw)
}
fn save(p: &Path, data: impl AsRef<[u8]>) -> Result<()> {
    fs::File::create_new(p)?.write_all(data.as_ref())?;
    Ok(())
}
fn lesson(path: &str) -> Result<Lesson> {
    Lesson::decode(&read(path)?)
        .map_err(|_| anyhow::anyhow!("课程数据或版本不兼容，请保留原件，只读查看"))
}
fn publish(l: &Lesson, dir: &Path) -> Result<()> {
    let (p, sheet, key) = draft(l)?;
    fs::create_dir(dir)?;
    let teacher = dir.join("teacher");
    let student = dir.join("student");
    fs::create_dir(&teacher)?;
    fs::create_dir(&student)?;
    save(&teacher.join("review.md"), key)?;
    save(
        &student.join("practice.json"),
        serde_json::to_vec_pretty(&p)?,
    )?;
    save(&student.join("worksheet.md"), sheet)?;
    println!("已生成教师复核稿。审定后请仅分发 student 目录。");
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [op, paths, dir, ids @ ..] if op == "audit" => {
            audit::run(Path::new(paths), Path::new(dir), ids)?
        }
        [op, dir] if op == "gates" => gates::generate(Path::new(dir))?,
        [op, record, dest] if op == "check-gates" => {
            let text = gates::check(&read(record)?)?;
            save(Path::new(dest), text)?;
        }
        [op, dir] if op == "demo" => publish(&Lesson::interference()?, Path::new(dir))?,
        [op, path, dir] if op == "write" => publish(&lesson(path)?, Path::new(dir))?,
        [op, path, dir] if op == "repeat" => {
            let p = serde_json::from_slice(&read(path)?)
                .map_err(|_| anyhow::anyhow!("练习单无效，请检查版本与作答字段"))?;
            let log = repeat(p)?;
            let text = report(&log, None)?;
            let dir = Path::new(dir);
            fs::create_dir(dir)?;
            save(&dir.join("record.md"), text)?;
            save(&dir.join("record.json"), serde_json::to_vec_pretty(&log)?)?;
            println!("已生成读数表和匿名记录，请在本地检查后交教师复核。");
        }
        [op, path, record, dest] if op == "review" => {
            let l = lesson(path)?;
            let raw = read(record)?;
            let text = if let Ok(log) = serde_json::from_slice::<Log>(&raw) {
                report(&log, Some(&l))?
            } else {
                let (s, _): (Submission, Assessment) = serde_json::from_slice(&raw)
                    .map_err(|_| anyhow::anyhow!("未识别的记录格式"))?;
                original(&l, &s)?
            };
            save(Path::new(dest), text)?;
            println!("已按原课复算，解释与反馈由教师审阅。");
        }
        _ => bail!(
            "task handout -- demo 新目录\n或使用 write 教案.json 新目录\nrepeat practice.json 新目录\nreview 教案.json 记录.json 新文件.md\ngates 新目录\ncheck-gates 作答.json 新文件.md\naudit dist/paths 新目录 [实验编号 ...]"
        ),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_only_and_replay_without_key() -> Result<()> {
        let mut l = Lesson::interference()?;
        let private = "不得转发";
        l.version = 9812442;
        let c = &mut l.cards[0];
        c.frame.run_id = 9812443;
        for text in [&mut c.prompt, &mut c.hint, &mut c.answer, &mut c.rubric] {
            *text = private.into();
        }
        let (mut p, sheet, key) = draft(&l)?;
        let public = format!("{}\n{sheet}", serde_json::to_string(&p)?);
        for forbidden in [
            private,
            "981244",
            "run_id",
            "seed",
            "source",
            "answer",
            "预测值",
            "路径区分度",
            "理论可见度",
            "T1-E1-S1",
        ] {
            assert!(!public.contains(forbidden), "{forbidden}");
        }
        assert!(key.contains("T1-E1-S1") && !key.contains(private));
        assert!(!sheet.split("## T3").last().unwrap().contains("提示"));
        for a in &mut p.tasks {
            a.first = Some(-1);
            a.revisions = vec![1];
            a.settings = a.task.range.to_vec();
            a.citations = vec![1, 2];
            a.claim = Some(Claim::证据不足);
        }
        let mut log = repeat(p)?;
        let text = report(&log, Some(&l))?;
        assert!(text.contains("T3-E2-S1") && text.contains("16384") && !text.contains(private));
        assert_eq!(log.samples[2][0].trials, Some(16384.));
        log.samples[2][0].trials = None;
        assert!(
            report(&log, Some(&l))
                .unwrap_err()
                .to_string()
                .contains("缺总制备数")
        );
        log.samples[0][0].value += 1.;
        assert!(
            report(&log, Some(&l))
                .unwrap_err()
                .to_string()
                .contains("T1-E1-S1")
        );
        Ok(())
    }
    #[test]
    fn assessment_is_recomputed_and_private_controls_denied() -> Result<()> {
        let mut l = Lesson::interference()?;
        let c = &l.cards[0];
        let mut s = Submission {
            version: l.version,
            step: 0,
            first: 0,
            revised: vec![1],
            evidence: vec![c.work(44, 25.)?, c.work(45, 25.)?],
            explanation: "私人文字".into(),
        };
        let text = original(&l, &s)?;
        assert!(text.contains("补充不同条件") && !text.contains("私人文字"));
        s.evidence[1] = c.work(45, 55.)?;
        assert!(original(&l, &s)?.contains("门槛已达"));
        s.evidence[1].samples[0].readings[0].1 += 1.;
        assert!(original(&l, &s).is_err());
        let r = Recipe::new(56, 33, protocol::Source::Example).unwrap();
        let mut c = Card::pin(&r, 0)?;
        c.select(3)?;
        l.cards = vec![c];
        assert!(prepare(&l).is_err());
        Ok(())
    }
}
