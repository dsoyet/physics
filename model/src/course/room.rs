//! Explicit local classroom. Owner credentials are process-local. Projection
//! consumers have no command route. No external listener in the offline app.
use super::*;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    time::Duration,
};
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub experiment: String,
    pub run: u64,
    pub tick: u64,
    pub revision: u64,
    pub active: usize,
    pub controls: Vec<(String, f64, String)>,
    pub samples: Vec<(String, f64, String)>,
    pub points: Vec<([f64; 3], f64, u32)>,
    pub lines: Vec<([f64; 3], [f64; 3], u32)>,
}
impl Projection {
    fn allowed(id: &str) -> Result<(usize, &'static [&'static str])> {
        Ok(match id {
            "QO-01" => (3, &["双光子左", "符合数", "双光子右", "符合率"]),
            "OPT-01" => (4, &["点强", "像素均强", "像素左界", "像素右界"]),
            "QM-01" => (3, &["有效制备", "像素次数", "左界", "右界"]),
            _ => anyhow::bail!("no public projection for this experiment"),
        })
    }
    pub fn check(&self) -> Result<()> {
        let (count, allowed) = Self::allowed(&self.experiment)?;
        let (s, _) = crate::lab::CATALOG
            .iter()
            .position(|(id, _)| *id == self.experiment)
            .and_then(lookup)
            .context("unregistered")?;
        ensure!(self.active < 2 && self.tick <= s.ticks() && self.controls.len() == count);
        for ((label, v, unit), param) in self.controls.iter().zip(s.params.iter()) {
            ensure!(
                label == param.name && unit == param.unit && (param.min..=param.max).contains(v)
            );
        }
        ensure!(self.samples.len() <= allowed.len());
        for (i, (label, v, unit)) in self.samples.iter().enumerate() {
            ensure!(
                allowed.contains(&label.as_str())
                    && v.is_finite()
                    && !self.samples[..i].iter().any(|s| s.0 == *label)
            );
            let expected = if label.ends_with("界") { "mm" } else { "1" };
            ensure!(unit == expected);
        }
        let valid = |v: &f64| v.is_finite() && v.abs() <= 1000.;
        ensure!(self.lines.len() <= 2000 && self.points.len() <= 500);
        ensure!(
            self.lines
                .iter()
                .all(|(a, b, _)| a.iter().chain(b).all(valid))
        );
        ensure!(
            self.points
                .iter()
                .all(|(a, r, _)| a.iter().all(valid) && valid(r) && *r > 0.)
        );
        Ok(())
    }
    pub fn preview(r: &Recipe, revision: u64, active: usize) -> Result<Self> {
        let (count, allowed) = Self::allowed(&r.experiment)?;
        let base = Recipe::new(r.index()?, r.run_id, r.source).context("unknown model")?;
        ensure!(
            r.schema == base.schema
                && r.model == base.model
                && r.rng == base.rng
                && r.units == base.units
                && r.clock == base.clock
        );
        let f = r.frame(r.tick)?;
        let (s, _) = lookup(r.index()?).context("unknown experiment")?;
        // Restrict broadcast to classroom workbenches with explicit public instrument fields.
        let controls = (0..count)
            .map(|i| {
                (
                    s.params[i].name.to_owned(),
                    r.params[i],
                    s.params[i].unit.to_owned(),
                )
            })
            .collect();
        let samples = f
            .readings
            .into_iter()
            .filter(|a| allowed.contains(&a.0))
            .map(|(k, v, u)| (k.into(), v, u.into()))
            .collect();
        let frame = Self {
            experiment: r.experiment.clone(),
            run: r.run_id,
            tick: r.tick,
            revision,
            active,
            controls,
            samples,
            points: f.balls,
            lines: f.lines,
        };
        frame.check()?;
        Ok(frame)
    }
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub enum Action {
    Advance(u64),
    Set(usize, f64),
    Pass,
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub struct Command {
    pub revision: u64,
    pub seq: u64,
    pub action: Action,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Accepted {
    pub seat: usize,
    pub revision: u64,
    pub tick: u64,
    pub command: Command,
}
pub struct Room {
    run: Recipe,
    pub active: usize,
    pub revision: u64,
    pub joined: [bool; 2],
    seq: [u64; 2],
    pub events: Vec<Accepted>,
    pub notes: [Vec<String>; 2],
}
impl Room {
    pub fn new(run: Recipe) -> Result<Self> {
        Projection::preview(&run, 0, 0)?;
        Ok(Self {
            run,
            active: 0,
            revision: 0,
            joined: [true, false],
            seq: [0, 0],
            events: vec![],
            notes: Default::default(),
        })
    }
    pub fn join(&mut self, seat: usize) -> Result<Projection> {
        ensure!(seat < 2);
        self.joined[seat] = true;
        self.snapshot()
    }
    pub fn snapshot(&self) -> Result<Projection> {
        Projection::preview(&self.run, self.revision, self.active)
    }
    pub fn note(&mut self, seat: usize, text: String) -> Result<()> {
        ensure!(
            seat < 2
                && self.joined[seat]
                && self.notes[seat].len() < 32
                && text.chars().count() <= 256
        );
        self.notes[seat].push(text);
        Ok(())
    }
    pub fn leave(&mut self, seat: usize) -> Result<Recipe> {
        ensure!(seat < 2 && self.joined[seat]);
        self.joined[seat] = false;
        Ok(self.run.clone())
    }
    pub fn submit(&mut self, seat: usize, cmd: Command) -> Result<Projection> {
        ensure!(
            seat < 2 && self.joined[seat] && self.active == seat,
            "read only"
        );
        ensure!(
            self.revision == cmd.revision && cmd.seq > self.seq[seat] && self.events.len() < 512,
            "stale command"
        );
        let mut next = self.run.clone();
        let mut owner = seat;
        match cmd.action {
            Action::Advance(n) => {
                ensure!(n > next.tick && n <= next.clock.1);
                next.tick = n;
                next.measure()?;
            }
            Action::Set(j, v) => {
                let open = self.snapshot()?.controls;
                ensure!(j < open.len());
                next = next.branch(
                    next.run_id.checked_add(1).context("run id exhausted")?,
                    next.tick,
                    j,
                    v,
                )?;
            }
            Action::Pass => {
                ensure!(self.joined[1 - seat]);
                owner = 1 - seat;
            }
        }
        let projection = Projection::preview(&next, self.revision + 1, owner)?;
        self.revision += 1;
        self.seq[seat] = cmd.seq;
        self.active = owner;
        self.run = next;
        self.events.push(Accepted {
            seat,
            revision: self.revision,
            tick: self.run.tick,
            command: cmd,
        });
        Ok(projection)
    }
}
fn prepare(stream: &TcpStream) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    Ok(())
}
pub fn send<T: Serialize>(stream: &mut TcpStream, value: &T) -> Result<()> {
    prepare(stream)?;
    let bytes = serde_json::to_vec(value)?;
    ensure!(bytes.len() < 1_000_000);
    stream.write_all(&(bytes.len() as u32).to_be_bytes())?;
    stream.write_all(&bytes)?;
    Ok(())
}
pub fn receive<T: serde::de::DeserializeOwned>(stream: &mut TcpStream) -> Result<T> {
    prepare(stream)?;
    let mut size = [0; 4];
    stream.read_exact(&mut size)?;
    let n = u32::from_be_bytes(size);
    ensure!(n < 1_000_000);
    let mut bytes = vec![0; n as usize];
    stream.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}
pub fn connect(addr: SocketAddr) -> Result<TcpStream> {
    ensure!(
        addr.ip().is_loopback() || matches!(addr.ip(),std::net::IpAddr::V4(ip) if ip.is_private())
    );
    Ok(TcpStream::connect_timeout(&addr, Duration::from_secs(3))?)
}
/// Bounded one-frame transfer, send only after local preview and consent.
pub fn broadcast(listener: &TcpListener, frame: &Projection) -> Result<()> {
    frame.check()?;
    listener.set_nonblocking(true)?;
    for _ in 0..200 {
        match listener.accept() {
            Ok((mut stream, _)) => return send(&mut stream, frame),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("receiver timeout")
}
#[test]
fn handover_and_rejoin() -> Result<()> {
    let mut r = Recipe::new(56, 1, protocol::Source::Headless).unwrap();
    r.predictions.push((0, 1));
    let mut room = Room::new(r)?;
    room.join(1)?;
    room.note(0, "private A".into())?;
    room.note(1, "private B".into())?;
    let mut cmd = Command {
        revision: 0,
        seq: 1,
        action: Action::Advance(64),
    };
    assert!(room.submit(1, cmd).is_err());
    room.submit(0, cmd)?;
    cmd = Command {
        revision: 1,
        seq: 2,
        action: Action::Pass,
    };
    room.submit(0, cmd)?;
    assert!(room.submit(1, cmd).is_err());
    let mut local = room.leave(0)?;
    local.tick = 99;
    cmd = Command {
        revision: 2,
        seq: 3,
        action: Action::Advance(80),
    };
    assert!(room.submit(0, cmd).is_err());
    let expected = room.submit(1, cmd)?;
    let mut bad = expected.clone();
    bad.samples.push(("answer".into(), 1., "1".into()));
    assert!(bad.check().is_err());
    let mut bad = local.clone();
    bad.schema = 99;
    assert!(Room::new(bad).is_err());
    assert_eq!(room.join(0)?, expected);
    assert_eq!(local.tick, 99);
    assert!(room.submit(1, cmd).is_err());
    assert_eq!(room.events.len(), 3);
    let raw = serde_json::to_string(&expected)?;
    for k in ["private", "predictions", "seed", "answer", "隐藏失配"] {
        assert!(!raw.contains(k));
    }
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    let sent = expected.clone();
    let worker = std::thread::spawn(move || broadcast(&listener, &sent));
    let mut socket = connect(addr)?;
    let actual: Projection = receive(&mut socket)?;
    worker.join().unwrap()?;
    assert_eq!(actual, expected);
    Ok(())
}
