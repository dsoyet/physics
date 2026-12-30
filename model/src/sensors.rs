//! Local object calibration and muted-by-default sonification. Raw device
//! coordinates are consumed, never serialized with a simulation.
use crate::lab::{Point, Recipe};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calibration {
    pub revision: u64,
    pub origin: Point,
    pub x_mark: Point,
    pub y_mark: Point,
    pub baseline_m: f64,
    pub residual_limit_m: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub revision: u64,
    pub t_ns: u64,
    pub object: Option<Point>,
}
#[derive(Serialize, Debug)]
pub struct Local {
    pub elapsed_ns: u64,
    pub point_m: Option<Point>,
    pub speed_m_s: Option<f64>,
    pub quality: &'static str,
}
fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn length(a: Point) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: Point) -> Result<Point> {
    let n = length(a);
    ensure!(n > 1e-10 && n.is_finite(), "degenerate calibration");
    Ok(a.map(|v| v / n))
}
fn cross([x, y, z]: Point, [a, b, c]: Point) -> Point {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}
pub struct Tracker {
    cal: Calibration,
    axes: [Point; 3],
    pub scale: f64,
    pub residual_m: f64,
    start: Option<u64>,
    previous: Option<(u64, Option<Point>)>,
    stale: bool,
}
impl Tracker {
    /// Orthogonal, equal-length calibration arms. Second endpoint is an independent check.
    pub fn new(cal: Calibration) -> Result<Self> {
        ensure!(
            cal.baseline_m > 0.
                && cal.baseline_m <= 10.
                && cal.residual_limit_m.is_finite()
                && cal.residual_limit_m >= 0.
        );
        let dx = sub(cal.x_mark, cal.origin);
        let dy = sub(cal.y_mark, cal.origin);
        let x = unit(dx)?;
        let z = unit(cross(dx, dy))?;
        let y = cross(z, x);
        let scale = cal.baseline_m / length(dx);
        let residual_m = length(sub(dy.map(|v| v * scale), y.map(|v| v * cal.baseline_m)));
        ensure!(residual_m <= cal.residual_limit_m, "check calibration axes");
        Ok(Self {
            cal,
            axes: [x, y, z],
            scale,
            residual_m,
            start: None,
            previous: None,
            stale: false,
        })
    }
    pub fn sample(&mut self, o: Observation) -> Result<Local> {
        ensure!(
            self.previous.is_none_or(|(t, _)| o.t_ns > t),
            "non-monotonic tracker time"
        );
        self.stale |= o.revision != self.cal.revision;
        let p = if self.stale {
            None
        } else {
            o.object.map(|q| {
                self.axes
                    .map(|a| self.scale * dot(a, sub(q, self.cal.origin)))
            })
        };
        ensure!(p.is_none_or(|u| length(u) <= 10.), "outside the workbench");
        let speed = self
            .previous
            .and_then(|(t, v)| Some(length(sub(p?, v?)) * 1e9 / (o.t_ns - t) as f64));
        self.previous = Some((o.t_ns, p));
        let elapsed_ns = o.t_ns - *self.start.get_or_insert(o.t_ns);
        Ok(Local {
            elapsed_ns,
            point_m: p,
            speed_m_s: speed,
            quality: if self.stale {
                "recalibrate"
            } else if p.is_none() {
                "missing"
            } else {
                "tracked"
            },
        })
    }
}
/// Stereo output uses equal-power left/right positioning. Each incoming interval
/// is consumed once, even if muted. Never poll an output device for offline checks.
pub const SAMPLE_RATE: usize = 48000;
#[derive(Default)]
pub struct Monitor {
    cursor: Option<(u64, String, u64)>,
    phase: f64,
}
fn reading(r: &Recipe, t: u64, name: &str) -> Result<f64> {
    r.frame(t)?
        .readings
        .into_iter()
        .find(|v| v.0 == name)
        .map(|v| v.1)
        .ok_or_else(|| anyhow::anyhow!("missing {name}"))
}
impl Monitor {
    /// One 50 ms audio block. Use seek=true when jumping to any non-contiguous cursor.
    pub fn block(&mut self, r: &Recipe, enabled: bool, seek: bool) -> Result<Vec<[i16; 2]>> {
        let last = self
            .cursor
            .replace((r.run_id, r.experiment.clone(), r.tick));
        let mut pcm = vec![[0; 2]; SAMPLE_RATE / 20];
        let Some((id, experiment, t)) = last else {
            return Ok(pcm);
        };
        if !enabled || seek || id != r.run_id || experiment != r.experiment || r.tick <= t {
            self.phase = 0.;
            return Ok(pcm);
        }
        match r.experiment.as_str() {
            "QO-01" => {
                let before = r.frame(t)?;
                let after = r.frame(r.tick)?;
                let delta = |channel: &str| -> Result<f64> {
                    let val = |f: &crate::lab::Frame| {
                        f.readings
                            .iter()
                            .find(|a| a.0 == channel)
                            .map(|x| x.1)
                            .ok_or_else(|| anyhow::anyhow!("counts unavailable"))
                    };
                    Ok(val(&after)? - val(&before)?)
                };
                let both = delta("符合数")?;
                let left = delta("双光子左")? + both;
                let right = delta("双光子右")? + both;
                ensure!(left >= 0. && right >= 0.);
                for (n, pair) in pcm.iter_mut().enumerate() {
                    let time = n as f64 / SAMPLE_RATE as f64;
                    let pulse = 8500. * (-130. * time).exp() * (TAU * 950. * time).sin();
                    for (hits, pan) in [(left, -0.85), (right, 0.85)] {
                        let v = pulse * (1. - (-hits).exp());
                        for j in 0..2 {
                            pair[j] +=
                                (v * ((1. + pan * (2. * j as f64 - 1.)) * 0.5).sqrt()) as i16;
                        }
                    }
                }
            }
            "REL-03" => {
                let pitch = 440. * reading(r, r.tick, "频率比")?;
                ensure!((20.0..=18000.).contains(&pitch), "out of audio band");
                for sample in &mut pcm {
                    *sample = [(self.phase.sin() * 5000.) as i16; 2];
                    self.phase = (self.phase + TAU * pitch / SAMPLE_RATE as f64).rem_euclid(TAU);
                }
            }
            _ => anyhow::bail!("expected REL-03 or QO-01"),
        }
        Ok(pcm)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_gaps_and_reanchor() {
        let c = Calibration {
            revision: 7,
            origin: [0.; 3],
            x_mark: [0., 2., 0.],
            y_mark: [-2., 0., 0.],
            baseline_m: 1.,
            residual_limit_m: 0.001,
        };
        let mut tracker = Tracker::new(c).unwrap();
        let mut run = |i, revision, p| {
            tracker
                .sample(Observation {
                    revision,
                    t_ns: i * 1_000_000_000u64,
                    object: p,
                })
                .unwrap()
        };
        run(1u64, 7, Some([0.; 3]));
        let sample = run(2, 7, Some([0., 1., 0.]));
        assert_eq!(sample.point_m, Some([0.5, 0., 0.]));
        assert_eq!(sample.speed_m_s, Some(0.5));
        assert_eq!(run(3, 7, None).quality, "missing");
        assert!(run(4, 7, Some([0.; 3])).speed_m_s.is_none());
        assert_eq!(run(5, 8, None).quality, "recalibrate");
        assert!(run(6, 7, Some([0.; 3])).point_m.is_none());
    }
    #[test]
    fn mute_pause_seek() {
        let mut m = Monitor::default();
        let mut r = Recipe::new(56, 9, protocol::Source::Headless).unwrap();
        let silent = vec![[0i16; 2]; SAMPLE_RATE / 20];
        assert_eq!(m.block(&r, true, false).unwrap(), silent);
        r.tick = 30;
        assert_eq!(m.block(&r, false, false).unwrap(), silent);
        r.tick = 40;
        assert_eq!(m.block(&r, true, true).unwrap(), silent);
        assert_eq!(m.block(&r, true, false).unwrap(), silent);
        r.tick = 41;
        let original = r.clone();
        let a = m.block(&r, true, false).unwrap();
        assert_ne!(a, silent);
        assert!(a.iter().any(|x| x[0] != x[1]));
        assert_eq!(r, original);
        let mut r = Recipe::new(66, 9, protocol::Source::Headless).unwrap();
        m.block(&r, true, true).unwrap();
        r.tick = 100;
        let b = m.block(&r, true, false).unwrap();
        let cycles = b.windows(2).filter(|w| w[0][0] <= 0 && w[1][0] > 0).count() as f64;
        assert!((cycles - 22. * reading(&r, 100, "频率比").unwrap()).abs() <= 1.);
    }
}

