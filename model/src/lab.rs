//! Per-experiment recipes. Coordinates of display primitives in [-1,1] x [-0.65,0.65] x [-0.55,0.55].
use serde::{Deserialize, Serialize};
pub type Text = &'static str;
pub type Point = [f64; 3];
pub const BLUE: u32 = 0x64bcff;
pub const GOLD: u32 = 0xffbd59;
pub const MINT: u32 = 0x47ecd0;
pub const PINK: u32 = 0xff8698;
pub const WHITE: u32 = 0xe4f2ff;

#[derive(Clone, Debug, Serialize)]
pub struct Param {
    pub name: Text,
    pub unit: Text,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub step: f64,
}
impl Param {
    /// Express UI steps relative to the calibrated default. Otherwise +0.05
    /// then -0.05 can turn 0.1 into 0.10000000000000002, moving an endpoint
    /// test to the wrong side of a gate. Preserve off-grid imported values.
    pub fn detent(&self, value: f64, steps: i32) -> f64 {
        let n = (value - self.default) / self.step;
        let tolerance = 8. * f64::EPSILON * value.abs().max(self.default.abs()).max(self.step);
        let x = if (value - (self.default + n.round() * self.step)).abs() <= tolerance {
            self.default + (n.round() + f64::from(steps)) * self.step
        } else {
            value + f64::from(steps) * self.step
        };
        x.clamp(self.min, self.max)
    }
    fn accepts(&self, v: f64) -> bool {
        if !(self.min..=self.max).contains(&v) {
            return false;
        }
        // In this catalog, dimensionless selectors and counts have integral
        // steps. Keep continuous physical inputs independent of UI increments.
        if self.unit != "1" || self.step < 1. || matches!(self.name, "质量比" | "形变放大") {
            return true;
        }
        // Signed selectors have two positions. Zero would remove the field.
        if self.min == -1. && self.max == 1. && self.step == 2. {
            return v.abs() == 1.;
        }
        v.fract() == 0.
    }
}
pub fn param(name: Text, unit: Text, min: f64, max: f64, default: f64, step: f64) -> Param {
    Param {
        name,
        unit,
        min,
        max,
        default,
        step,
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Spec {
    pub params: Vec<Param>,
    pub duration: f64,
    pub question: Text,
    pub limit: Text,
    pub seed: u64,
    pub trials: bool,
}
impl Spec {
    pub fn new(params: Vec<Param>, duration: f64, question: Text, limit: Text) -> Self {
        Self {
            params,
            duration,
            question,
            limit,
            seed: 4101,
            trials: false,
        }
    }
    pub fn trials(mut self, seed: u64) -> Self {
        self.trials = true;
        self.seed = seed;
        self
    }
    pub fn defaults(&self) -> Vec<f64> {
        self.params.iter().map(|p| p.default).collect()
    }
}
#[derive(Clone, Debug, Serialize, Default, PartialEq)]
pub struct Frame {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rolling: Option<[mec::Rolling; 3]>,
    pub readings: Vec<(Text, f64, Text)>,
    pub lines: Vec<(Point, Point, u32)>,
    pub balls: Vec<(Point, f64, u32)>,
    pub handles: Vec<(Point, usize)>,
    pub note: Text,
}
impl Frame {
    pub fn read(&mut self, name: Text, value: f64, unit: Text) {
        self.readings.push((name, value, unit))
    }
    pub fn line(&mut self, a: Point, b: Point, color: u32) {
        self.lines.push((a, b, color))
    }
    pub fn ball(&mut self, a: Point, r: f64, color: u32) {
        self.balls.push((a, r, color))
    }
    pub fn handle(&mut self, a: Point, index: usize) {
        self.handles.push((a, index))
    }
}
/// SplitMix64 counter sampling with open interval output.
pub fn uniform(seed: u64, index: u64) -> f64 {
    let mut z = seed.wrapping_add(index.wrapping_add(1).wrapping_mul(0x9e3779b97f4a7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    (((z ^ (z >> 31)) >> 12) as f64 + 0.5) / 4503599627370496.
}
mod catalog;
#[cfg(test)]
mod validation;
use anyhow::{Result, ensure};
pub use catalog::CATALOG;
type Solver = fn(u8, &[f64], f64, u64) -> Frame;
macro_rules! domains {
    ($($i:literal=>$name:ident),* $(,)?) => {
        $(pub mod $name;)*
        pub fn lookup(index:usize)->Option<(Spec,Solver)>{
            let n=(index%8+1) as u8;
            if index==0{return None} // original 240 Hz engine
            match index/8 {
                $($i=>Some(($name::spec(n),$name::solve)),)*
                _=>None,
            }
        }
    }
}
domains! {0=>mec,1=>wav,2=>opt,3=>em,4=>thm,5=>flu,6=>qm,7=>qo,10=>hep,11=>ast,8=>rel,9=>mat}
impl Spec {
    pub fn ticks(&self) -> u64 {
        if self.trials {
            self.duration as u64
        } else {
            1200
        }
    }
    pub fn time(&self, tick: u64) -> f64 {
        if self.trials {
            tick as f64
        } else {
            tick as f64 * self.duration / 1200.
        }
    }
    pub fn valid(&self, p: &[f64]) -> bool {
        self.params.len() == p.len() && self.params.iter().zip(p).all(|(a, &v)| a.accepts(v))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Capture {
    pub tick: u64,
    pub seq: u64,
    pub readings: Vec<(String, f64, String)>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub schema: u32,
    pub model: String,
    pub experiment: String,
    pub run_id: u64,
    pub parent: Option<(u64, u64)>,
    pub units: Vec<String>,
    pub params: Vec<f64>,
    pub seed: u64,
    pub rng: String,
    pub tick: u64,
    pub clock: (f64, u64, String),
    pub source: protocol::Source,
    pub samples: Vec<Capture>,
    pub predictions: Vec<(u64, i8)>,
}
impl Recipe {
    pub fn new(index: usize, run_id: u64, source: protocol::Source) -> Option<Self> {
        let (s, _) = lookup(index)?;
        let id = CATALOG[index].0;
        Some(Self {
            schema: 2,
            model: format!("{id}@1"),
            experiment: id.into(),
            run_id,
            parent: None,
            units: s.params.iter().map(|p| p.unit.to_owned()).collect(),
            params: s.defaults(),
            seed: s.seed,
            rng: "splitmix64@1".into(),
            tick: 0,
            clock: (
                s.duration,
                s.ticks(),
                if s.trials { "trial" } else { "s" }.into(),
            ),
            source,
            samples: vec![],
            predictions: vec![],
        })
    }
    pub fn index(&self) -> Result<usize> {
        CATALOG
            .iter()
            .position(|x| x.0 == self.experiment)
            .ok_or_else(|| anyhow::anyhow!("unknown experiment"))
    }
    pub fn frame(&self, tick: u64) -> Result<Frame> {
        let i = self.index()?;
        let (s, solve) = lookup(i).ok_or_else(|| anyhow::anyhow!("missing solver"))?;
        ensure!(tick <= s.ticks() && s.valid(&self.params), "out of range");
        let f = solve((i % 8 + 1) as u8, &self.params, s.time(tick), self.seed);
        ensure!(
            f.readings
                .iter()
                .all(|(k, v, u)| !k.is_empty() && v.is_finite() && !u.is_empty())
                && f.lines
                    .iter()
                    .all(|(a, b, _)| a.iter().chain(b).all(|v| v.is_finite()))
                && f.balls
                    .iter()
                    .all(|(a, r, _)| r.is_finite() && a.iter().all(|v| v.is_finite()))
                && f.handles
                    .iter()
                    .all(|(a, j)| *j < self.params.len() && a.iter().all(|v| v.is_finite())),
            "invalid data"
        );
        Ok(f)
    }
    /// All prepared-condition changes start a fresh trajectory. Keep original cursor provenance.
    pub fn branch(&self, id: u64, tick: u64, j: usize, v: f64) -> Result<Self> {
        ensure!(id != self.run_id && tick <= self.tick && j < self.params.len());
        let mut b = self.clone();
        b.run_id = id;
        b.parent = Some((self.run_id, tick));
        b.params[j] = v;
        b.samples.clear();
        b.predictions.clear();
        b.tick = 0;
        b.frame(0)?;
        Ok(b)
    }
    fn capture(&self, tick: u64, seq: u64) -> Result<Capture> {
        let f = self.frame(tick)?;
        ensure!(!f.readings.is_empty(), "missing sample");
        Ok(Capture {
            tick,
            seq,
            readings: f
                .readings
                .into_iter()
                .map(|(k, v, u)| (k.into(), v, u.into()))
                .collect(),
        })
    }
    pub fn measure(&mut self) -> Result<()> {
        ensure!(self.samples.len() < 128);
        self.samples
            .push(self.capture(self.tick, self.samples.len() as u64 + 1)?);
        Ok(())
    }
    pub fn restore(json: &str) -> Result<Self> {
        ensure!(json.len() <= 2_000_000);
        let mut r: Self = serde_json::from_str(json)?;
        let base = Self::new(r.index()?, r.run_id, r.source)
            .ok_or_else(|| anyhow::anyhow!("model unavailable"))?;
        // The receiver is a passive target. Setting it on import must not
        // invent a historical prediction or change the trajectory and samples.
        if r.experiment == "MEC-02" && r.params.len() == 3 && r.units == base.units[..3] {
            r.params.push(base.params[3]);
            r.units.push(base.units[3].clone());
        }
        // Existing WAV-05 records used a straight track and fixed 28 m receivers.
        if r.experiment == "WAV-05" && r.params.len() == 2 && r.units == base.units[..2] {
            r.params.extend_from_slice(&base.params[2..]);
            r.units.extend_from_slice(&base.units[2..]);
        }
        // The two FLU-06 gate clamps only set passive observation points.
        // Keep the original measured channels and sample IDs byte-for-byte.
        if r.experiment == "FLU-06" && r.params.len() == 2 && r.units == base.units[..2] {
            r.params.extend_from_slice(&base.params[2..]);
            r.units.extend_from_slice(&base.units[2..]);
        }
        ensure!(
            r.model == base.model
                && r.units == base.units
                && r.schema == base.schema
                && r.clock == base.clock
                && r.rng == base.rng
                && r.samples.len() <= 128
                && r.predictions.len() <= 128
                && r.predictions.windows(2).all(|w| w[0].0 <= w[1].0)
                && r.predictions
                    .iter()
                    .all(|&(t, g)| t <= r.tick && (-1..=1).contains(&g))
                && r.parent
                    .is_none_or(|(id, t)| id != r.run_id && t <= r.clock.1)
        );
        r.frame(r.tick)?;
        // Validate legacy HEP-03's premature lifetime against the exact
        // seeded event before removing the future disclosure in memory.
        if r.experiment == "HEP-03" {
            let lifetime =
                -uniform(r.seed, 0).ln() * 1e-6 * if r.params[1] > 0.5 { r.params[0] } else { 1. };
            for c in &mut r.samples {
                if c.tick as f64 * r.clock.0 / (r.clock.1 as f64) < lifetime
                    && c.readings
                        .first()
                        .is_some_and(|(k, v, u)| k == "首个寿命" && *v == lifetime && u == "s")
                {
                    c.readings.remove(0);
                }
            }
        }
        let mut prev = 0;
        for (j, c) in r.samples.iter().enumerate() {
            ensure!(c.tick >= prev && c.tick <= r.tick, "sample mismatch");
            let expected = r.capture(c.tick, j as u64 + 1)?;
            ensure!(
                *c == expected || (r.experiment == "MEC-03" && mec::legacy_gate(c, &expected)),
                "sample mismatch"
            );
            prev = c.tick;
        }
        Ok(r)
    }
    /// Old files contain the full model schedule, including future arrivals.
    pub fn display_unit(&self) -> &'static str {
        if self.clock.2 == "trial" {
            "次"
        } else if matches!(
            self.experiment.as_str(),
            "MEC-08" | "QM-02" | "QM-03" | "QM-04" | "QM-05" | "HEP-06" | "HEP-07" | "HEP-08"
        ) {
            "自然单位"
        } else {
            "s"
        }
    }
    /// The archive keeps the original solver channels. During a blind orbit
    /// exercise the displays and tutor may only use the observed spectra.
    pub fn withhold(&self, key: &str) -> bool {
        self.experiment == "AST-01"
            && self.params[2] == 0.
            && matches!(key, "质量比" | "投影质量" | "总质量" | "间距")
    }
    pub fn forecast(&self, tick: u64, key: &str) -> bool {
        let time = self.clock.0 * tick as f64 / self.clock.1 as f64;
        match self.experiment.as_str() {
            "WAV-05" => wav::forecast(&self.params, time, key),
            "REL-03" => rel::forecast(self.params[0], time * 1e9, key),
            _ => false,
        }
    }
    pub fn csv(&self) -> String {
        let mut out = String::from("experiment,run_id,sample_id,tick,channel,value,unit,origin\n");
        for s in &self.samples {
            for (j, (k, v, u)) in s.readings.iter().enumerate() {
                out += &format!(
                    "{},{},{}.{}.{},{},\"{}\",{},\"{}\",{}\n",
                    self.experiment,
                    self.run_id,
                    self.run_id,
                    s.seq,
                    j,
                    s.tick,
                    k.replace('"', "\"\""),
                    v,
                    u.replace('"', "\"\""),
                    if self.forecast(s.tick, k) {
                        "prediction"
                    } else {
                        "simulation"
                    }
                );
            }
        }
        out
    }
}
#[test]
fn no_future_event_disclosure() {
    let mut wave = Recipe::new(12, 1, protocol::Source::Headless).unwrap();
    wave.tick = 600;
    wave.measure().unwrap();
    assert!(wave.forecast(600, "右探头") && wave.forecast(600, "左探头"));
    assert!(!wave.forecast(900, "左探头"));
    assert!(wave.csv().contains("prediction"));
    let e = crate::mentor::Evidence::selected(&wave, 1, 1, false).unwrap();
    assert!(e.samples.iter().all(|v| !v.name.ends_with("探头")));
    let mut observer = Recipe::new(66, 3, protocol::Source::Headless).unwrap();
    observer.params[0] = -0.6;
    observer.tick = 180;
    observer.measure().unwrap();
    assert!(observer.forecast(180, "接收间隔"));
    assert!(!observer.forecast(180, "首达时刻"));
    assert!(!observer.forecast(255, "频率比"));
    assert!(observer.csv().contains("prediction"));
    let e = crate::mentor::Evidence::selected(&observer, 1, 1, false).unwrap();
    assert!(
        e.samples
            .iter()
            .all(|v| !matches!(v.name.as_str(), "接收间隔" | "频率比"))
    );
    let mut decay = Recipe::new(82, 2, protocol::Source::Headless).unwrap();
    decay.measure().unwrap();
    assert!(!decay.csv().contains("首个寿命"));
    let mut old = decay.clone();
    old.samples[0].readings.insert(
        0,
        (
            "首个寿命".into(),
            -uniform(old.seed, 0).ln() * 1e-6,
            "s".into(),
        ),
    );
    assert_eq!(
        Recipe::restore(&serde_json::to_string(&old).unwrap()).unwrap(),
        decay
    );
    old.samples[0].readings[0].1 *= 2.;
    assert!(Recipe::restore(&serde_json::to_string(&old).unwrap()).is_err());
}
#[test]
fn return_to_calibrated_gate() {
    let p = &lookup(24).unwrap().0.params[0];
    assert_eq!(p.detent(p.detent(0.1, 1), -1), 0.1);
    assert_eq!(p.detent(0.112, 1), 0.112 + 0.05);
}
#[test]
fn clock_contract() {
    let field = Spec::new(
        vec![param("相位", "rad", 0., std::f64::consts::PI, 0., 0.1)],
        2.,
        "节点",
        "线性",
    );
    assert_eq!(field.time(600), 1.);
    assert!(!field.valid(&[f64::NAN]));
    let melt = Spec::new(vec![], 720., "潜热", "无损");
    assert_eq!(melt.time(1000), 600.);
    let trials = Spec::new(vec![], 16384., "联合", "成对").trials(4101);
    assert_eq!(trials.time(123), 123.);
    assert_eq!(uniform(4101, 123), uniform(trials.seed, 123));
}

#[cfg(test)]
#[test]
fn endpoint_contract() {
    let mut invalid = vec![];
    for (i, (id, _)) in CATALOG.iter().enumerate().skip(1) {
        let (s, _) = lookup(i).unwrap();
        let mut r = Recipe::new(i, 1, protocol::Source::Headless).unwrap();
        assert!(
            s.valid(&r.params) && s.duration > 0. && s.ticks() > 0,
            "{id}"
        );
        for (j, d) in s.params.iter().enumerate() {
            for val in [d.min, d.max] {
                r.params[j] = val;
                for tick in [0, s.ticks() / 2, s.ticks()] {
                    let ok =
                        std::panic::catch_unwind(|| r.frame(tick)).is_ok_and(|res| res.is_ok());
                    if !ok {
                        invalid.push((id, j, val, tick));
                    }
                }
            }
            r.params[j] = d.default;
        }
    }
    assert!(invalid.is_empty(), "{invalid:?}");
}
