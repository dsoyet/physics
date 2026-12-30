//! Versioned local lessons. A published assignment is an immutable keyframe,
//! author rubric and hand-selected parameter interval. No model service involved.
use crate::lab::{Recipe, lookup};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;
pub mod room;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub frame: Recipe,
    pub variable: usize,
    pub range: [f64; 2],
    pub prompt: String,
    pub hint: String,
    pub answer: String,
    pub min_samples: usize,
    pub rubric: String,
    pub transfer: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub schema: u32,
    pub version: u64,
    pub cards: Vec<Card>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submission {
    pub version: u64,
    pub step: usize,
    pub first: i8,
    pub revised: Vec<i8>,
    pub evidence: Vec<Recipe>,
    pub explanation: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Assessment {
    pub ids: Vec<String>,
    pub values: Vec<(String, f64, String)>,
    pub qualified: bool,
    pub review: String,
    pub rubric: String,
}
impl Card {
    pub fn pin(run: &Recipe, tick: u64) -> Result<Self> {
        ensure!(tick <= run.tick);
        let mut frame = run.clone();
        frame.tick = tick;
        frame.samples.retain(|s| s.tick <= tick);
        frame.predictions.clear();
        let (s, _) = lookup(frame.index()?).context("missing model")?;
        let a = &s.params[0];
        Ok(Self {
            frame,
            variable: 0,
            range: [a.min, a.max],
            prompt: s.question.into(),
            hint: s.limit.into(),
            answer: "保持其他条件，比较同一通道的两次模拟读数。".into(),
            min_samples: 2,
            rubric: "两组条件与样本可复算，解释由教师评阅。".into(),
            transfer: false,
        })
    }
    pub fn select(&mut self, j: usize) -> Result<()> {
        let (s, _) = lookup(self.frame.index()?).context("missing model")?;
        let a = s.params.get(j).context("unknown parameter")?;
        self.variable = j;
        self.range = [a.min, a.max];
        Ok(())
    }
    pub fn check(&self) -> Result<()> {
        let r = Recipe::restore(&serde_json::to_string(&self.frame)?)?;
        let (s, _) = lookup(r.index()?).context("missing model")?;
        let a = s.params.get(self.variable).context("missing parameter")?;
        ensure!(
            self.range[0] >= a.min
                && self.range[0] <= r.params[self.variable]
                && self.range[1] <= a.max
                && self.range[1] >= r.params[self.variable]
                && self.range[0] < self.range[1]
        );
        ensure!((2..=8).contains(&self.min_samples) && self.frame.predictions.is_empty());
        for k in [&self.prompt, &self.hint, &self.answer, &self.rubric] {
            ensure!(k.chars().count() <= 256 && !k.trim().is_empty());
        }
        Ok(())
    }
    pub fn work(&self, id: u64, value: f64) -> Result<Recipe> {
        ensure!(self.range[0] <= value && self.range[1] >= value);
        let mut child = self
            .frame
            .branch(id, self.frame.tick, self.variable, value)?;
        child.tick = self.frame.tick;
        child.measure()?;
        Ok(child)
    }
}
impl Lesson {
    pub fn interference() -> Result<Self> {
        let mut cards = vec![];
        for (i, k, answer) in [
            (16, 600, "固定缝距，改变缝宽会移动衍射零点。"),
            (48, 16384, "正交标记使干涉项消失，单点无法判定路径。"),
            (48, 16384, "改变波长后重测，比较像素宽度与峰间距。"),
        ] {
            let mut r = Recipe::new(i, cards.len() as u64 + 1, protocol::Source::Example)
                .context("unregistered")?;
            if cards.len() == 2 {
                let j = lookup(i)
                    .context("unknown experiment")?
                    .0
                    .params
                    .iter()
                    .position(|p| p.unit == "nm")
                    .context("missing wavelength")?;
                r.params[j] = 500.;
            }
            r.tick = k;
            r.measure()?;
            let mut c = Card::pin(&r, k)?;
            c.answer = answer.into();
            if cards.len() == 2 {
                c.transfer = true;
                c.prompt = "换一种波长，用新测量说明一条近似的局限。".into();
            }
            cards.push(c);
        }
        Ok(Self {
            schema: 1,
            version: 1,
            cards,
        })
    }
    pub fn check(&self) -> Result<()> {
        ensure!(self.schema == 1 && self.version > 0 && (1..=16).contains(&self.cards.len()));
        for card in &self.cards {
            card.check()?;
        }
        Ok(())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 2_000_000);
        let lesson: Self = serde_json::from_slice(bytes)?;
        lesson.check()?;
        Ok(lesson)
    }
    /// Deliberate whitelist, separate from the author archive and private gradebook.
    pub fn preview(&self, step: usize) -> Result<serde_json::Value> {
        let c = self.cards.get(step).context("no card")?;
        Ok(
            serde_json::json!({"version":self.version,"step":step,"experiment":c.frame.experiment,"tick":c.frame.tick,"prompt":c.prompt,"variable":c.variable,"range":c.range,"min_samples":c.min_samples,"hint":if c.transfer{None}else{Some(&c.hint)}}),
        )
    }
    pub fn grade(&self, s: &Submission) -> Result<Assessment> {
        ensure!(
            s.version == self.version
                && s.evidence.len() <= 8
                && (-1..=1).contains(&s.first)
                && s.revised.iter().all(|v| (-1..=1).contains(v))
        );
        let c = self.cards.get(s.step).context("unknown question")?;
        let mut ids = vec![];
        let mut values = vec![];
        let mut conditions = vec![];
        for e in &s.evidence {
            let v = *e.params.get(c.variable).context("missing parameter")?;
            let valid = c.work(e.run_id, v)?;
            ensure!(
                serde_json::to_value(e)? == serde_json::to_value(valid)?,
                "modified sample"
            );
            let a = &e.samples[0];
            let id = format!("{}.{}", e.run_id, a.seq);
            ensure!(!ids.contains(&id), "duplicate sample");
            ids.push(id);
            values.push(a.readings[0].clone());
            if !conditions.contains(&v) {
                conditions.push(v);
            }
        }
        Ok(Assessment {
            ids,
            values,
            qualified: conditions.len() >= c.min_samples && !s.explanation.trim().is_empty(),
            review: "待教师评阅".into(),
            rubric: c.rubric.clone(),
        })
    }
    pub fn reveal(&self, s: &Submission) -> Result<&str> {
        ensure!(self.grade(s)?.qualified, "insufficient evidence");
        Ok(&self.cards[s.step].answer)
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Hom {
    pub seed: u64,
    pub cell: Option<usize>,
    pub samples: Vec<Recipe>,
    pub ratios: Vec<f64>,
    pub diagnostic: Vec<Recipe>,
    pub calibration: Option<f64>,
    pub interpretation: String,
    pub rubric_version: u64,
    pub teacher: Option<(bool, String)>,
}
impl Hom {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            rubric_version: 1,
            ..Default::default()
        }
    }
    fn run(&self, tau: f64, alpha: f64, fault: bool, n: u64, id: u64) -> Result<Recipe> {
        let mut r = Recipe::new(56, id, protocol::Source::Example).context("HOM unavailable")?;
        r.tick = n;
        r.seed = self.seed;
        r.params[0] = tau;
        r.params[1] = alpha;
        r.params[3] = if fault { 1. } else { 0. };
        r.measure()?;
        Ok(r)
    }
    pub fn sample(&mut self, orthogonal: bool) -> Result<()> {
        ensure!(self.samples.len() < 8);
        self.samples.push(self.run(
            0.,
            if orthogonal { FRAC_PI_2 } else { 0. },
            false,
            4096,
            self.samples.len() as u64 + 1,
        )?);
        Ok(())
    }
    pub fn count(sample: &Recipe) -> Result<(u64, u64)> {
        let r = sample.samples.first().context("missing denominator")?;
        let n = r.readings.get(..3).context("missing counts")?;
        ensure!(
            sample.experiment == "QO-01"
                && r.tick > 0
                && n.iter().map(|i| i.1).sum::<f64>() == r.tick as f64
        );
        Ok((n[1].1 as u64, r.tick))
    }
    pub fn recompute(&mut self, cell: usize) -> Result<()> {
        ensure!(cell < 3);
        let values: Result<Vec<f64>> = self
            .samples
            .iter()
            .map(|r| {
                let (_, n) = Self::count(r)?;
                Ok(r.samples[0].readings[cell].1 / n as f64)
            })
            .collect();
        self.ratios = values?;
        Ok(())
    }
    pub fn grade(&self) -> Result<[Option<bool>; 4]> {
        let mut marks = [
            self.cell.map(|i| i == 1),
            None,
            None,
            self.teacher.as_ref().map(|v| v.0),
        ];
        if self.samples.len() >= 2 {
            let mut alpha = vec![];
            let mut correct = true;
            for (i, r) in self.samples.iter().enumerate() {
                let (k, n) = Self::count(r)?;
                ensure!(r.seed == self.seed && r.params.get(3) == Some(&0.));
                Recipe::restore(&serde_json::to_string(r)?)?;
                if !alpha.contains(&r.params[1]) {
                    alpha.push(r.params[1]);
                }
                correct &= self
                    .ratios
                    .get(i)
                    .is_some_and(|v| (v - k as f64 / n as f64).abs() < 1e-9);
            }
            marks[1] = Some(
                alpha.contains(&0.)
                    && alpha.contains(&FRAC_PI_2)
                    && self.samples.iter().all(|r| {
                        r.params[0] == self.samples[0].params[0]
                            && r.params[2] == self.samples[0].params[2]
                    }),
            );
            if self.ratios.len() == self.samples.len() {
                marks[2] = Some(correct);
            }
        }
        Ok(marks)
    }
    pub fn start_fault(&mut self) -> Result<()> {
        self.diagnostic = vec![self.run(0., 0., true, 64, 100)?];
        self.calibration = None;
        self.interpretation.clear();
        self.teacher = None;
        Ok(())
    }
    pub fn scan(&mut self) -> Result<()> {
        ensure!(!self.diagnostic.is_empty());
        self.diagnostic.truncate(1);
        for i in -30..=30 {
            self.diagnostic
                .push(self.run(i as f64 * 10., 0., true, 4096, (i + 131) as u64)?);
        }
        Ok(())
    }
    pub fn calibrate(&mut self) {
        self.calibration = Some(if self.seed.is_multiple_of(2) { 45. } else { 0. });
    }
    pub fn reveal(&self) -> Result<&'static str> {
        ensure!(
            self.diagnostic.len() >= 3
                && self.calibration.is_some()
                && !self.interpretation.is_empty()
        );
        Ok(if self.seed.is_multiple_of(2) {
            "偏振固定45度"
        } else {
            "延迟多60飞秒"
        })
    }
    pub fn review(&mut self, approved: bool, reason: String) -> Result<()> {
        self.reveal()?;
        ensure!(!reason.trim().is_empty() && self.teacher.is_none());
        self.teacher = Some((approved, reason));
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_station_replay() -> Result<()> {
        let lesson = Lesson::interference()?;
        let archived = serde_json::to_vec(&lesson)?;
        let reopened = Lesson::decode(&archived)?;
        for (i, c) in reopened.cards.iter().enumerate() {
            let v = lesson.preview(i)?.to_string();
            assert!(!v.contains(&c.answer) && (!c.transfer || !v.contains(&c.hint)));
            let mut s = Submission {
                version: 1,
                step: i,
                first: 1,
                revised: vec![0],
                evidence: vec![],
                explanation: "增加变量后重核".into(),
            };
            assert!(lesson.reveal(&s).is_err());
            for (j, x) in c.range.into_iter().enumerate() {
                s.evidence.push(c.work(80 + j as u64, x)?);
            }
            assert_eq!(lesson.reveal(&s)?, c.answer);
            assert_eq!(reopened.grade(&s)?.ids, ["80.1", "81.1"]);
            s.evidence[0].samples[0].readings[0].1 += 1.;
            assert!(lesson.grade(&s).is_err());
        }
        let mut bad = lesson;
        bad.cards[0].frame.model = "v999".into();
        assert!(Lesson::decode(&serde_json::to_vec(&bad)?).is_err());
        Ok(())
    }
    #[test]
    fn hom_grade() -> Result<()> {
        for seed in [5101, 5102] {
            let mut h = Hom::new(seed);
            assert_eq!(h.grade()?, [None; 4]);
            h.cell = Some(1);
            h.sample(false)?;
            h.sample(true)?;
            h.recompute(1)?;
            assert_eq!(h.grade()?, [Some(true), Some(true), Some(true), None]);
            h.start_fault()?;
            assert!(h.reveal().is_err());
            h.scan()?;
            h.calibrate();
            h.interpretation = "先查极小值，再看校准".into();
            h.review(true, "已引两项证据".into())?;
            assert_eq!(h.grade()?[3], Some(true));
        }
        Ok(())
    }
}
