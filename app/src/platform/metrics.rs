//! On the optional example launch only, time completed projection submissions.
//! No frame copies, log streaming or file writes inside the timed window.
use super::{Phase, Window};
use log::{info, warn};
use protocol::Scene;
use std::{io::Write, path::PathBuf, time::Instant};
use xr::sys::{
    PerformanceMetricsCounterFlagsMETA as Flags, PerformanceMetricsCounterMETA as Counter,
    PerformanceMetricsCounterUnitMETA as Unit, PerformanceMetricsStateMETA as State,
};
use xr_runtime::{Frame, openxr as xr};

type Session = xr::Session<xr::Vulkan>;

pub(super) fn rate(s: &Session) -> f32 {
    if s.instance().exts().fb_display_refresh_rate.is_some() {
        s.get_display_refresh_rate().unwrap_or(0.)
    } else {
        0.
    }
}

#[derive(Default)]
struct Counters {
    cpu: Option<xr::Path>,
    gpu: Option<xr::Path>,
    dropped: Option<xr::Path>,
    stale: Option<xr::Path>,
}

impl Counters {
    fn enable(s: &Session) -> Option<Self> {
        let instance = s.instance();
        let ext = instance.exts().meta_performance_metrics.as_ref()?;
        let state = State {
            ty: State::TYPE,
            next: std::ptr::null(),
            enabled: true.into(),
        };
        let mut paths = [xr::Path::NULL; 128];
        let mut n = 0;
        // openxr 0.23 exposes raw META entry points only. The handles and
        // entry points come from the same live instance; no pointers escape.
        unsafe {
            if (ext.enumerate_performance_metrics_counter_paths)(
                instance.as_raw(),
                paths.len() as u32,
                &mut n,
                paths.as_mut_ptr(),
            ) != xr::sys::Result::SUCCESS
                || (ext.set_performance_metrics_state)(s.as_raw(), &state)
                    != xr::sys::Result::SUCCESS
            {
                return None;
            }
        }
        let mut result = Self::default();
        for &path in &paths[..n as usize] {
            let name = instance.path_to_string(path).ok()?;
            match name.as_str() {
                "/perfmetrics_meta/app/cpu_frametime" => result.cpu = Some(path),
                "/perfmetrics_meta/app/gpu_frametime" => result.gpu = Some(path),
                "/perfmetrics_meta/compositor/dropped_frame_count" => result.dropped = Some(path),
                "/perfmetrics_meta/compositor/stale_frame_count" => result.stale = Some(path),
                _ => continue,
            }
            info!("DEV03 counter {name}");
        }
        Some(result)
    }

    fn read(&self, s: &Session) -> Values {
        let read = |path: Option<xr::Path>| {
            let ext = s.instance().exts().meta_performance_metrics.as_ref()?;
            let path = path?;
            let mut c = Counter {
                ty: Counter::TYPE,
                next: std::ptr::null(),
                counter_flags: Flags::EMPTY,
                counter_unit: Unit::GENERIC,
                uint_value: 0,
                float_value: 0.,
            };
            // Only paths enumerated on this same live session are queried.
            let status =
                unsafe { (ext.query_performance_metrics_counter)(s.as_raw(), path, &mut c) };
            (status == xr::sys::Result::SUCCESS).then_some(c)
        };
        let ms = |c: Counter| {
            (c.counter_unit == Unit::MILLISECONDS
                && c.counter_flags.contains(Flags::FLOAT_VALUE_VALID))
            .then_some(c.float_value)
        };
        let count = |c: Counter| {
            c.counter_flags
                .contains(Flags::UINT_VALUE_VALID)
                .then_some(c.uint_value)
        };
        Values {
            cpu: read(self.cpu).and_then(ms),
            gpu: read(self.gpu).and_then(ms),
            dropped: read(self.dropped).and_then(count),
            stale: read(self.stale).and_then(count),
        }
    }
}

struct Values {
    cpu: Option<f32>,
    gpu: Option<f32>,
    dropped: Option<u32>,
    stale: Option<u32>,
}

#[derive(Clone, Copy, Default)]
struct Rendered {
    predicted_ns: i64,
    period_ns: i64,
    tick: u64,
    events: usize,
    refresh_revision: u64,
    active: bool,
}

struct Submission {
    ns: u64,
    frame: Rendered,
    values: Values,
}

pub(super) struct Measurement {
    path: PathBuf,
    window: Window,
    rows: Vec<Submission>,
    rate: f32,
    last: Rendered,
    counters: Option<Counters>,
}

impl Measurement {
    pub(super) fn new(path: PathBuf) -> Self {
        Self {
            path,
            window: Window::default(),
            rows: Vec::with_capacity(9000),
            rate: 0.,
            last: Rendered::default(),
            counters: None,
        }
    }

    pub(super) fn observe(&mut self, f: &Frame<'_>, sc: &Scene<'_>) {
        let demo = sc.board.and_then(|b| b.demo_tick);
        self.last = Rendered {
            predicted_ns: f.predicted_display_time.as_nanos(),
            period_ns: f.predicted_display_period.as_nanos(),
            tick: demo.map_or(sc.b.now.tick, |d| d.1),
            events: sc.b.events.len(),
            refresh_revision: f.refresh_revision,
            active: f.focused
                && !f.interrupted
                && (demo.is_some_and(|d| d.1 > self.last.tick)
                    || (sc.example
                        && !sc.ready
                        && !sc.paused
                        && sc.trail
                        && sc.b.gate
                        && sc.b.history.len() > 1
                        && sc.b.now.tick > self.last.tick)),
        };
    }

    pub(super) fn submitted(&mut self, now: Instant, s: &Session) -> bool {
        if self.counters.is_none() {
            self.counters = Some(Counters::enable(s).unwrap_or_default());
        }
        let frame = self.last;
        match self.window.tick(now, frame.active, frame.refresh_revision) {
            Phase::Warmup => return false,
            Phase::Record(elapsed) => {
                if self.rows.is_empty() {
                    self.rate = rate(s);
                    info!(
                        "DEV03 start hz={} tick={} events={} predicted_period_ns={}",
                        self.rate, frame.tick, frame.events, frame.period_ns
                    );
                }
                let values = self.counters.as_ref().unwrap().read(s);
                self.rows.push(Submission {
                    ns: elapsed.as_nanos() as u64,
                    frame,
                    values,
                });
                return false;
            }
            Phase::Finished if rate(s) == self.rate && self.rows.len() >= 2 => {
                let mut intervals: Vec<_> =
                    self.rows.windows(2).map(|p| p[1].ns - p[0].ns).collect();
                intervals.sort_unstable();
                let ms = |n: usize| intervals[(n * intervals.len()).div_ceil(100) - 1] as f64 / 1e6;
                info!(
                    "DEV03 result hz={} n={} p50_ms={:.5} p95_ms={:.5} p99_ms={:.5} max_ms={:.5} tick={} events={}",
                    self.rate,
                    self.rows.len(),
                    ms(50),
                    ms(95),
                    ms(99),
                    ms(100),
                    frame.tick,
                    frame.events
                );
            }
            _ => warn!(
                "DEV03 invalid focus, progress or rate change; n={}",
                self.rows.len()
            ),
        }
        if let Err(err) = self.write() {
            warn!("DEV03 export failed: {err}");
        }
        info!("DEV03 example finished, requesting exit");
        true
    }

    fn write(&self) -> std::io::Result<()> {
        fn cell<T: ToString>(v: Option<T>) -> String {
            v.map(|n| n.to_string()).unwrap_or_default()
        }
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut file = std::io::BufWriter::new(std::fs::File::create(&self.path)?);
        writeln!(
            file,
            "submit_ns,predicted_ns,period_ns,tick,events,cpu_ms,gpu_ms,dropped,stale"
        )?;
        for Submission {
            ns,
            frame,
            values: v,
        } in &self.rows
        {
            writeln!(
                file,
                "{ns},{},{},{},{},{},{},{},{}",
                frame.predicted_ns,
                frame.period_ns,
                frame.tick,
                frame.events,
                cell(v.cpu),
                cell(v.gpu),
                cell(v.dropped),
                cell(v.stale)
            )?;
        }
        file.flush()
    }
}
