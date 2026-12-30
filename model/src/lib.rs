//! MEC-01. Metres, seconds, radians and joules for a 1 kg bob.
//! The instrument reads the integrator. Neither the prediction nor the
//! independent AGM reference in the CLI enters the event stream.
pub mod course;
pub mod lab;
pub mod mentor;
mod record;
pub mod sensors;

use anyhow::{Result, bail, ensure};
use protocol::{Action, Command, Event, HZ, Params, Snapshot, Source, Track};
use std::f64::consts::TAU;

pub use record::{MAX_BYTES, read_samples};
pub const MAX_TICKS: u64 = HZ * 180;
const MAX_COMMANDS: usize = 2 * MAX_TICKS as usize + 8;

#[derive(Clone)]
pub struct Run {
    params: Params,
    parent: Option<record::Parent>,
    commands: Vec<Command>,
    history: Vec<Snapshot>,
    events: Vec<Event>,
    gate: bool,
    paused: bool,
    period: Option<f64>,
}

impl Run {
    pub fn new(id: u64, p: Params, source: Source) -> Result<Self> {
        ensure!(
            p.valid(),
            "L must be 0.25..1 m, g 0..9.81 m/s² and |angle| <= 60°"
        );
        let initial = Snapshot {
            run_id: id,
            revision: 1,
            theta: p.angle_rad,
            omega: 0.,
            energy_j: energy(p, p.angle_rad, 0.),
            ..Default::default()
        };
        Ok(Self {
            params: p,
            parent: None,
            commands: vec![Command {
                run_id: id,
                tick: 0,
                seq: 0,
                source,
                action: Action::Release(p),
                revision: 0,
            }],
            history: vec![initial],
            events: Vec::new(),
            gate: false,
            paused: false,
            period: None,
        })
    }

    /// Length and gravity can change only on a new release from rest.
    pub fn branch(&self, id: u64, p: Params, source: Source) -> Result<Self> {
        let base = self.history[0].run_id;
        ensure!(id != base, "a branch needs a new run ID");
        let mut run = Self::new(id, p, source)?;
        run.parent = Some(record::Parent {
            run_id: base,
            tick: 0,
            initial: self.params,
        });
        Ok(run)
    }

    pub fn apply(&mut self, action: Action) -> Result<()> {
        let now = self.current();
        ensure!(self.commands.len() < MAX_COMMANDS, "command limit");
        match action {
            Action::Gate if !self.gate => self.gate = true,
            Action::Pause if !self.paused => self.paused = true,
            Action::Resume if self.paused && now.tick < MAX_TICKS => self.paused = false,
            Action::Step if self.paused && now.tick < MAX_TICKS => (),
            _ => bail!("invalid {action:?} at tick {}", now.tick),
        }
        self.commands.push(Command {
            run_id: now.run_id,
            tick: now.tick,
            seq: self.commands.len() as u64,
            source: self.commands[0].source,
            action,
            revision: now.revision,
        });
        self.history.last_mut().unwrap().revision += 1;
        if action == Action::Step {
            self.step();
        }
        Ok(())
    }

    pub fn advance(&mut self, ticks: u64) {
        if !self.paused {
            for _ in 0..ticks.min(MAX_TICKS - self.current().tick) {
                self.step();
            }
        }
    }

    fn step(&mut self) {
        let prev = self.current();
        let mut next = integrate(self.params, prev, HZ);
        if self.gate
            && let Some(event) = crossing(prev, next, HZ)
        {
            self.events.push(event);
            next.count += 1;
            if self.period.is_none() && event.negative {
                self.period = period(&self.events);
            }
        }
        self.history.push(next);
        self.paused |= next.tick == MAX_TICKS;
    }

    fn current(&self) -> Snapshot {
        *self.history.last().unwrap()
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Scrubbing never rewrites samples. The graph and final result remain
    /// available while the cursor shows an earlier state and running count.
    pub fn track(&self, at: Option<u64>) -> Track<'_> {
        Track {
            params: self.params,
            now: self.history[at.unwrap_or(u64::MAX).min(self.current().tick) as usize],
            events: &self.events,
            history: &self.history,
            gate: self.gate,
            period: self.period,
            prediction: prediction(self.params).unwrap_or(f64::INFINITY),
        }
    }

    pub fn pair(&self, i: usize, j: usize) -> Result<f64> {
        ensure!(i != j, "select two distinct samples");
        let [Some(a), Some(b)] = [self.events.get(i), self.events.get(j)] else {
            bail!("unknown sample")
        };
        ensure!(
            a.negative == b.negative,
            "opposite directions include a half-cycle"
        );
        Ok((a.time_s - b.time_s).abs())
    }
}

/// Locate the last reversal in the visible prefix. Interpolation of angular
/// velocity between bracketing RK4 samples does not alter the samples.
pub fn turning_event(track: Track<'_>) -> Option<(f64, f64)> {
    let samples = track.history.get(..=track.now.tick as usize)?;
    let pair = samples
        .windows(2)
        .rev()
        .find(|w| w[0].omega * w[1].omega <= 0. && w[0].omega != 0.)?;
    let (a, b) = (pair[0], pair[1]);
    let u = a.omega / (a.omega - b.omega);
    let omega = a.omega + u * (b.omega - a.omega);
    Some((
        (a.tick as f64 + u) / HZ as f64,
        0.5 * (track.params.length_m * omega).powi(2),
    ))
}

pub fn prediction(p: Params) -> Option<f64> {
    let t = TAU * (p.length_m / p.gravity_m_s2).sqrt();
    t.is_finite().then_some(t)
}

fn period(events: &[Event]) -> Option<f64> {
    let mut times = events.iter().filter(|e| e.negative).map(|e| e.time_s);
    let t1 = times.next()?;
    Some((times.nth(9)? - t1) / 10.)
}

fn energy(p: Params, theta: f64, omega: f64) -> f64 {
    // 1 - cos(theta) in a form stable near the bottom.
    2. * p.gravity_m_s2 * p.length_m * (theta * 0.5).sin().powi(2)
        + 0.5 * (p.length_m * omega).powi(2)
}

fn integrate(p: Params, prev: Snapshot, hz: u64) -> Snapshot {
    let h = 1. / hz as f64;
    let (q, v) = (prev.theta, prev.omega);
    let acceleration = |theta: f64| -(p.gravity_m_s2 / p.length_m) * theta.sin();
    let a1 = acceleration(q);
    let v2 = v + h * a1 * 0.5;
    let a2 = acceleration(q + h * v * 0.5);
    let v3 = v + h * a2 * 0.5;
    let a3 = acceleration(q + h * v2 * 0.5);
    let v4 = v + h * a3;
    let a4 = acceleration(q + h * v3);
    let theta = q + h * (v + 2. * (v2 + v3) + v4) / 6.;
    let omega = v + h * (a1 + 2. * (a2 + a3) + a4) / 6.;
    Snapshot {
        tick: prev.tick + 1,
        theta,
        omega,
        energy_j: energy(p, theta, omega),
        ..prev
    }
}

// Unique signed crossing in (prev, next]. The shortest half-period in the
// parameter domain exceeds 0.50 s. Locate the root of the Hermite interpolant
// using the two angles and angular rates, never the display clock.
fn crossing(prev: Snapshot, next: Snapshot, hz: u64) -> Option<Event> {
    let negative = prev.theta > 0. && next.theta <= 0.;
    if !(negative || prev.theta < 0. && next.theta >= 0.) {
        return None;
    }
    let mut lo = 0.;
    let mut hi = 1.;
    if next.theta != 0. {
        for _ in 0..48 {
            let u = (lo + hi) * 0.5;
            let v = 1. - u;
            let theta = (1. + 2. * u) * v * v * prev.theta
                + (1. + 2. * v) * u * u * next.theta
                + u * v * (v * prev.omega - u * next.omega) / hz as f64;
            if (theta > 0.) == negative {
                lo = u;
            } else {
                hi = u;
            }
        }
    }
    Some(Event {
        run_id: prev.run_id,
        sample_id: prev.count as u64 + 1,
        tick: next.tick,
        time_s: (prev.tick as f64 + hi) / hz as f64,
        negative,
    })
}

/// SCI-07. Repeat a gate-from-release case at half the time step over
/// exactly the same interval. This probe never changes a live run's clock.
pub fn convergence(p: Params, ticks: u64) -> Result<(f64, f64)> {
    ensure!(ticks <= MAX_TICKS, "invalid comparison interval");
    let mut prev = Run::new(0, p, Source::Headless)?.current();
    let mut events = Vec::new();
    let initial = prev.energy_j;
    let mut drift: f64 = 0.;
    for _ in 0..(2 * ticks) {
        let mut next = integrate(p, prev, 2 * HZ);
        drift = drift.max((next.energy_j - initial).abs());
        if let Some(event) = crossing(prev, next, 2 * HZ) {
            events.push(event);
            next.count += 1;
        }
        prev = next;
    }
    Ok((
        period(&events).ok_or_else(|| anyhow::anyhow!("incomplete window"))?,
        drift,
    ))
}

#[cfg(test)]
mod tests;
