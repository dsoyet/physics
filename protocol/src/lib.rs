use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

pub const HZ: u64 = 240;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Params {
    pub length_m: f64,
    pub gravity_m_s2: f64,
    pub angle_rad: f64,
}
impl Default for Params {
    fn default() -> Self {
        Self {
            length_m: 0.25,
            gravity_m_s2: 9.81,
            angle_rad: 5f64.to_radians(),
        }
    }
}
impl Params {
    pub fn valid(self) -> bool {
        (0.25..=1.).contains(&self.length_m)
            && (0.0..=9.81).contains(&self.gravity_m_s2)
            && self.angle_rad.abs() <= std::f64::consts::FRAC_PI_3
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Release(Params),
    Gate,
    Pause,
    Resume,
    Step,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Source {
    Manual,
    Example,
    Script,
    Headless,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Command {
    pub run_id: u64,
    pub tick: u64,
    pub seq: u64,
    pub source: Source,
    pub action: Action,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub run_id: u64,
    pub sample_id: u64,
    pub tick: u64,
    pub time_s: f64,
    pub negative: bool,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub run_id: u64,
    pub tick: u64,
    pub revision: u64,
    pub theta: f64,
    pub omega: f64,
    pub energy_j: f64,
    pub count: usize,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Hand {
    pub aim: Option<(Vec3, Vec3)>, // origin and unit direction
    pub grip: Option<Vec3>,
    pub trigger: f32,
    pub squeeze: f32,
    pub primary: bool,
    pub secondary: bool,
    pub stick: [f32; 2],
    pub click: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub hands: [Hand; 2],
    pub focused: bool,
    pub interrupted: bool,
    pub recenter: bool,
    pub head: Mat4, // yaw only, local space at eye midpoint
    pub time_ns: i64,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Ball,
    Length,
    Gate,
    Pause,
    Step,
    Slow,
    Reset,
    Keep,
    Trail,
    Theory,
    Export,
    Restore,
    Example,
    Exit,
    Gravity,
    Guess(u8),
    Seek(f64),
    Mark(usize),
    Recenter,
    Delete,
}
#[derive(Clone, Copy, Debug)]
pub struct Track<'a> {
    pub params: Params,
    pub now: Snapshot,
    pub events: &'a [Event],
    pub history: &'a [Snapshot], // index = tick, includes zero
    pub period: Option<f64>,
    pub prediction: f64,
    pub gate: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub b: Track<'a>,
    pub a: Option<Track<'a>>,
    pub ready: bool,
    pub paused: bool,
    pub reviewing: bool,
    pub slow: bool,
    pub example: bool,
    pub trail: bool,
    pub theory: bool,
    pub guess: Option<u8>,
    pub selected: [Option<usize>; 2],
    pub message: &'a str,
    pub hover: Option<Target>,
    pub held: Option<Target>,
    pub ray: Option<(Vec3, Vec3)>, // origin and endpoint in bench space
    pub scale: f32,
    pub left: bool,
}
#[cfg(test)]
#[test]
fn fixture() {
    let p = Params::default();
    let c = Command {
        run_id: 1,
        tick: 0,
        seq: 0,
        source: Source::Manual,
        action: Action::Release(p),
        revision: 0,
    };
    assert!(p.valid() && !Params { length_m: -1., ..p }.valid());
    let s = Snapshot {
        run_id: c.run_id,
        theta: p.angle_rad,
        ..Default::default()
    };
    assert_eq!(s.omega, 0.);
    let e = Event {
        run_id: 1,
        sample_id: 1,
        tick: 61,
        time_s: 0.2509,
        negative: true,
    };
    assert_eq!(e.run_id, s.run_id);
}
