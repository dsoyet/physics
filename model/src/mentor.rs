//! Evidence cards for both the local tutor and the optional loopback model.
//! No access to the archive, tracking, other selections or grade book.
use crate::{
    Run,
    lab::{Recipe, lookup},
};
use anyhow::{Result, bail, ensure};
use protocol::{Params, Source, Track};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub mod inference;
mod mechanics_cards;
mod photon_cards;
mod space_cards;

fn concept(id: &str) -> Option<(&'static str, &'static str)> {
    if id == "REL-01" {
        return Some((
            "反转车速后再移相机。分别比较发射时差和接收时差。",
            "站台同时的两事件在车厢系相差 −γvΔx/c² 秒。换相机只改传播时延。",
        ));
    }
    mechanics_cards::card(id)
        .or_else(|| photon_cards::card(id))
        .or_else(|| space_cards::card(id))
}
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reading {
    pub id: String,
    pub tick: u64,
    pub name: String,
    pub value: f64,
    pub unit: String,
    pub negative: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evidence {
    pub experiment: String,
    pub model: String,
    pub revision: u64,
    pub question: String,
    pub limit: String,
    pub samples: Vec<Reading>,
    pub controls: Vec<(String, f64, String)>,
    // The local identity never goes to an inference provider.
    #[serde(skip)]
    pub run: u64,
    #[serde(skip)]
    pub locked: bool,
}
impl Evidence {
    pub fn selected(r: &Recipe, seq: u64, revision: u64, locked: bool) -> Result<Self> {
        let (s, _) = lookup(r.index()?).ok_or_else(|| anyhow::anyhow!("实验不可用"))?;
        let mut samples = vec![];
        if seq != 0 {
            let c = r
                .samples
                .iter()
                .find(|v| v.seq == seq)
                .ok_or_else(|| anyhow::anyhow!("选区已失效"))?;
            ensure!(c.tick <= r.tick, "样本超出运行");
            for (j, (k, v, u)) in c.readings.iter().enumerate() {
                // Keep all three observed gate velocities. Include their
                // inferred inertia ratios only when the corresponding gates fired.
                if (r.experiment == "MEC-03" && !k.ends_with("反推惯量比") && j >= 3)
                    || locked
                    || r.withhold(k)
                    || r.forecast(c.tick, k)
                    || k.contains("理论")
                    || k.contains("隐藏")
                    || k.contains("模型")
                    || k.contains("预测")
                {
                    continue;
                }
                ensure!(v.is_finite() && !u.is_empty());
                samples.push(Reading {
                    id: format!("s{seq}.{j}"),
                    tick: c.tick,
                    name: k.clone(),
                    value: *v,
                    unit: u.clone(),
                    negative: None,
                });
                if samples.len() >= 6 {
                    break;
                }
            }
        }
        Ok(Self {
            run: r.run_id,
            experiment: r.experiment.clone(),
            model: r.model.clone(),
            question: s.question.into(),
            samples,
            limit: s.limit.into(),
            revision,
            locked,
            controls: vec![],
        })
    }
    // Only explicitly selected events. For the ten-period task the student
    // requests the first 11 negative crossings as a single selection.
    pub fn gates(t: Track<'_>, indices: &[usize], revision: u64, locked: bool) -> Result<Self> {
        ensure!(
            indices.len() <= 11 && indices.iter().collect::<BTreeSet<_>>().len() == indices.len(),
            "重复或过多事件"
        );
        if indices.len() > 2 {
            ensure!(
                indices.len() == 11
                    && indices
                        .windows(2)
                        .all(|w| w[0].checked_add(2) == Some(w[1])),
                "十周期需要连续十一枚同向标记"
            );
        }
        let p = t.params;
        let mut samples = vec![];
        for &i in indices {
            let e = t.events.get(i).ok_or_else(|| anyhow::anyhow!("未知过门"))?;
            ensure!(e.run_id == t.now.run_id);
            samples.push(Reading {
                id: format!("s{}", e.sample_id),
                tick: e.tick,
                name: "过门".into(),
                value: e.time_s,
                unit: "s".into(),
                negative: Some(e.negative),
            });
        }
        let controls = if locked {
            vec![]
        } else {
            vec![
                ("L".into(), p.length_m, "m".into()),
                ("g".into(), p.gravity_m_s2, "m/s^2".into()),
                ("theta".into(), p.angle_rad, "rad".into()),
            ]
        };
        Ok(Self {
            experiment: "MEC-01".into(),
            model: "pendulum-nonlinear@1".into(),
            run: t.now.run_id,
            revision,
            locked,
            controls,
            samples: if locked { vec![] } else { samples },
            question: "这两次过门之间是一个完整周期吗？".into(),
            limit: "静止释放，无阻力；大角下小角近似有偏差".into(),
        })
    }
    pub fn hint(&self, depth: usize) -> String {
        if self.locked {
            return "答案已隐藏，请先独立采样复验".into();
        }
        let Some(a) = self.samples.first() else {
            return format!("证据不足，请选择样本。{}", self.question);
        };
        let value = if a.value != 0. && !(0.001..10000.).contains(&a.value.abs()) {
            format!("{:.5e}", a.value)
        } else {
            format!("{:.6}", a.value)
        };
        let cite = format!("#{} {} {} {}", a.id, a.name, value, a.unit);
        if self.experiment == "MEC-01" {
            let Some(b) = self.samples.last().filter(|q| q.id != a.id) else {
                return format!("{cite}。只选了一次过门，请补选同向事件");
            };
            let directions = |v: &Reading| {
                if v.negative == Some(true) {
                    "负向"
                } else {
                    "正向"
                }
            };
            let pair = format!("#{} {} / #{} {}", a.id, directions(a), b.id, directions(b));
            if a.negative != b.negative {
                return format!("{pair}。方向相反，含半周期。请找下一次同向过门");
            }
            if depth == 0 {
                return format!("{pair}。检查跨了几次同向间隔");
            }
            let delta = (a.value - b.value).abs();
            if self.samples.len() == 11 && self.samples.iter().all(|r| r.negative == a.negative) {
                return format!(
                    "{pair}。十周期均值 {delta:.6} / 10 = {:.6} s。{}",
                    delta / 10.,
                    self.limit
                );
            }
            return format!("{pair}。同向间隔 {delta:.6} s。相邻同向才是一周期");
        }
        if self.experiment == "MEC-03" && depth >= 2 {
            let inferred: Vec<_> = ["甲反推惯量比", "乙反推惯量比", "丙反推惯量比"]
                .iter()
                .filter_map(|name| self.samples.iter().find(|r| r.name == *name))
                .collect();
            if inferred.len() != 3 {
                return format!("{cite}。还缺终点样本，等三门触发再用末速反推惯量比");
            }
            let ratios = inferred
                .iter()
                .map(|r| format!("#{} {:.3}", r.id, r.value))
                .collect::<Vec<_>>()
                .join(" / ");
            return format!(
                "{cite}。纯滚动 I/(mR²)=2gh/v²−1，甲乙丙 {ratios}。交换内芯复验，打滑时失效"
            );
        }
        let extra = concept(&self.experiment);
        let note = match self.experiment.as_str() {
            "WAV-01" => "单帧过零不能判节点。只转相位，比较两周期振幅",
            "OPT-01" => "固定缝距，改缝宽。分开看点强与有限像素",
            "QM-01" => "屏没有路径记录，单个落点无法判过缝。改正交标记再统计",
            "QO-01" => "一次未符合不能证明相消。时延与偏振均可能，先扫延迟再校准偏振",
            "EM-01" => "磁通峰值不等于变化率峰值。比较中心前后电压",
            "AST-01" => "仅凭光谱不能唯一判定总质量。改变倾角做对照",
            _ => extra.map_or("单个条件不足以归因，请只改变一个参数复验", |x| x.0),
        };
        match depth {
            0 => format!("{cite}。{}", self.question),
            1 => format!("{cite}。{note}"),
            _ => {
                let relation = match self.experiment.as_str() {
                    "WAV-01" => "以最大与最小合成水位之差的一半估振幅，同相和反相共用高度刻度",
                    "OPT-01" => {
                        "缝距乘角度正弦等于整数倍波长，缝宽乘角度正弦等于一倍波长时包络为零"
                    }
                    "QM-01" => "纯标记下，干涉余弦项乘标记夹角余弦，正交时只剩包络",
                    "QO-01" => "符合率由中格次数除以总试次求出。理想预测是重叠模方的补量除以二",
                    "EM-01" => "电动势为总磁通对时间变化率的相反数",
                    "AST-01" => "两颗星的速度半幅与质量反比，倾角改变投影",
                    _ => extra.map_or(self.question.as_str(), |x| x.1),
                };
                let stop = |s: &str| {
                    if s.ends_with(['。', '？', '！']) {
                        ""
                    } else {
                        "。"
                    }
                };
                format!(
                    "{cite}。{note}{}{relation}{}适用条件为{}",
                    stop(note),
                    stop(relation),
                    self.limit
                )
            }
        }
    }
    pub fn feedback(&self, denominator: Option<u64>) -> String {
        if self.locked || self.samples.is_empty() {
            return "请补充解锁的匿名样本".into();
        }
        if denominator.is_none_or(|x| x == 0) {
            return format!("请为 #{} 补充总试次，暂不评分", self.samples[0].id);
        }
        format!("教师待审。{}", self.hint(1))
    }
}

/// Restricted actions. Numeric conclusions and markers are constructed
/// locally. Provider prose never becomes a measurement or a command.
#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub schema: u8,
    pub request_id: String,
    pub proposal_id: String,
    pub base: Base,
    pub evidence: Vec<String>,
    pub claim: Claim,
    pub action: String,
    pub args: serde_json::Value,
}
#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Base {
    pub run_id: String,
    pub revision: u64,
    pub experiment: String,
}
#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub kind: String,
    pub text: String,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Change {
    field: String,
    value: f64,
    unit: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Branch {
    start: String,
    changes: Vec<Change>,
    hold: Vec<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sweep {
    field: String,
    unit: String,
    values: Vec<f64>,
    trials: u64,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    sample: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Range {
    first: String,
    last: String,
}
#[derive(Debug, PartialEq)]
pub enum Checked {
    Text(String),
    Mark(u64),
    Replay(u64, u64),
    Branch(Params),
    Sweep(Vec<f64>, u64),
}

pub fn validate(json: &str, request: &str, e: &Evidence) -> Result<Checked> {
    ensure!(!e.locked && json.len() <= 8192, "隐藏字段或超预算");
    let m: Envelope = serde_json::from_str(json)?;
    let run = format!("p{:02}", e.run);
    ensure!(
        m.schema == 1
            && m.request_id == request
            && !request.is_empty()
            && !m.proposal_id.is_empty()
            && m.base.run_id == run
            && m.base.revision == e.revision
            && m.base.experiment == e.experiment,
        "请求已过期"
    );
    let sample = |id: &str| e.samples.iter().find(|s| id == format!("{run}.{}", s.id));
    for k in &m.evidence {
        ensure!(
            sample(k).is_some()
                || e.controls
                    .iter()
                    .any(|v| k == &format!("{run}.initial.{}", v.0))
                || (e.experiment == "MEC-01" && k == &format!("{run}.s0")),
            "引用未开放"
        );
    }
    ensure!(
        !m.evidence.is_empty() && m.claim.text.len() <= 768,
        "缺少依据"
    );
    let tick = |k: &String| -> Result<u64> {
        ensure!(m.evidence.contains(k), "样本未引用");
        sample(k)
            .map(|r| r.tick)
            .ok_or_else(|| anyhow::anyhow!("非仪器样本"))
    };
    match m.action.as_str() {
        "ask" | "explain" => {
            ensure!(m.args == serde_json::json!({}) && m.claim.kind == "explanation");
            ensure!(m.evidence.iter().any(|s| sample(s).is_some()));
            Ok(Checked::Text(e.hint(1)))
        }
        "highlight" => {
            let a: Anchor = serde_json::from_value(m.args)?;
            Ok(Checked::Mark(tick(&a.sample)?))
        }
        "preview_replay" => {
            let a: Range = serde_json::from_value(m.args)?;
            let (l, h) = (tick(&a.first)?, tick(&a.last)?);
            ensure!(l < h);
            Ok(Checked::Replay(l, h))
        }
        "propose_branch" => {
            let b: Branch = serde_json::from_value(m.args)?;
            ensure!(
                m.claim.kind == "prediction"
                    && e.experiment == "MEC-01"
                    && b.start == "initial"
                    && b.changes.len() == 1
            );
            let c = &b.changes[0];
            ensure!(
                c.field == "g" && c.unit == "m/s^2" && b.hold == ["L", "theta", "omega"],
                "非法字段、单位或控制量"
            );
            for id in ["s0", "initial.g", "initial.L"] {
                ensure!(m.evidence.contains(&format!("{run}.{id}")));
            }
            let val = |k: &str| {
                e.controls
                    .iter()
                    .find(|v| v.0 == k)
                    .map(|v| v.1)
                    .ok_or_else(|| anyhow::anyhow!("条件不可用"))
            };
            let p = Params {
                gravity_m_s2: val("g")?,
                length_m: val("L")?,
                angle_rad: val("theta")?,
            };
            let proposed = inverse(p, 2., false)?;
            ensure!(
                (c.value - proposed.gravity_m_s2).abs() < 1e-12,
                "与翻倍目标不符"
            );
            Ok(Checked::Branch(proposed))
        }
        "propose_sweep" => {
            let b: Sweep = serde_json::from_value(m.args)?;
            ensure!(
                e.experiment == "QO-01"
                    && b.field == "delay"
                    && b.unit == "fs"
                    && b.trials > 0
                    && b.trials <= 4096
                    && (1..=61).contains(&b.values.len())
                    && b.values.iter().all(|v| (-300.0..=300.).contains(v)),
                "扫描越界或超预算"
            );
            Ok(Checked::Sweep(b.values, b.trials))
        }
        _ => bail!("未知动作"),
    }
}

/// The nonlinear period scales exactly as sqrt(L/g) at fixed amplitude.
pub fn inverse(p: Params, ratio: f64, locked: bool) -> Result<Params> {
    ensure!(
        p.valid() && p.angle_rad != 0. && p.gravity_m_s2 > 0. && ratio.is_finite() && ratio > 0.
    );
    ensure!(!locked || ratio == 1., "全部锁定，目标无解");
    let next = Params {
        gravity_m_s2: p.gravity_m_s2 / ratio.powi(2),
        ..p
    };
    ensure!(next.valid() && next.gravity_m_s2 > 0., "超出重力范围");
    Ok(next)
}
#[derive(Default)]
pub struct Proposal {
    pending: Option<(Evidence, Params)>,
    accepted: Option<(Evidence, u64)>,
}
impl Proposal {
    pub fn preview(&mut self, e: &Evidence, p: Params) -> Result<String> {
        ensure!(
            e.run != 0 && !e.locked && e.experiment == "MEC-01",
            "先释放摆球并开放参数"
        );
        let next = inverse(p, 2., false)?;
        ensure!(
            e.controls
                .iter()
                .map(|v| v.1)
                .eq([p.length_m, p.gravity_m_s2, p.angle_rad])
        );
        self.pending = Some((e.clone(), next));
        self.accepted = None;
        Ok(format!(
            "预测周期翻倍。g 从 {:.6} 到 {:.6} m/s^2，L {:.2} m 与初角 {:.4} rad 不变。静止重开一轮，保留原轮，可驳回。",
            p.gravity_m_s2, next.gravity_m_s2, p.length_m, p.angle_rad
        ))
    }
    pub fn reject(&mut self) {
        self.pending = None;
    }
    pub fn confirm(
        &mut self,
        e: &Evidence,
        run: &Run,
        id: u64,
        source: Source,
    ) -> Result<(u64, Option<Run>)> {
        if let Some((q, previous)) = &self.accepted
            && q == e
        {
            return Ok((*previous, None));
        }
        let Some((base, p)) = &self.pending else {
            bail!("无待确认提案")
        };
        ensure!(
            base == e
                && run.track(None).now.run_id == e.run
                && inverse(run.track(None).params, 2., false)? == *p,
            "原运行或选区已改变"
        );
        let next = run.branch(id, *p, source)?;
        self.pending = None;
        self.accepted = Some((e.clone(), id));
        Ok((id, Some(next)))
    }
}

/// HOM sweep advances by one point per call. The remaining entries stay
/// missing on interruption. Replays reference the saved counts directly.
#[derive(Debug, Clone, Serialize)]
pub struct Scan {
    pub delays: Vec<f64>,
    pub results: Vec<Option<[u32; 3]>>,
    pub trials: u64,
    pub seed: u64,
    pub polarization: f64,
    pub hidden: bool,
}
impl Scan {
    pub fn new(r: &Recipe, delays: Vec<f64>, trials: u64) -> Result<Self> {
        ensure!(
            r.experiment == "QO-01"
                && lookup(r.index()?).is_some_and(|(s, _)| s.valid(&r.params))
                && (1..=61).contains(&delays.len())
                && (1..=4096).contains(&trials)
                && delays.iter().all(|x| (-300.0..=300.).contains(x))
        );
        Ok(Self {
            results: vec![None; delays.len()],
            delays,
            trials,
            seed: r.seed,
            polarization: r.params[1],
            hidden: r.params[3] > 0.5,
        })
    }
    pub fn step(&mut self) -> bool {
        let Some(j) = self.results.iter().position(Option::is_none) else {
            return false;
        };
        let p = [
            self.delays[j],
            self.polarization,
            0.,
            self.hidden as u8 as f64,
        ];
        let mut counts = [0; 3];
        for i in 0..self.trials {
            let (_, d) = crate::lab::qo::photon_pair(&p, self.seed, i);
            counts[d] += 1;
        }
        self.results[j] = Some(counts);
        true
    }
    pub fn diagnosis(&self) -> String {
        let Some((j, x)) = self
            .results
            .iter()
            .enumerate()
            .filter_map(|(j, r)| Some((j, r.as_ref()?[1])))
            .min_by_key(|(_, x)| *x)
        else {
            return "证据不足，请先扫时延".into();
        };
        let msg = if self.results.iter().flatten().count() < 2 {
            "仅一个点，失配未定"
        } else {
            "时延与偏振仍需独立校准"
        };
        let next = [-60., 0., 60., 100., -100.]
            .into_iter()
            .map(|tau: f64| {
                let a = 0.5
                    * (1.
                        - self.polarization.cos().powi(2) * (-((tau + 60.) / 100.).powi(2)).exp());
                let b = 0.5 * (1. - 0.5 * (-(tau / 100.).powi(2)).exp());
                (
                    tau,
                    (a - b).abs() / ((a * (1. - a) + b * (1. - b)) / self.trials as f64).sqrt(),
                )
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        format!(
            "最低观测 {} fs，{x}/{}。{msg}。建议复测 {} fs，两假设相差约 {:.1} 倍合成标准误。",
            self.delays[j], self.trials, next.0, next.1
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cue {
    pub tick: u64,
    pub anchor: String,
    pub caption: String,
    pub pause: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Draft {
    pub experiment: String,
    pub source: String,
    pub prompt: String,
    pub assumptions: String,
    pub cues: Vec<Cue>,
}
impl Draft {
    pub fn from_selection(e: &Evidence, prompt: &str) -> Result<Self> {
        ensure!(!e.locked && !e.samples.is_empty() && prompt.len() <= 512);
        let mut cues = vec![Cue {
            tick: 0,
            anchor: "initial".into(),
            caption: e.question.clone(),
            pause: true,
        }];
        for r in e.samples.iter().take(11) {
            cues.push(Cue {
                tick: r.tick,
                anchor: r.id.clone(),
                caption: format!("{}  {:.5} {}", r.name, r.value, r.unit),
                pause: false,
            });
        }
        let counter = match e.experiment.as_str() {
            "MEC-01" => "换成六十度，检验小角近似",
            "QO-01" => "转到正交偏振，重复延迟扫描",
            "QM-01" => "留下正交标记，关闭读出面板",
            _ => "更改单一条件再测量",
        };
        cues.push(Cue {
            tick: e.samples.last().unwrap().tick,
            anchor: "contrast".into(),
            caption: counter.into(),
            pause: true,
        });
        Ok(Self {
            experiment: e.experiment.clone(),
            source: format!("本地规则 / {} / 模拟", e.model),
            prompt: prompt.into(),
            assumptions: e.limit.clone(),
            cues,
        })
    }
}
