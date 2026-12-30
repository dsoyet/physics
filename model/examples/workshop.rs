//! EXT-17..19. Offline teacher and learner terminals using the real course
//! reader, branch measurements and rubric. No model, device, network or GUI.
use anyhow::{Context, Result, bail, ensure};
use model::{
    course::{Card, Lesson, Submission},
    lab::{Recipe, lookup},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead, Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const HELP: &str = "task workshop -- create 新课.json 光学记录.json 时刻 单粒子记录.json 试次
task workshop -- edit 原课.json 新课.json 题号 字段 内容
字段可用 prompt、hint、rubric、answer、minimum 或 range。range 接参数下标、下限、上限
task workshop -- publish 课程.json 学生包.json
task workshop -- preview 学生包.json
task workshop -- play 学生包.json 题号 新提交.json
task workshop -- review 课程.json 提交.json 新复盘.json
task workshop -- demo 新目录
题号从 1 开始，参数下标从 0 开始。课程只留教师端，复盘稿经教师核对后发放。";
const GUIDE: &str = "输入 等级 1/2/3，预测 -1/0/1，测量 参数值，复位，解释 文字，提交 或 退出。可先探索再作答，复位仅返回关键帧，保留本轮引用和预测历史。";
const SCHEMA: u32 = 1;

fn read(p: &Path) -> Result<Vec<u8>> {
    let f = fs::File::open(p)?;
    ensure!(f.metadata()?.is_file());
    let mut bytes = Vec::new();
    f.take(2_000_001).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 2_000_000, "文件过大");
    Ok(bytes)
}
fn save<T: Serialize>(p: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    ensure!(bytes.len() <= 2_000_000);
    fs::File::create_new(p)?.write_all(&bytes)?;
    Ok(())
}
fn fresh() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_micros()
        .try_into()?)
}
fn valid_text(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 256 && !s.chars().any(char::is_control)
}
fn at(s: &str) -> Result<usize> {
    s.parse::<usize>()?.checked_sub(1).context("题号从 1 开始")
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Question {
    prompt: String,
    hint: Option<String>,
    variable: usize,
    range: [f64; 2],
    minimum: usize,
    frame: Recipe,
    transfer: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Student {
    schema: u32,
    version: u64,
    cards: Vec<Question>,
}

impl Question {
    fn publish(c: &Card) -> Result<Self> {
        c.check()?;
        ensure!(
            valid_text(&c.rubric)
                && valid_text(&c.answer)
                && !c.prompt.contains(&c.answer)
                && (c.transfer || !c.hint.contains(&c.answer)),
            "题面或提示含参考答案，或教案含无效文本"
        );
        let mut frame = c.frame.clone();
        frame.samples.clear();
        frame.predictions.clear();
        frame.parent = None;
        let q = Self {
            prompt: c.prompt.clone(),
            hint: (!c.transfer).then(|| c.hint.clone()),
            variable: c.variable,
            range: c.range,
            minimum: c.min_samples,
            frame,
            transfer: c.transfer,
        };
        q.restore()?;
        Ok(q)
    }
    fn restore(&self) -> Result<Card> {
        let r = Recipe::restore(&serde_json::to_string(&self.frame)?)?;
        ensure!(
            matches!(r.experiment.as_str(), "OPT-01" | "QM-01")
                && r.samples.is_empty()
                && r.predictions.is_empty()
                && r.parent.is_none()
                && r.tick > 0,
            "仅支持已验证的双缝关键帧"
        );
        let (spec, _) = lookup(r.index()?).context("实验不可用")?;
        ensure!(r.seed == spec.seed, "本课程不导出自定义随机流");
        for (j, p) in spec.params.iter().enumerate() {
            if p.name.contains("理论") || p.name.contains("隐藏") {
                ensure!(
                    j != self.variable && r.params[j] == p.default,
                    "禁止开放答案层"
                );
            }
        }
        ensure!(
            valid_text(&self.prompt)
                && self.hint.is_some() != self.transfer
                && self.hint.as_deref().is_none_or(valid_text)
        );
        let c = Card {
            frame: r,
            variable: self.variable,
            range: self.range,
            prompt: self.prompt.clone(),
            hint: self.hint.clone().unwrap_or_else(|| "迁移练习".into()),
            min_samples: self.minimum,
            transfer: self.transfer,
            // Student commands cannot grade or reveal. The authoritative
            // answer and teacher rubric never enter the distributed document.
            answer: "教师复盘保留".into(),
            rubric: "仅由原课复核".into(),
        };
        c.check()?;
        for x in self.range {
            c.work(c.frame.run_id.wrapping_add(1), x)?;
        }
        Ok(c)
    }
    fn show(&self, level: u8) -> Result<String> {
        ensure!((1..=3).contains(&level));
        let (spec, _) = lookup(self.frame.index()?).context("课程不可用")?;
        let p = &spec.params[self.variable];
        let mut text = format!(
            "{}　{}　{}",
            self.frame.model,
            ["直观", "定量", "进阶"][level as usize - 1],
            self.prompt
        );
        if level >= 2 {
            text += &format!(
                "\n关键帧 {} / {}。{} 取 {} 至 {} {}，最少 {} 组不同设置。",
                self.frame.tick,
                self.frame.clock.1,
                p.name,
                self.range[0],
                self.range[1],
                p.unit,
                self.minimum
            );
            for (j, param) in spec.params.iter().enumerate() {
                if j != self.variable && !param.name.contains("理论") {
                    text += &format!(" {} {} {}", param.name, self.frame.params[j], param.unit);
                }
            }
        }
        if level == 3 {
            if let Some(hint) = &self.hint {
                text += &format!("\n提示　{hint}");
            } else {
                text += "\n独立迁移练习。请引用样本并说明近似的失效条件。";
            }
        }
        Ok(text)
    }
}
impl Student {
    fn publish(l: &Lesson) -> Result<Self> {
        l.check()?;
        let cards = l
            .cards
            .iter()
            .map(Question::publish)
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            schema: SCHEMA,
            version: l.version,
            cards,
        })
    }
    fn open(file: &Path) -> Result<Self> {
        let bytes = read(file)?;
        let book: Self = serde_json::from_slice(&bytes).context("学生包只读，不兼容或损坏")?;
        ensure!(
            book.schema == SCHEMA && book.version > 0 && (1..=16).contains(&book.cards.len()),
            "只读记录，不支持此版本"
        );
        for q in &book.cards {
            q.restore()?;
        }
        Ok(book)
    }
}
fn compose(opt: &Recipe, t: u64, qm: &Recipe, n: u64) -> Result<Lesson> {
    ensure!(opt.experiment == "OPT-01" && qm.experiment == "QM-01" && opt.run_id != qm.run_id);
    let mut a = Card::pin(opt, t)?;
    let mut b = Card::pin(qm, n)?;
    a.range = [20., 80.];
    a.prompt = "固定缝距与屏位置，改变缝宽，比较像素平均强度。".into();
    a.hint = "让单缝包络的第一个零点接近第三级亮纹。".into();
    a.answer = "缝宽增大时，包络零点移近中央。有限像素内还能收到光。".into();
    b.prompt = "只转路径标记角，对照同一像素。单个落点能否告诉你路径？".into();
    b.hint = "检查各轮总制备数是否相同。".into();
    b.answer = "统计多次制备。正交标记时两路干涉项消失，衍射包络仍在。".into();
    let axis = lookup(qm.index()?)
        .context("未知实验")?
        .0
        .params
        .iter()
        .position(|p| p.unit == "nm")
        .context("无波长轴")?;
    let mut r = qm.branch(
        fresh()?,
        n,
        axis,
        if qm.params[axis] == 500. { 600. } else { 500. },
    )?;
    r.tick = n;
    r.measure()?;
    let mut c = Card::pin(&r, n)?;
    c.prompt = "光源波长已变。独立安排一次对照，引用原始频数并指出一个近似的局限。".into();
    c.transfer = true;
    c.answer = "固定像素不等于固定干涉级次。比较两种波长时应核对像素边界和峰位。".into();
    let l = Lesson {
        version: fresh()?,
        schema: 1,
        cards: vec![a, b, c],
    };
    Student::publish(&l)?;
    Ok(l)
}
fn edit(mut l: Lesson, i: usize, args: &[&str]) -> Result<Lesson> {
    let card = l.cards.get_mut(i).context("题号越界")?;
    match args {
        ["prompt", s] => card.prompt = (*s).into(),
        ["answer", s] => card.answer = (*s).into(),
        ["rubric", s] => card.rubric = (*s).into(),
        ["hint", s] => {
            ensure!(!card.transfer, "迁移题无提示");
            card.hint = (*s).into();
        }
        ["minimum", n] => card.min_samples = n.parse()?,
        ["range", j, lo, hi] => {
            card.select(j.parse()?)?;
            card.range = [lo.parse()?, hi.parse()?];
        }
        _ => bail!(HELP),
    }
    l.version = l.version.checked_add(1).context("版本号已满")?;
    Student::publish(&l)?;
    Ok(l)
}

// The record contains measured channels, not the theoretical overlays that
// happen to share their source Recipe. Teacher reconstructs the full branch.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
#[serde(deny_unknown_fields)]
struct Observation {
    run: u64,
    setting: f64,
    tick: u64,
    seq: u64,
    channel: String,
    value: f64,
    unit: String,
    trials: Option<u64>,
}
impl Observation {
    fn from(r: &Recipe, field: usize) -> Result<Self> {
        let s = r.samples.first().context("无样本")?;
        let stat = r.experiment == "QM-01";
        let key = if stat { "像素次数" } else { "像素均强" };
        let (_, value, unit) = s.readings.iter().find(|x| x.0 == key).context("无此仪表")?;
        Ok(Self {
            run: r.run_id,
            setting: r.params[field],
            tick: s.tick,
            seq: s.seq,
            channel: key.into(),
            value: *value,
            unit: unit.clone(),
            trials: stat.then_some(s.tick),
        })
    }
    fn line(&self) -> String {
        format!(
            "模拟样本 #{}.{}　设置 {}　{} {} {}{}",
            self.run,
            self.seq,
            self.setting,
            self.channel,
            self.value,
            self.unit,
            self.trials
                .map_or(String::new(), |n| format!("，总制备 {n} 次"))
        )
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    version: u64,
    step: usize,
    task: Question,
    first: Option<i8>,
    revisions: Vec<i8>,
    evidence: Vec<Observation>,
    explanation: String,
}
impl Attempt {
    fn start(book: &Student, step: usize) -> Result<Self> {
        let q = book.cards.get(step).context("题号越界")?;
        q.restore()?;
        Ok(Self {
            version: book.version,
            step,
            task: q.clone(),
            first: None,
            revisions: vec![],
            evidence: vec![],
            explanation: String::new(),
        })
    }
    fn check(&self, teacher: &Lesson) -> Result<(Submission, Value)> {
        let c = teacher.cards.get(self.step).context("未找到原题")?;
        ensure!(
            self.version == teacher.version && self.task == Question::publish(c)?,
            "教案已改变，请找回原版本"
        );
        ensure!(
            self.revisions.len() <= 20 && self.evidence.len() <= 8 && valid_text(&self.explanation),
            "解释或证据数量无效"
        );
        let mut evidence = vec![];
        for o in &self.evidence {
            let r = c.work(o.run, o.setting)?;
            ensure!(
                o.run > 0 && *o == Observation::from(&r, c.variable)?,
                "引用样本与重演不一致"
            );
            evidence.push(r);
        }
        let submission = Submission {
            version: self.version,
            step: self.step,
            first: self.first.context("未记录预测")?,
            revised: self.revisions.clone(),
            evidence,
            explanation: self.explanation.clone(),
        };
        let score = teacher.grade(&submission)?;
        ensure!(score.qualified, "缺少满足解锁条件的不同设置或文字解释");
        let answer = teacher.reveal(&submission)?;
        let review = json!({"version":self.version,"step":self.step,"criterion":score.rubric,"review":score.review,"sample_ids":score.ids,
            "measurements":self.evidence,"answer":answer,"explanation":self.explanation,"first":self.first,"revised":self.revisions});
        Ok((submission, review))
    }
    fn command(&mut self, line: &str, id: u64) -> Result<String> {
        let (key, v) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let v = v.trim();
        match key {
            "等级" => self.task.show(v.parse()?),
            "复位" => {
                self.task.restore()?;
                self.task.show(2)
            }
            "预测" => {
                let x: i8 = v.parse()?;
                ensure!(
                    (-1..=1).contains(&x) && self.revisions.len() < 20,
                    "预测无效"
                );
                if self.first.is_some() {
                    self.revisions.push(x);
                } else {
                    self.first = Some(x);
                }
                Ok("已保存预测。".into())
            }
            "测量" => {
                ensure!(
                    self.evidence.len() < 8 && id > 0 && self.evidence.iter().all(|o| o.run != id),
                    "最多八组不同运行"
                );
                let r = self.task.restore()?.work(id, v.parse()?)?;
                let o = Observation::from(&r, self.task.variable)?;
                let msg = o.line();
                if self.first.is_none() {
                    return Ok(format!("仅探索，未计作预测后的证据。{msg}"));
                }
                self.evidence.push(o);
                Ok(msg)
            }
            "解释" => {
                ensure!(valid_text(v), "请写一至二百五十六个字");
                self.explanation = v.into();
                Ok("已保存解释。".into())
            }
            _ => bail!(GUIDE),
        }
    }
    fn ready(&self) -> Result<()> {
        ensure!(
            self.first.is_some() && valid_text(&self.explanation),
            "请补充预测和解释"
        );
        let mut settings = Vec::<f64>::new();
        for x in &self.evidence {
            if !settings.contains(&x.setting) {
                settings.push(x.setting);
            }
        }
        ensure!(settings.len() >= self.task.minimum, "需要更多不同的设置");
        Ok(())
    }
}

fn preview(p: &Path) -> Result<()> {
    if let Ok(book) = Student::open(p) {
        for (i, q) in book.cards.iter().enumerate() {
            println!("第 {} 题　{}", i + 1, q.show(3)?);
        }
    } else {
        let raw: Value = serde_json::from_slice(&read(p)?)?;
        println!("文件或版本不兼容。仅查看，已停用测量与解锁。");
        for c in raw["cards"]
            .as_array()
            .context("没有可读课程")?
            .iter()
            .take(16)
        {
            let model = c["frame"]["model"]
                .as_str()
                .filter(|s| valid_text(s))
                .unwrap_or("未知模型");
            let tick = c["frame"]["tick"].as_u64();
            let text = c["prompt"]
                .as_str()
                .filter(|s| valid_text(s))
                .unwrap_or("缺少题目");
            println!("{model}　关键帧 {tick:?}　{text}");
        }
    }
    Ok(())
}
fn play(book: &Student, step: usize, dest: &Path) -> Result<()> {
    let mut a = Attempt::start(book, step)?;
    println!("{}\n{GUIDE}", a.task.show(2)?);
    for line in io::stdin().lock().lines() {
        let line = line?;
        match line.trim() {
            "退出" => return Ok(()),
            "提交" => match a.ready() {
                Ok(()) => {
                    save(dest, &a)?;
                    println!("已保存提交，等待教师复盘。");
                    return Ok(());
                }
                Err(e) => println!("{e}"),
            },
            _ => match a.command(&line, fresh()?) {
                Ok(message) => println!("{message}"),
                Err(e) => println!("未执行　{e}"),
            },
        }
    }
    bail!("输入结束，未提交")
}

fn review(teacher: &Lesson, p: &Path, dest: &Path) -> Result<()> {
    let a: Attempt = serde_json::from_slice(&read(p)?)?;
    let (s, record) = a.check(teacher)?;
    save(dest, &json!({"submission":s,"review":record}))
}

fn demo(folder: &Path) -> Result<()> {
    fs::create_dir(folder)?;
    let input = |code: &str| -> Result<Recipe> {
        let dir = Path::new("dist/controls/contrast").join(code);
        let v: Value = serde_json::from_slice(&read(&dir.join("report.json"))?)?;
        let rec: Recipe = serde_json::from_value(v["a"].clone())?;
        let p = dir.join(format!(
            "runs/{code}-{}-{}-{}.json",
            rec.run_id,
            rec.tick,
            rec.samples.len()
        ));
        let actual = Recipe::restore(std::str::from_utf8(&read(&p)?)?)?;
        ensure!(actual == rec);
        Ok(actual)
    };
    let opt = input("OPT-01")?;
    let qm = input("QM-01")?;
    let lesson = compose(&opt, opt.tick, &qm, qm.tick)?;
    let original = folder.join("original.json");
    save(&original, &lesson)?;
    let mut edited = Lesson::decode(&read(&original)?)?;
    for args in [
        vec!["range", "0", "40", "60"],
        vec!["minimum", "3"],
        vec!["hint", "比较中心探针与屏上选定像素的不同。"],
        vec!["prompt", "只调节缝宽，第三条亮纹附近的读数怎样改变？"],
        vec!["rubric", "至少三个不同缝宽，核对同一像素。解释由教师评阅。"],
    ] {
        edited = edit(edited, 0, &args)?;
    }
    let teacher = folder.join("lesson.json");
    save(&teacher, &edited)?;
    let t = Lesson::decode(&read(&teacher)?)?;
    let student = folder.join("student.json");
    save(&student, &Student::publish(&t)?)?;
    let book = Student::open(&student)?;
    let mut notes = vec![];
    for (i, choices) in [
        (0, vec![40., 50., 60.]),
        (1, vec![0., std::f64::consts::FRAC_PI_2]),
        (2, vec![0., std::f64::consts::FRAC_PI_2]),
    ] {
        let mut a = Attempt::start(&book, i)?;
        let mut log = vec![a.command("预测 1", 0)?];
        let before = serde_json::to_vec(&a)?;
        ensure!(a.command("测量 99999", 1).is_err() && serde_json::to_vec(&a)? == before);
        for &v in &choices {
            log.push(a.command(&format!("测量 {v}"), fresh()?)?);
        }
        let frozen = serde_json::to_vec(&a)?;
        for cmd in ["等级 1", "等级 2", "等级 3", "复位"] {
            let display = a.command(cmd, 0)?;
            ensure!(
                !display.contains(&t.cards[i].answer)
                    && (!a.task.transfer || !display.contains(&t.cards[i].hint))
            );
            ensure!(serde_json::to_vec(&a)? == frozen);
            log.push(display);
        }
        let probe = &a.evidence[0];
        let replay = a.task.restore()?.work(probe.run, probe.setting)?;
        ensure!(*probe == Observation::from(&replay, a.task.variable)?);
        ensure!(a.check(&t).is_err());
        log.push(a.command("预测 -1", 0)?);
        let x = a.evidence[0].value;
        let y = a.evidence[1].value;
        let explanation = match i {
            0 => format!(
                "模拟作答。缝宽由 40 变为 50 微米，同一像素由 {x:.7} 变为 {y:.7}。像素有宽度，不能用点强直接代替。"
            ),
            _ => format!(
                "模拟作答。在相同的 {} 次制备下，这个像素的计数分别为 {x} 和 {y}。单个像素不足以代表整幅条纹对比度，也无法据此判断单次路径。",
                a.task.frame.tick
            ),
        };
        log.push(a.command(&format!("解释 {explanation}"), 0)?);
        a.ready()?;
        let submitted = folder.join(format!("response-{}.json", i + 1));
        let graded = folder.join(format!("review-{}.json", i + 1));
        save(&submitted, &a)?;
        review(&t, &submitted, &graded)?;
        let (_, record) = a.check(&t)?;
        ensure!(record["review"] == "待教师评阅");
        ensure!(a.check(&lesson).is_err());
        notes.push(json!({"step":i+1,"turns":log,"unchanged_layers":true,"repeat_sample":a.evidence[0].run,"qualified":true,"transfer":a.task.transfer}));
    }
    save(
        &folder.join("audit.json"),
        &json!({"origin":"主机模拟，不含真实学员、教师或推理服务","version":t.version,"source_runs":[opt.run_id,qm.run_id],"lessons":notes}),
    )
}

fn main() -> Result<()> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    let args = a.iter().map(String::as_str).collect::<Vec<_>>();
    let load =
        |p: &str| -> Result<Recipe> { Recipe::restore(std::str::from_utf8(&read(p.as_ref())?)?) };
    let teacher = |p: &str| -> Result<Lesson> { Lesson::decode(&read(p.as_ref())?) };
    match args.as_slice() {
        ["create", dest, opt, t, qm, n] => save(
            dest.as_ref(),
            &compose(&load(opt)?, t.parse()?, &load(qm)?, n.parse()?)?,
        ),
        ["edit", from, dest, i, args @ ..] => {
            save(dest.as_ref(), &edit(teacher(from)?, at(i)?, args)?)
        }
        ["publish", from, dest] => save(dest.as_ref(), &Student::publish(&teacher(from)?)?),
        ["preview", file] => preview(file.as_ref()),
        ["play", file, i, dest] => play(&Student::open(file.as_ref())?, at(i)?, dest.as_ref()),
        ["review", file, submission, dest] => {
            review(&teacher(file)?, submission.as_ref(), dest.as_ref())
        }
        ["demo", folder] => demo(folder.as_ref()),
        _ => bail!(HELP),
    }
}
