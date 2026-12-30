//! A03 / A04. Drive the enhanced app's real input and mentor panels with
//! synthetic right-controller rays. The local peer is a fixed HTTP fixture.
//! Do not send anything unless this process owns the exact loopback target.
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Vec3};
use model::lab::Recipe;
use physics::{Lab, Output};
use protocol::{
    Hand, Input,
    Panel::{self, *},
    Target::{self, PanelAction as P},
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
const SHORT: Duration = Duration::from_secs(4);
const STALE: &str = "单摆延迟样例";
const FRESH: &str = "水位在整个时间窗都为零吗";

struct Peer(TcpListener);
impl Peer {
    fn listen() -> Result<Self> {
        let listener =
            TcpListener::bind(("127.0.0.1", 11434)).context("本机端口不可用，未发起任何请求")?;
        listener.set_nonblocking(true)?;
        ensure!(listener.local_addr()?.ip().is_loopback());
        Ok(Self(listener))
    }
    fn quiet(&self) -> Result<()> {
        ensure!(
            matches!(self.0.accept(),Err(e) if e.kind()==ErrorKind::WouldBlock),
            "意外的连接"
        );
        Ok(())
    }
    fn receive(&self, id: &str) -> Result<(TcpStream, Value)> {
        let t = Instant::now();
        let mut socket = loop {
            ensure!(t.elapsed() < SHORT, "请求超时");
            match self.0.accept() {
                Ok((s, addr)) => {
                    ensure!(addr.ip().is_loopback());
                    break s;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(1))
                }
                Err(e) => return Err(e.into()),
            }
        };
        socket.set_nonblocking(false)?;
        socket.set_read_timeout(Some(Duration::from_secs(2)))?;
        socket.set_write_timeout(Some(Duration::from_secs(2)))?;
        let mut data = Vec::new();
        while !data.ends_with(b"\r\n\r\n") {
            ensure!(data.len() <= 2048 && t.elapsed() < SHORT);
            let mut b = [0];
            socket.read_exact(&mut b)?;
            data.push(b[0]);
        }
        let head = std::str::from_utf8(&data)?;
        ensure!(head.starts_with("POST /api/generate HTTP/1.1"));
        let n: usize = head
            .lines()
            .find_map(|s| s.strip_prefix("Content-Length: "))
            .context("缺少长度")?
            .parse()?;
        ensure!(n <= 6000);
        data.resize(n, 0);
        socket.read_exact(&mut data)?;
        let wire: Value = serde_json::from_slice(&data)?;
        let prompt: Value = serde_json::from_str(wire["prompt"].as_str().context("问题")?)?;
        let e = &prompt["selected"];
        ensure!(e["experiment"] == id && !e["samples"].as_array().context("选区")?.is_empty());
        for field in ["seed", "run", "answer", "locked", "predictions", "teacher"] {
            ensure!(e.get(field).is_none());
        }
        Ok((socket, e.clone()))
    }
    fn reply(mut s: TcpStream, e: &Value, text: &str) -> Result<()> {
        let body=json!({"done":true,"response":json!({"action":"ask","sample":e["samples"][0]["id"],"text":text}).to_string()}).to_string();
        write!(
            s,
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
        Ok(())
    }
}
struct Desk {
    lab: Lab,
    now: i64,
    path: PathBuf,
}
impl Desk {
    fn frame(&mut self, h: Hand, ns: i64) -> Output<'_> {
        self.now += ns;
        self.lab.frame(Input {
            focused: true,
            head: Mat4::IDENTITY,
            time_ns: self.now,
            hands: [Hand::default(), h],
            ..Default::default()
        })
    }
    fn rest(&mut self) -> Output<'_> {
        self.frame(Hand::default(), 0)
    }
    fn words(&mut self) -> String {
        self.rest()
            .scene
            .board
            .unwrap()
            .tiles
            .iter()
            .filter(|t| t.action.is_none())
            .map(|t| t.text.as_str())
            .collect()
    }
    fn trigger(&mut self, target: Target) -> Result<()> {
        let out = self.rest();
        if let P(p) = target {
            ensure!(
                out.scene
                    .board
                    .is_some_and(|b| b.tiles.iter().any(|t| t.action == Some(p))),
                "missing {target:?}"
            );
        }
        let c = view::center(&out.scene, target);
        let h = Hand {
            aim: Some((out.bench.transform_point3(c + Vec3::Z), Vec3::NEG_Z)),
            ..Default::default()
        };
        self.frame(h, 0);
        self.frame(Hand { trigger: 1., ..h }, 0);
        self.frame(h, 0);
        Ok(())
    }
    fn key(&mut self, p: Panel) -> Result<()> {
        self.trigger(P(p))
    }
    fn duration(&mut self, mut ns: i64) {
        while ns > 0 {
            let dt = ns.min(100_000_000);
            self.frame(Hand::default(), dt);
            ns -= dt;
        }
    }
    fn wait(&mut self, msg: &str) -> Result<String> {
        let start = Instant::now();
        loop {
            let text = self.words();
            if text.contains(msg) || self.rest().scene.message.contains(msg) {
                return Ok(text);
            }
            ensure!(start.elapsed() < SHORT, "未见 {msg}，{text}");
            thread::sleep(Duration::from_millis(2));
        }
    }
    fn ask(&mut self, peer: &Peer, id: &str) -> Result<(TcpStream, Value)> {
        peer.quiet()?;
        self.key(Mentor(11))?;
        ensure!(self.words().contains("本机 Ollama"));
        peer.quiet()?;
        self.key(Mentor(11))?;
        ensure!(self.words().contains("本机推理中"));
        peer.receive(id)
    }
    fn open(&mut self, i: usize) -> Result<()> {
        for key in [Menu, Domain(i / 8), Open(i)] {
            self.key(key)?;
        }
        Ok(())
    }
    fn first(&mut self, peer: &Peer) -> Result<Value> {
        use Target::*;
        self.rest();
        self.key(Open(0))?;
        self.trigger(Ball)?;
        self.trigger(Gate)?;
        self.duration(2_000_000_000);
        self.trigger(Pause)?;
        ensure!(self.rest().scene.b.events.len() >= 2);
        self.trigger(Mark(0))?;
        self.trigger(Mark(1))?;
        self.key(Mentor(0))?;
        self.key(Mentor(2))?;
        let half = self.words();
        ensure!(half.contains("方向相反") && half.contains("同向"));
        let first_tick = self.rest().scene.b.events[0].tick;
        self.key(Mentor(4))?;
        let scene = self.rest().scene;
        ensure!(scene.reviewing && scene.b.now.tick == first_tick);
        let parent = scene.b.now.run_id;
        self.key(Mentor(0))?;
        self.key(Mentor(5))?;
        let preview = self.words();
        ensure!(preview.contains("预测周期翻倍") && preview.contains("2.452500"));
        self.key(Mentor(7))?;
        ensure!(self.words().contains("已取消"));
        let scene = self.rest().scene;
        ensure!(
            scene.a.is_none()
                && scene.b.now.run_id == parent
                && scene.b.params.gravity_m_s2 == 9.81
        );
        let (socket, e) = self.ask(peer, "MEC-01")?;
        ensure!(e["samples"][0]["negative"] == true && e["samples"][1]["negative"] == false);
        self.key(Mentor(0))?;
        self.open(8)?;
        self.key(Mentor(0))?;
        let before = self.words();
        ensure!(before.contains("WAV-01") && before.contains("证据不足"));
        let sent = Peer::reply(socket, &e, STALE).is_ok();
        for _ in 0..24 {
            self.duration(15_000_000);
            thread::sleep(Duration::from_millis(15));
            ensure!(
                self.words() == before && !self.words().contains(STALE),
                "陈旧答复影响新实验"
            );
        }
        self.key(Mentor(13))?;
        Ok(
            json!({"opposite":half,"jump_tick":first_tick,"declined":preview,"unchanged_parent":parent,"late_sent":sent,"closed_or_discarded":true,"next":before,"frames_checked":24}),
        )
    }
    fn delay(&mut self, peer: &Peer) -> Result<Value> {
        let (socket, e) = self.ask(peer, "WAV-01")?;
        let sample = &e["samples"][0];
        ensure!(sample["tick"] == 81 && sample["name"] == "瞬时合成" && sample["unit"] == "mm");
        let t = Instant::now();
        self.key(Mentor(0))?;
        self.key(Run)?;
        let mut times = Vec::new();
        for _ in 0..26 {
            let start = Instant::now();
            let scene = self.frame(Hand::default(), 14_000_000).scene;
            ensure!(
                scene
                    .board
                    .is_some_and(|b| b.wave.is_some() && !b.lines.is_empty())
            );
            times.push(start.elapsed().as_micros());
            thread::sleep(Duration::from_millis(14));
        }
        self.key(Run)?;
        self.key(Mentor(0))?;
        ensure!(self.words().contains("本机推理中"));
        let elapsed = t.elapsed().as_millis();
        Peer::reply(socket, &e, FRESH)?;
        let text = self.wait(FRESH)?;
        ensure!(text.contains("追问待验证") && text.contains("#s1.3"));
        self.key(Mentor(4))?;
        Ok(json!({"wire_sample":sample,"host_wait_ms":elapsed,"update_us":times,"reply":text}))
    }
    fn sample(&mut self) -> Result<()> {
        self.key(Sample)?;
        let msg = self.rest().scene.message;
        ensure!(msg.contains("已记录"), "{msg}");
        Ok(())
    }
    fn read_pair(&mut self, id: &str) -> Result<(Recipe, Recipe)> {
        self.key(Save)?;
        self.wait("已保存配方与模拟读数")?;
        let folder = self.path.join("runs");
        let index: Value = serde_json::from_slice(&fs::read(folder.join(format!("{id}.json")))?)?;
        ensure!(index[0] == "comparison@1");
        let get = |key: &Value| -> Result<Recipe> {
            ensure!(key[3] == 0);
            let file = format!("{id}-{}-{}-{}", key[0], key[1], key[2]);
            let r = Recipe::restore(&fs::read_to_string(folder.join(format!("{file}.json")))?)?;
            ensure!(r.csv() == fs::read_to_string(folder.join(format!("{file}.csv")))?);
            Ok(r)
        };
        let a = get(&index[2])?;
        let b = get(&index[1])?;
        ensure!(a.run_id != b.run_id && a.params[1..] == b.params[1..] && a.seed == b.seed);
        self.key(Load)?;
        self.wait("配方与样本核对完成")?;
        Ok((a, b))
    }
    fn select(&mut self, channel: &str) -> Result<()> {
        for _ in 0..6 {
            if self.rest().scene.board.unwrap().tiles.iter().any(|t| {
                t.action.is_none()
                    && t.text.starts_with("#s")
                    && t.text.contains(channel)
                    && t.text.contains("tick")
            }) {
                return Ok(());
            }
            self.key(Mentor(18))?;
        }
        anyhow::bail!("missing channel {channel}")
    }
    fn compare(&mut self, field: &str, channel: &str) -> Result<String> {
        self.key(Mentor(0))?;
        self.select(channel)?;
        self.key(Mentor(17))?;
        let mut text = self.words();
        if !text.contains(field) {
            self.key(Mentor(12))?;
            text += &self.words();
        }
        ensure!(
            text.contains("A #")
                && text.contains("B #")
                && text.contains(field)
                && !text.contains(STALE),
            "{text}"
        );
        self.key(Mentor(4))?;
        Ok(text)
    }
    fn water(&mut self, peer: &Peer) -> Result<Value> {
        // Clock 1200/8 s. Of the first 125 steps, tick 81 minimises
        // |cos(2π (hypot(.12,.30)/.12 − 3.6 t))|. It is not a node.
        self.key(Run)?;
        self.duration(675_000_000);
        self.key(Run)?;
        self.sample()?;
        self.key(Mentor(0))?;
        self.select("瞬时合成")?;
        self.key(Mentor(2))?;
        let note = self.words();
        ensure!(
            note.contains("瞬时合成") && note.contains("单帧过零") && note.contains("两周期振幅"),
            "{note}"
        );
        let wait = self.delay(peer)?;
        self.key(Compare)?;
        for _ in 0..12 {
            self.key(Change(1))?;
        }
        self.key(Run)?;
        self.duration(675_000_000);
        self.key(Run)?;
        self.sample()?;
        let (a, b) = self.read_pair("WAV-01")?;
        ensure!(
            a.tick > 81 && b.tick == 81 && a.samples.len() == 1 && b.samples.len() == 1,
            "clock {},{}",
            a.tick,
            b.tick
        );
        let ra = &a.samples[0];
        let rb = &b.samples[0];
        ensure!(
            ra.tick == 81
                && rb.tick == 81
                && a.params[0] == 0.
                && (b.params[0] - std::f64::consts::PI).abs() < 1e-12
        );
        let y = ra.readings[3].1;
        let amp = ra.readings[0].1;
        let control = rb.readings[0].1;
        ensure!(
            y.abs() / amp < 0.01
                && (amp / ra.readings[1].1 - 2.).abs() <= 0.01
                && control / ra.readings[1].1 < 0.01
        );
        let contrast = self.compare("相位", "两周期振幅")?;
        Ok(
            json!({"id":"WAV-01","hint":note,"delayed":wait,"runs":[a.run_id,b.run_id],"ticks":[a.tick,b.tick],"sample_tick":ra.tick,
       "instant_mm":y,"amplitudes_mm":[amp,control],"compare_after_reload":contrast}),
        )
    }
    fn photons(&mut self) -> Result<Value> {
        self.open(48)?;
        self.key(Advance)?;
        self.sample()?;
        self.key(Mentor(0))?;
        self.select("末次像素")?;
        self.key(Mentor(2))?;
        let note = self.words();
        ensure!(
            note.contains("末次像素") && note.contains("无法判过缝") && note.contains("再统计"),
            "{note}"
        );
        self.key(Mentor(13))?;
        self.key(Run)?;
        self.duration(10_000_000_000);
        self.sample()?;
        self.key(Compare)?;
        for _ in 0..6 {
            self.key(Change(1))?;
        }
        self.key(Run)?;
        self.duration(10_000_000_000);
        self.sample()?;
        let (a, b) = self.read_pair("QM-01")?;
        ensure!(
            a.tick == 16384 && b.tick == a.tick && a.samples.len() == 2 && b.samples.len() == 1
        );
        ensure!(
            a.samples[0].tick == 1
                && a.params[0] == 0.
                && (b.params[0] - std::f64::consts::FRAC_PI_2).abs() < 1e-12
        );
        let x = a.samples[1].readings[3].1;
        let y = b.samples[0].readings[3].1;
        ensure!(
            a.samples[1].readings[3].0 == "像素次数" && b.samples[0].readings[3].0 == "像素次数"
        );
        let contrast = self.compare("标记角", "像素次数")?;
        Ok(
            json!({"id":"QM-01","hint":note,"runs":[a.run_id,b.run_id],"first_pixel":a.samples[0].readings.last().unwrap().1,
        "pixel_counts":[x,y],"trials":a.tick,"seed":a.seed,"compare_after_reload":contrast}),
        )
    }
}
fn main() -> Result<()> {
    ensure!(
        cfg!(feature = "enhanced") && !cfg!(feature = "scripted"),
        "仅增强开发端"
    );
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dist/fork-lag/session"));
    let peer = Peer::listen()?;
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::create_dir(&path)?;
    let mut desk = Desk {
        lab: Lab::new(path.clone(), false),
        path: path.clone(),
        now: 100_000_000,
    };
    let stale = desk.first(&peer)?;
    let water = desk.water(&peer)?;
    let qm = desk.photons()?;
    peer.quiet()?;
    let report = json!({"scope":"host, synthetic right-hand trigger input, enhanced app Lab::frame, local fixture only, no real model, headset, renderer or external service",
     "stale":stale,"water":water,"quantum":qm});
    fs::write(
        path.join("report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("已核实主机输入、回环迟到处理、等待时操作及水波与单粒子复演。");
    Ok(())
}
