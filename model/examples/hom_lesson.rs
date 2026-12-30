//! QO-01 diagnostic class. Teacher records are private. Only the numbered
//! student pages are for distribution. All measurements are simulated.
use anyhow::{Context, Result, bail, ensure};
use model::{
    course::Hom,
    lab::{Recipe, qo, uniform},
};
use protocol::Source;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    path::Path,
};

const LESSON: u8 = 1;
const USAGE: &str = "task hom-lesson -- new 新目录 delay或polarization 随机种子
task hom-lesson -- step 目录 动作 参数
可选动作
  cell 20或11或02
  collect 0或90  （零时延，角度为度）
  rate 运行编号 比率 [事件数 总制备数]
  lock 对照解释
  nominal
  scan 起点fs 终点fs
  calibrate
  explain 扫描编号,扫描编号 P1 解释 仍未排除的可能
  reveal
  review 0或1 教师评语
  revision 2
task hom-lesson -- replay 目录
task hom-lesson -- trials 目录 运行编号 新CSV
task hom-lesson -- retry 已揭示的目录 新目录 新随机种子
task hom-lesson -- demo 新目录
只分发 student 中相应阶段的文件。教师私有记录包含设定、修订与人工评语。";

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Fault {
    Delay,
    Polarization,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rig {
    fault: Fault,
    seed: u32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Action {
    Cell(u8),
    Collect(u8),
    Rate {
        run: usize,
        ratio: f64,
        fraction: Option<[u32; 2]>,
    },
    Lock(String),
    Nominal,
    Scan(i16, i16),
    Calibrate,
    Explain {
        settings: Vec<usize>,
        calibration: String,
        reason: String,
        alternative: String,
    },
    Reveal,
    Review(u8, String),
    Revision(u8),
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    lesson: u8,
    rig: Rig,
    changes: Vec<Action>,
}

#[derive(Clone, Serialize)]
struct Sample {
    run: usize,
    sample: u8,
    nominal_fs: i16,
    setting_deg: u8,
    bins: [u32; 3],
    n: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    wilson95: Option<[f64; 2]>,
}
#[derive(Serialize)]
struct Polar {
    id: &'static str,
    instrument: &'static str,
    passed: u32,
    rejected: u32,
    n: u32,
}
impl Rig {
    // Explicit mechanical and optical settings independent of the random
    // number stream. A different stream never changes the installed fault.
    fn alignment(self) -> f64 {
        match self.fault {
            Fault::Delay => 0.,
            Fault::Polarization => std::f64::consts::FRAC_PI_4,
        }
    }
    fn settings(self, nominal_fs: i16) -> [f64; 4] {
        // Only the commanded delay is limited to ±300 fs. The actual optical
        // delay can reach 360 fs, as in the hidden-offset physical model.
        let actual = nominal_fs as f64
            + match self.fault {
                Fault::Delay => 60.,
                Fault::Polarization => 0.,
            };
        [actual, self.alignment(), 0., 0.]
    }
    fn point(self, run: usize, nominal_fs: i16, n: u32) -> Sample {
        let output = qo::solve(1, &self.settings(nominal_fs), n as f64, self.seed as u64);
        let bins = std::array::from_fn(|j| output.readings[j].1 as u32);
        // Only measured counts and their Wilson bounds go to the students.
        // No theoretical channel, mirror travel or hidden setting is exported.
        let interval = ["区间下限", "区间上限"].map(|name| {
            output
                .readings
                .iter()
                .find(|r| r.0 == name)
                .expect("QO-01 count interval")
                .1
                .clamp(0., 1.)
        });
        Sample {
            run,
            sample: 1,
            nominal_fs,
            setting_deg: 0,
            bins,
            n,
            wilson95: Some(interval),
        }
    }
    fn trials(self, sample: &Sample) -> Result<Vec<u8>> {
        let p = if sample.run < 100 {
            [0., f64::from(sample.setting_deg).to_radians(), 0., 0.]
        } else {
            self.settings(sample.nominal_fs)
        };
        let mut counts = [0u32; 3];
        let mut csv = b"experiment,run_id,sample_id,trial,C_photons,D_photons,origin\n".to_vec();
        for i in 0..sample.n {
            let (c, d) = qo::photon_pair(&p, self.seed as u64, i as u64);
            ensure!(c + d == 2);
            counts[d] += 1;
            writeln!(
                &mut csv,
                "QO-01,{},{}.{},{},{c},{d},simulation",
                sample.run,
                sample.run,
                sample.sample,
                i + 1
            )?;
        }
        ensure!(counts == sample.bins, "试次与归档计数不一致");
        Ok(csv)
    }
    // Separate input tap and ideal analyser. Its measured counts use a
    // distinct stream. No HOM data, fault classifier or seed decoding.
    fn polarimeter(self) -> Result<Polar> {
        let mut probe = Recipe::new(19, 1, Source::Headless).context("缺少偏振计")?;
        ensure!(probe.experiment == "OPT-04");
        probe.params = vec![self.alignment(), 1.];
        probe.tick = 1;
        probe.measure()?;
        let values = &probe.samples[0].readings;
        let meter = |name: &str| {
            values
                .iter()
                .find(|k| k.0 == name)
                .map(|k| k.1)
                .context("缺少强度通道")
        };
        let transmission = meter("中强")? / meter("初强")?;
        ensure!((0.0..=1.0).contains(&transmission));
        let n = 1024u32;
        let key = (1u64 << 63) | self.seed as u64;
        let passed = (0..n)
            .filter(|&i| uniform(key, i as u64) < transmission)
            .count() as u32;
        Ok(Polar {
            id: "P1",
            instrument: "OPT-04@1 独立偏振计，参考轴，单光子模拟",
            passed,
            rejected: n - passed,
            n,
        })
    }
    fn reveal(self) -> &'static str {
        match self.fault {
            Fault::Delay => "实际时延比指令多 60 fs",
            Fault::Polarization => "偏振夹角被固定为 45°",
        }
    }
}

#[derive(Default)]
struct Desk {
    rule: u8,
    cell: Option<u8>,
    controls: Vec<Sample>,
    rates: Vec<Option<(f64, Option<[u32; 2]>)>>,
    locked: bool,
    nominal: Option<Sample>,
    scan: Vec<Sample>,
    polar: Option<Polar>,
    citations: Vec<usize>,
    decision: Option<(u8, String)>,
    revealed: Option<&'static str>,
}

fn text_ok(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 240 && !s.chars().any(char::is_control)
}
impl Desk {
    fn apply(&mut self, rig: Rig, action: &Action) -> Result<()> {
        use Action::*;
        match action {
            Cell(cell) => {
                ensure!(
                    !self.locked && matches!(*cell, 20 | 11 | 2),
                    "设置已锁定或格子不存在"
                );
                self.cell = Some(*cell)
            }
            Collect(angle) => {
                ensure!(
                    !self.locked
                        && self.cell.is_some()
                        && matches!(*angle, 0 | 90)
                        && self.controls.len() < 8
                );
                let mut instrument = Hom::new(rig.seed as u64);
                instrument.sample(*angle == 90)?;
                let r = &instrument.samples[0];
                let verified = Recipe::restore(&serde_json::to_string(r)?)?;
                let (_, n) = Hom::count(&verified)?;
                let bins = std::array::from_fn(|j| verified.samples[0].readings[j].1 as u32);
                let run = self.controls.len() + 1;
                self.controls.push(Sample {
                    run,
                    sample: 1,
                    nominal_fs: 0,
                    setting_deg: *angle,
                    bins,
                    n: n as u32,
                    wilson95: None,
                });
                self.rates.push(None);
            }
            Rate {
                run,
                ratio,
                fraction,
            } => {
                ensure!(
                    !self.locked
                        && (1..=self.controls.len()).contains(run)
                        && (0.0..=1.).contains(ratio)
                );
                if let Some([k, n]) = fraction {
                    ensure!(*n > 0 && k <= n, "分母为零或事件数越界");
                }
                self.rates[run - 1] = Some((*ratio, *fraction));
            }
            Lock(reason) => {
                ensure!(
                    !self.locked && self.controls.len() >= 2 && text_ok(reason),
                    "需两组样本及独立解释"
                );
                self.locked = true;
            }
            Nominal => {
                ensure!(
                    self.locked && self.nominal.is_none(),
                    "请先锁定对照解释，名义零点仅采一次"
                );
                self.nominal = Some(rig.point(100, 0, 64));
            }
            Scan(lo, hi) => {
                ensure!(
                    self.nominal.is_some()
                        && self.scan.is_empty()
                        && (-300..=300).contains(lo)
                        && (*lo..=300).contains(hi)
                        && lo < hi
                        && lo % 10 == 0
                        && hi % 10 == 0,
                    "先测名义点，扫描须在有效范围内选择至少两个不同网格点"
                );
                for (j, tau) in (*lo..=*hi).step_by(10).enumerate() {
                    self.scan.push(rig.point(101 + j, tau, 4096));
                }
            }
            Calibrate => {
                ensure!(self.nominal.is_some() && self.polar.is_none());
                self.polar = Some(rig.polarimeter()?);
            }
            Explain {
                settings,
                calibration,
                reason,
                alternative,
            } => {
                ensure!(self.revealed.is_none() && self.decision.is_none());
                ensure!(
                    self.polar.as_ref().is_some_and(|p| p.id == calibration
                        && p.n > 0
                        && p.passed + p.rejected == p.n),
                    "缺少当前偏振校准"
                );
                ensure!(
                    (2..=self.scan.len()).contains(&settings.len())
                        && settings
                            .iter()
                            .enumerate()
                            .all(|(i, id)| !settings[..i].contains(id)
                                && self.scan.iter().any(|s| s.run == *id)),
                    "请引用至少两个不同扫描点"
                );
                ensure!(
                    text_ok(reason) && text_ok(alternative),
                    "缺少解释或备选解释"
                );
                self.citations = settings.clone();
            }
            Reveal => {
                ensure!(
                    self.citations.len() >= 2 && self.polar.is_some() && self.revealed.is_none(),
                    "扫描和独立校准证据尚未齐全，或已揭示"
                );
                self.revealed = Some(rig.reveal());
            }
            Review(score, reason) => {
                ensure!(
                    self.citations.len() >= 2
                        && *score <= 1
                        && text_ok(reason)
                        && self.decision.is_none(),
                    "需要完整证据、教师分数及理由，已有评语不可覆写"
                );
                self.decision = Some((*score, reason.clone()));
            }
            Revision(rule) => {
                ensure!(self.rule == 1 && *rule == 2, "不支持该评分规则或已启用");
                self.rule = 2;
            }
        }
        Ok(())
    }
    fn grade(&self) -> [Option<u8>; 4] {
        let first = self.cell.map(|c| u8::from(c == 11));
        let ctrl = &self.controls;
        let pair = (ctrl.len() >= 2).then(|| {
            u8::from(
                ctrl.iter().all(|s| s.nominal_fs == ctrl[0].nominal_fs)
                    && [0, 90]
                        .iter()
                        .all(|angle| ctrl.iter().any(|s| s.setting_deg == *angle)),
            )
        });
        let ratio = if ctrl.len() < 2
            || self.rates.len() != ctrl.len()
            || ctrl
                .iter()
                .any(|s| s.n == 0 || s.bins.iter().sum::<u32>() != s.n)
            || self
                .rates
                .iter()
                .any(|r| r.is_none() || self.rule == 2 && r.unwrap().1.is_none())
        {
            None
        } else {
            Some(u8::from(ctrl.iter().zip(&self.rates).all(|(s, r)| {
                let (y, f) = r.unwrap();
                let k = s.bins[1];
                (y - k as f64 / s.n as f64).abs() < 1e-9 && f.is_none_or(|v| v == [k, s.n])
            })))
        };
        [first, pair, ratio, self.decision.as_ref().map(|v| v.0)]
    }
    fn page(&self) -> Value {
        let mut view = json!({"lesson":"QO-01@1 双光子干涉诊断","schema":LESSON,"source":"平衡无损分束器，离线模拟，三格依次为 20、11、02。重复条件重放同一随机流。运行编号在本课目录内有效。","cell":self.cell,
            "units":{"nominal_fs":"fs","setting_deg":"°","bins":"1","n":"1","wilson95":"1","ratio":"1"},
            "assignment":if self.rule==2 {"请为每次测量提交比率与分子分母。"}else{"请为每次测量提交比率，可附分子分母。"},
            "questions":["两个端口各有怎样的读数才算一次符合？","保持零时延，仅改变偏振，记录两批制备。","用每行计数复算符合率。","用时延扫描与独立偏振读数支持你的解释，并说明未排除的原因。"],
            "control":self.controls,"claimed":self.rates,"nominal":self.nominal,"scan":self.scan,
            "calibration":self.polar,"citations":self.citations,"locked":self.locked});
        if self.locked {
            view["model_after_lock"] = json!(
                "完全匹配时，双透射振幅为 1/2，双反射振幅为 −1/2，两项对应同一末态。正交偏振时末态不同，应分别计算概率。"
            );
        }
        if self.nominal.is_some() {
            view["caution"] = json!(
                "单一名义点证据不足。扫描时零点已包含最初的 64 次制备，不要重复计数。wilson95 为符合率的 95% Wilson 区间。"
            );
        }
        if let Some(x) = self.revealed {
            view["revealed"] = json!(x);
        }
        view
    }
    fn rubric(&self) -> Value {
        let marks = self.grade();
        let titles = [
            "识别符合事件",
            "同一时延，仅改偏振",
            "以样本符合数除总制备数逐行复算",
            "引用不同扫描设置和独立校准解释故障",
        ];
        let refs = self
            .controls
            .iter()
            .map(|s| format!("{}.{}", s.run, s.sample))
            .collect::<Vec<_>>();
        let rules = if self.rule == 1 {
            "核算所有提交的比率，已提交的分子分母也须准确"
        } else {
            "除比率外，每一行均须明确提交分子和分母，缺失待补"
        };
        let items: Vec<_> = titles.iter().enumerate().map(|(j,text)|{
            let state = match marks[j] {
                Some(1) => "得分",
                Some(_) => "未得分",
                None if j==3 && !self.citations.is_empty() => "待教师复核",
                None => "待补证",
            };
            let author = if j==3 {"教师"} else {"确定性规则"};
            json!({"criterion":text,"points":marks[j],"maximum":1,"state":state,"author":author})
        }).collect();
        json!({"lesson":LESSON,"rubric":self.rule,"rules":rules,"tolerance":"比率绝对差小于 1e-9，分子分母精确匹配。随机波动不用于扣分。","items":items,
            "control_samples":refs,"scan_runs":self.citations,"polarimeter":self.polar.as_ref().map(|p|p.id),"teacher":self.decision})
    }
}

impl Journal {
    fn retry(&self, seed: u32) -> Result<Rig> {
        ensure!(self.replay()?.revealed.is_some(), "揭示故障后才能换种子");
        ensure!(seed != self.rig.seed, "需使用另一条随机流");
        Ok(Rig { seed, ..self.rig })
    }
    fn replay(&self) -> Result<Desk> {
        ensure!(
            self.lesson == LESSON && self.changes.len() <= 96,
            "未知版本或超出作答预算，保留记录"
        );
        let mut d = Desk {
            rule: 1,
            ..Default::default()
        };
        for a in &self.changes {
            d.apply(self.rig, a)?;
        }
        Ok(d)
    }
    fn push(&mut self, action: Action) -> Result<Desk> {
        ensure!(self.changes.len() < 96);
        let mut state = self.replay()?;
        state.apply(self.rig, &action)?;
        self.changes.push(action);
        Ok(state)
    }
    fn snapshot(&self, d: &Desk) -> Value {
        json!({"journal":self,"page":d.page(),"rubric":d.rubric(),
            "experiment":"QO-01@1","rng":"splitmix64@1","readout":"PNR"})
    }
    fn store(&self, dir: &Path, d: &Desk) -> Result<()> {
        let index = self.changes.len();
        let bundle = self.snapshot(d);
        let student = dir.join(format!("student/{index:03}.json"));
        let teacher = dir.join(format!("teacher/{index:03}.json"));
        ensure!(
            !student.try_exists()? && !teacher.try_exists()?,
            "已有版本，拒绝覆盖"
        );
        save(&teacher, &bundle)?;
        save(&student, &bundle["page"])?;
        Ok(())
    }
    fn open(dir: &Path) -> Result<(Self, Desk)> {
        let folder = dir.join("teacher");
        let index = fs::read_dir(&folder)?.take(98).count();
        ensure!((1..=97).contains(&index), "未找到可读版本");
        let path = folder.join(format!("{:03}.json", index - 1));
        let raw = read(&path)?;
        let mut value: Value = serde_json::from_slice(&raw)?;
        let mut journal: Self = serde_json::from_value(value["journal"].take())?;
        ensure!(journal.changes.len() + 1 == index, "版本缺失，已保留原文件");
        // Reconstruct the whole chain once, preserving older submissions and
        // teacher reviews even when the latest rule changes a score.
        let changes = std::mem::take(&mut journal.changes);
        let mut d = journal.replay()?;
        for i in 0..index {
            if i > 0 {
                d.apply(journal.rig, &changes[i - 1])?;
                journal.changes.push(changes[i - 1].clone());
            }
            let expected = journal.snapshot(&d);
            let stored = read(&folder.join(format!("{i:03}.json")))?;
            ensure!(
                serde_json::to_vec_pretty(&expected)? == stored,
                "第 {i} 版评分或提交与重演不符，已保留原文件"
            );
            let page = read(&dir.join(format!("student/{i:03}.json")))?;
            ensure!(
                serde_json::to_vec_pretty(&expected["page"])? == page,
                "第 {i} 版公开证据已改变，已保留原文件"
            );
        }
        Ok((journal, d))
    }
}

fn read(p: &Path) -> Result<Vec<u8>> {
    let f = fs::File::open(p)?;
    ensure!(f.metadata()?.is_file());
    let mut raw = vec![];
    f.take(500001).read_to_end(&mut raw)?;
    ensure!(raw.len() <= 500000);
    Ok(raw)
}
fn save(p: &Path, v: &Value) -> Result<()> {
    fs::File::create_new(p)?.write_all(&serde_json::to_vec_pretty(v)?)?;
    Ok(())
}
fn create(dir: &Path, rig: Rig) -> Result<Journal> {
    fs::create_dir(dir)?;
    fs::create_dir(dir.join("student"))?;
    fs::create_dir(dir.join("teacher"))?;
    let j = Journal {
        lesson: LESSON,
        rig,
        changes: vec![],
    };
    j.store(dir, &j.replay()?)?;
    Ok(j)
}
fn parse(args: &[String]) -> Result<Action> {
    let values = args.iter().map(String::as_str).collect::<Vec<_>>();
    Ok(match values.as_slice() {
        ["cell", v] => Action::Cell(v.parse()?),
        ["collect", v] => Action::Collect(v.parse()?),
        ["rate", id, v] => Action::Rate {
            run: id.parse()?,
            ratio: v.parse()?,
            fraction: None,
        },
        ["rate", id, v, k, n] => Action::Rate {
            run: id.parse()?,
            ratio: v.parse()?,
            fraction: Some([k.parse()?, n.parse()?]),
        },
        ["lock", text] => Action::Lock(text.to_string()),
        ["nominal"] => Action::Nominal,
        ["scan", lo, hi] => Action::Scan(lo.parse()?, hi.parse()?),
        ["calibrate"] => Action::Calibrate,
        ["explain", ids, polar, reason, alternative] => Action::Explain {
            settings: ids
                .split(',')
                .map(str::parse)
                .collect::<std::result::Result<_, _>>()?,
            calibration: polar.to_string(),
            reason: reason.to_string(),
            alternative: alternative.to_string(),
        },
        ["reveal"] => Action::Reveal,
        ["review", score, reason] => Action::Review(score.parse()?, reason.to_string()),
        ["revision", rule] => Action::Revision(rule.parse()?),
        _ => bail!(USAGE),
    })
}

fn guided(dir: &Path, rig: Rig) -> Result<Value> {
    use Action::*;
    let mut j = create(dir, rig)?;
    let mut next = |a| {
        let d = j.push(a)?;
        j.store(dir, &d)?;
        Ok::<_, anyhow::Error>(d)
    };
    next(Cell(11))?;
    next(Collect(0))?;
    let d = next(Collect(90))?;
    for s in &d.controls {
        let k = s.bins[1];
        next(Rate {
            run: s.run,
            ratio: k as f64 / s.n as f64,
            fraction: Some([k, s.n]),
        })?;
    }
    next(Lock("自动练习样例。对照两批模拟制备中的符合频率。".into()))?;
    next(Nominal)?;
    next(Scan(-300, 300))?;
    let d = next(Calibrate)?;
    let a = d
        .scan
        .iter()
        .find(|s| s.nominal_fs == -60)
        .context("缺少扫描点")?;
    let b = d
        .scan
        .iter()
        .find(|s| s.nominal_fs == 0)
        .context("缺少零点")?;
    let p = d.polar.as_ref().context("未校准")?;
    let explanation = format!(
        "自动练习样例。−60 fs 与零点的符合数为 {}、{}，各 {} 次。偏振计通过 {} 次，共 {} 次。请教师评估这些差异能否排除一个候选。",
        a.bins[1], b.bins[1], a.n, p.passed, p.n
    );
    next(Explain {
        settings: vec![a.run, b.run],
        calibration: "P1".into(),
        reason: explanation,
        alternative: "证据不足，还要排查两种失配并存。".into(),
    })?;
    let v1 = next(Reveal)?;
    let v2 = next(Revision(2))?;
    let (_, saved) = Journal::open(dir)?;
    ensure!(v2.grade() == [Some(1), Some(1), Some(1), None] && saved.rubric() == v2.rubric());
    Ok(
        json!({"origin":"离线程序化练习，第四项留给教师","v1":v1.rubric(),"v2":v2.rubric(),"polarimeter":d.polar,"scan_selected":[a,b],"revealed":v2.revealed}),
    )
}
fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let [op, path, rest @ ..] = args.as_slice() else {
        bail!(USAGE)
    };
    let dir = Path::new(path);
    match (op.as_str(), rest) {
        ("new", [fault, seed]) => {
            let fault = match fault.as_str() {
                "delay" => Fault::Delay,
                "polarization" => Fault::Polarization,
                _ => bail!(USAGE),
            };
            create(
                dir,
                Rig {
                    fault,
                    seed: seed.parse()?,
                },
            )?;
            println!("第 0 版已生成。请只发 student 下的题页。");
        }
        ("step", args) => {
            let a = parse(args)?;
            let (mut j, _) = Journal::open(dir)?;
            let d = j.push(a)?;
            j.store(dir, &d)?;
            println!("已另存第 {} 版。旧作答与教师评语保留。", j.changes.len());
        }
        ("trials", [id, path]) => {
            let (j, d) = Journal::open(dir)?;
            let run = id.parse::<usize>()?;
            let sample = d
                .controls
                .iter()
                .chain(&d.nominal)
                .chain(&d.scan)
                .find(|s| s.run == run)
                .context("本课无此运行")?;
            let csv = j.rig.trials(sample)?;
            fs::File::create_new(path)?.write_all(&csv)?;
            println!("已按原试次顺序导出 {} 次制备。", sample.n);
        }
        ("retry", [target, seed]) => {
            let (j, _) = Journal::open(dir)?;
            create(Path::new(target), j.retry(seed.parse()?)?)?;
            println!("新一轮继续使用原装置，独立采样。原样本与评语未变。");
        }
        ("replay", []) => {
            let (j, d) = Journal::open(dir)?;
            println!(
                "第 {} 版离线复验一致。教师评分见独立档案。",
                j.changes.len()
            );
            println!("{}", serde_json::to_string_pretty(&d.rubric())?);
        }
        ("demo", []) => {
            fs::create_dir(dir)?;
            let delay = guided(
                &dir.join("A"),
                Rig {
                    fault: Fault::Delay,
                    seed: 5101,
                },
            )?;
            let rotate = guided(
                &dir.join("B"),
                Rig {
                    fault: Fault::Polarization,
                    seed: 5102,
                },
            )?;
            let repeat = guided(
                &dir.join("A2"),
                Journal::open(&dir.join("A"))?.0.retry(5102)?,
            )?;
            save(&dir.join("review.json"), &json!([delay, rotate, repeat]))?;
            println!("两种故障及一次换种子复验一致。前三项均得分，第四项均待人工。");
        }
        _ => bail!(USAGE),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    fn empty() -> Journal {
        Journal {
            lesson: LESSON,
            rig: Rig {
                fault: Fault::Delay,
                seed: 5102,
            },
            changes: vec![],
        }
    }
    #[test]
    fn four_independent_items_and_immutable_revision() -> Result<()> {
        let mut j = empty();
        assert_eq!(j.replay()?.grade(), [None; 4]);
        j.push(Cell(20))?;
        assert_eq!(j.push(Collect(0))?.grade(), [Some(0), None, None, None]);
        assert_eq!(j.push(Collect(0))?.grade(), [Some(0), Some(0), None, None]);
        j.push(Cell(11))?;
        let d = j.push(Collect(90))?;
        assert!(
            j.push(Rate {
                run: 1,
                ratio: 0.,
                fraction: Some([0, 0])
            })
            .is_err()
        );
        j.push(Rate {
            run: 1,
            ratio: 1.,
            fraction: None,
        })?;
        for s in &d.controls[1..] {
            j.push(Rate {
                run: s.run,
                ratio: s.bins[1] as f64 / s.n as f64,
                fraction: None,
            })?;
        }
        assert_eq!(j.replay()?.grade(), [Some(1), Some(1), Some(0), None]);
        j.push(Rate {
            run: 1,
            ratio: 0.,
            fraction: None,
        })?;
        let before = j.push(Lock("合成解释".into()))?;
        assert_eq!(before.grade(), [Some(1), Some(1), Some(1), None]);
        j.push(Nominal)?;
        j.push(Scan(-60, 0))?;
        j.push(Calibrate)?;
        j.push(Explain {
            settings: vec![101, 107],
            calibration: "P1".into(),
            reason: "测试解释".into(),
            alternative: "证据不足".into(),
        })?;
        let old = j.push(Review(0, "单测用评语".into()))?;
        let old_bytes = serde_json::to_vec(&j)?;
        let new = j.push(Revision(2))?;
        assert_eq!(new.grade(), [Some(1), Some(1), None, Some(0)]);
        assert_eq!(old.decision, new.decision);
        assert_eq!(old.grade(), [Some(1), Some(1), Some(1), Some(0)]);
        assert_eq!(
            old.rubric(),
            serde_json::from_slice::<Journal>(&old_bytes)?
                .replay()?
                .rubric()
        );
        assert!(j.push(Review(1, "不能覆盖".into())).is_err());
        assert!(j.push(Revision(3)).is_err());
        Ok(())
    }
    #[test]
    fn refuse_unearned_reveal_and_preserve_snapshot() -> Result<()> {
        let mut j = empty();
        assert!(j.push(Nominal).is_err());
        for a in [
            Cell(11),
            Collect(0),
            Collect(90),
            Lock("对照解释".into()),
            Nominal,
        ] {
            j.push(a)?;
        }
        assert!(!j.replay()?.page().to_string().contains("seed"));
        assert!(j.push(Scan(-310, 300)).is_err());
        assert!(j.push(Reveal).is_err());
        j.push(Scan(-60, 0))?;
        let explanation = |a, b| Explain {
            settings: vec![a, b],
            calibration: "P1".into(),
            reason: "测试".into(),
            alternative: "待查".into(),
        };
        assert!(j.push(explanation(101, 107)).is_err());
        j.push(Calibrate)?;
        let saved = serde_json::to_vec(&j)?;
        for invalid in [
            explanation(101, 101),
            explanation(101, 500),
            Review(1, "越权".into()),
            Reveal,
            Cell(20),
        ] {
            assert!(j.push(invalid).is_err());
            assert_eq!(saved, serde_json::to_vec(&j)?);
        }
        j.push(explanation(101, 107))?;
        assert!(j.push(Review(1, String::new())).is_err());
        assert!(j.push(Reveal)?.revealed.is_some());
        Ok(())
    }
    #[test]
    fn instrument_response_depends_on_optics_not_seed_parity() -> Result<()> {
        for seed in [5101, 5102] {
            let a = Rig {
                fault: Fault::Delay,
                seed,
            };
            let b = Rig {
                fault: Fault::Polarization,
                seed,
            };
            let h = a.polarimeter()?;
            let v = b.polarimeter()?;
            assert_eq!(h.passed, h.n);
            // Predeclared two-sided Hoeffding bound for the two 45° controls.
            let margin = (80f64.ln() / (2. * v.n as f64)).sqrt();
            assert!((v.passed as f64 / v.n as f64 - 0.5).abs() <= margin);
            assert_eq!(a.point(101, -60, 4096).bins[1], 0);
            assert!((b.point(101, 0, 4096).bins[1] as f64 / 4096. - 0.25).abs() <= 0.05);
        }
        Ok(())
    }
    #[test]
    fn replay_scan_and_switch_seed_only_after_reveal() -> Result<()> {
        let mut j = empty();
        assert!(j.retry(5101).is_err());
        for action in [
            Cell(11),
            Collect(0),
            Collect(90),
            Lock("合成回答".into()),
            Nominal,
            Calibrate,
            Scan(-300, 300),
            Explain {
                settings: vec![125, 131],
                calibration: "P1".into(),
                reason: "检查两个候选".into(),
                alternative: "仍待复测".into(),
            },
            Reveal,
        ] {
            j.push(action)?;
        }
        assert!(j.retry(j.rig.seed).is_err());
        let other = j.retry(5101)?;
        assert_eq!(other.reveal(), j.rig.reveal());
        assert_ne!(other.seed, j.rig.seed);
        let d = j.replay()?;
        assert_eq!(d.scan.len(), 61);
        assert!(d.page().get("revealed").is_some());
        for row in &d.scan {
            let x = (row.nominal_fs + 60) as f64 / 100.;
            let expected = 0.5 * (-x * x).exp_m1().abs();
            let p = row.bins[1] as f64 / row.n as f64;
            assert!(row.n == 4096 && (p - expected).abs() <= 0.05);
            let [lo, hi] = row.wilson95.unwrap();
            assert!(lo <= p && p <= hi);
        }
        let csv = j.rig.trials(&d.scan[30])?;
        let short = j.rig.trials(d.nominal.as_ref().unwrap())?;
        for (a, b) in csv
            .split(|c| *c == b'\n')
            .skip(1)
            .zip(short.split(|c| *c == b'\n').skip(1))
            .take(64)
        {
            assert_eq!(
                a.splitn(4, |c| *c == b',').nth(3),
                b.splitn(4, |c| *c == b',').nth(3)
            );
        }
        Ok(())
    }
}
