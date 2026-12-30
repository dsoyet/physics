//! Local development classroom. Only publicly reproducible experiments are
//! eligible. No imported assignments, private answers, recordings or seeds on
//! the wire. All peers use the Room arbiter and recheck the accepted journal.
use anyhow::{Context, Result, bail, ensure};
use model::{
    course::room::{Accepted, Action, Command, Projection, Room, connect, receive, send},
    lab::{CATALOG, Recipe},
};
use protocol::Source;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    hash::{BuildHasher, RandomState},
    io::{self, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Barrier, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

// A convenience code for trusted classroom networks. Transport is not encrypted.
fn nonce() -> u64 {
    RandomState::new().hash_one("physics-classroom")
}
fn load<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    ensure!(
        path.is_file() && path.metadata()?.len() <= 2_000_000,
        "记录大小异常"
    );
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    let data = serde_json::to_vec(value)?;
    ensure!(data.len() <= 2_000_000, "记录已满");
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", nonce()));
    let mut f = fs::File::create_new(&tmp)?;
    let result = (|| -> io::Result<()> {
        f.write_all(&data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.context("无法保存，原记录保留")
}

// The envelope pins commands to an exact public run and cursor. Neither a
// client-chosen seat number nor a local fork can grant write access.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    run: u64,
    tick: u64,
    cmd: Command,
}
impl Edit {
    fn at(frame: &Projection, action: Action) -> Self {
        Self {
            run: frame.run,
            tick: frame.tick,
            cmd: Command {
                revision: frame.revision,
                seq: frame.revision + 1,
                action,
            },
        }
    }
    fn apply(self, room: &mut Room, seat: usize) -> Result<Step> {
        let old = room.snapshot()?;
        ensure!(old.active == seat, "当前为读表席，请等待交接");
        ensure!(
            self.run == old.run
                && self.tick == old.tick
                && self.cmd.revision == old.revision
                && self.cmd.seq == old.revision + 1,
            "记录已更新，旧操作已舍弃"
        );
        let frame = room
            .submit(seat, self.cmd)
            .context("检查参数范围、推进时刻或对方是否已加入")?;
        Ok(Step {
            run: self.run,
            tick: self.tick,
            accepted: room.events.last().unwrap().clone(),
            next_run: frame.run,
            samples: frame.samples,
        })
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    run: u64,
    tick: u64,
    accepted: Accepted,
    next_run: u64,
    samples: Vec<(String, f64, String)>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    schema: u32,
    session: u64,
    experiment: String,
    model: String,
    origin: Source,
    steps: Vec<Step>,
}
impl Log {
    fn new(experiment: &str, origin: Source) -> Result<Self> {
        let mut log = Self {
            schema: 1,
            session: nonce(),
            experiment: experiment.to_owned(),
            model: String::new(),
            origin,
            steps: vec![],
        };
        log.model = log.initial()?.model;
        Ok(log)
    }
    fn initial(&self) -> Result<Recipe> {
        let i = CATALOG
            .iter()
            .position(|v| v.0 == self.experiment)
            .context("未注册实验")?;
        Recipe::new(i, 1, self.origin).context("缺少模型")
    }
    fn replay(&self) -> Result<Room> {
        let base = self.initial()?;
        ensure!(
            self.schema == 1 && self.steps.len() <= 512 && self.model == base.model,
            "不兼容的版本，只能 inspect 查阅"
        );
        let mut room = Room::new(base)?;
        room.join(1)?;
        for s in &self.steps {
            let edit = Edit {
                run: s.run,
                tick: s.tick,
                cmd: s.accepted.command,
            };
            let verified = edit.apply(&mut room, s.accepted.seat)?;
            ensure!(
                serde_json::to_vec(&verified)? == serde_json::to_vec(s)?,
                "交接或样本与模型不符"
            );
        }
        Ok(room)
    }
    fn extends(&self, old: &Self) -> Result<()> {
        ensure!(
            self.steps.len() >= old.steps.len(),
            "服务端回退，保留本地副本"
        );
        let mut prefix = self.clone();
        prefix.steps.truncate(old.steps.len());
        ensure!(
            serde_json::to_vec(&prefix)? == serde_json::to_vec(old)?,
            "会话或前缀冲突，原记录保留。请用新文件加入"
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Request {
    Join { seat: usize, code: String },
    Sync(u64),
    Change(Edit),
    Leave,
}
#[derive(Serialize, Deserialize)]
struct Update {
    log: Log,
    frame: Projection,
    rejected: Option<String>,
}
#[derive(Serialize, Deserialize)]
enum Reply {
    Update(Box<Update>),
    Same,
    Denied,
    Left,
}
struct Host {
    path: PathBuf,
    log: Log,
    room: Room,
    codes: [String; 2],
}
impl Host {
    fn answer(&mut self, seat: usize, request: Request) -> Result<Reply> {
        let mut rejected = None;
        match request {
            Request::Sync(revision) if self.room.revision == revision => return Ok(Reply::Same),
            Request::Sync(_) => {}
            Request::Leave => return Ok(Reply::Left),
            Request::Join { .. } => return Ok(Reply::Denied),
            Request::Change(edit) => match edit.apply(&mut self.room, seat) {
                Err(e) => rejected = Some(e.to_string()),
                Ok(entry) => {
                    self.log.steps.push(entry);
                    // Acknowledge only durable changes. A failed write cannot
                    // advance the in-memory authority or unlock the other seat.
                    if save(&self.path, &self.log).is_err() {
                        self.log.steps.pop();
                        let joined = self.room.joined;
                        self.room = self.log.replay()?;
                        self.room.joined = joined;
                        rejected = Some("服务端未能保存，操作已撤销".into());
                    }
                }
            },
        }
        Ok(Reply::Update(Box::new(Update {
            log: self.log.clone(),
            frame: self.room.snapshot()?,
            rejected,
        })))
    }
}
type Shared = Arc<Mutex<Host>>;
fn talk(mut socket: TcpStream, state: Shared, halt: Arc<AtomicBool>) -> Result<()> {
    let Request::Join { seat, code } = receive(&mut socket)? else {
        return send(&mut socket, &Reply::Denied);
    };
    let allowed = {
        let mut h = state.lock().unwrap();
        if seat < 2 && !h.room.joined[seat] && h.codes[seat] == code {
            h.room.join(seat)?;
            true
        } else {
            false
        }
    };
    if !allowed {
        return send(&mut socket, &Reply::Denied);
    }
    let result = (|| -> Result<()> {
        let mut request = Request::Sync(u64::MAX);
        while !halt.load(Ordering::Relaxed) {
            let reply = state.lock().unwrap().answer(seat, request)?;
            send(&mut socket, &reply)?;
            if matches!(reply, Reply::Left | Reply::Denied) {
                break;
            }
            request = receive(&mut socket)?;
        }
        Ok(())
    })();
    state.lock().unwrap().room.leave(seat)?;
    result
}
struct Server {
    port: u16,
    state: Shared,
    halt: Arc<AtomicBool>,
    worker: Option<JoinHandle<Result<()>>>,
}
impl Server {
    fn start(path: &Path, id: &str, origin: Source, ip: Ipv4Addr) -> Result<Self> {
        ensure!(
            ip == Ipv4Addr::LOCALHOST || ip.is_private(),
            "只接受回环或显式指定的私网 IPv4 地址"
        );
        let log: Log = if path.exists() {
            load(path)?
        } else {
            Log::new(id, origin)?
        };
        ensure!(
            log.experiment == id && log.origin == origin,
            "请使用匹配的实验与来源"
        );
        let mut room = log.replay()?;
        room.joined = [false; 2];
        let listener = TcpListener::bind((ip, 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        if !path.exists() {
            save(path, &log)?;
        }
        let h = Arc::new(Mutex::new(Host {
            path: path.into(),
            log,
            room,
            codes: std::array::from_fn(|_| format!("{:016x}", nonce())),
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let state = h.clone();
        let halt = stop.clone();
        let worker = thread::spawn(move || {
            let mut jobs: Vec<JoinHandle<()>> = vec![];
            while !stop.load(Ordering::Relaxed) {
                jobs.retain(|w| !w.is_finished());
                match listener.accept() {
                    Ok((s, _)) if jobs.len() < 8 => {
                        // Winsock accepts sockets in the listener's nonblocking mode.
                        s.set_nonblocking(false)?;
                        s.set_nodelay(true)?;
                        let (peer, done) = (h.clone(), stop.clone());
                        jobs.push(thread::spawn(move || {
                            let _ = talk(s, peer, done);
                        }));
                    }
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(e) => return Err(e.into()),
                }
            }
            for w in jobs {
                let _ = w.join();
            }
            Ok(())
        });
        Ok(Self {
            port,
            state,
            halt,
            worker: Some(worker),
        })
    }
    fn code(&self, seat: usize) -> String {
        self.state.lock().unwrap().codes[seat].clone()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.halt.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

type Note = (u64, u64, u64, String); // acknowledged revision, run, tick, private text
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    seat: usize,
    log: Log,
    notes: Vec<Note>,
    forks: Vec<(u64, u64)>,
}
struct Peer {
    socket: TcpStream,
    path: PathBuf,
    book: Book,
    frame: Projection,
}
impl Peer {
    fn join(addr: SocketAddr, seat: usize, code: String, path: &Path) -> Result<Self> {
        let mut socket = connect(addr)?;
        socket.set_nodelay(true)?;
        send(&mut socket, &Request::Join { seat, code })?;
        let Reply::Update(u) = receive(&mut socket)? else {
            bail!("未加入，请检查座位码或座位是否已被占用")
        };
        let book = if path.exists() {
            load(path)?
        } else {
            Book {
                seat,
                log: u.log.clone(),
                notes: vec![],
                forks: vec![],
            }
        };
        ensure!(book.seat == seat, "笔记属于另一座位，请选择其他文件");
        let mut p = Self {
            socket,
            path: path.into(),
            book,
            frame: u.frame.clone(),
        };
        p.accept(*u)?;
        Ok(p)
    }
    fn accept(&mut self, u: Update) -> Result<Option<String>> {
        u.frame.check()?;
        u.log.extends(&self.book.log)?;
        ensure!(
            u.log.replay()?.snapshot()? == u.frame,
            "事件或仪器复算不一致"
        );
        let mut next = self.book.clone();
        next.log = u.log;
        save(&self.path, &next)?;
        self.book = next;
        self.frame = u.frame;
        Ok(u.rejected)
    }
    fn exchange(&mut self, request: Request) -> Result<Option<String>> {
        send(&mut self.socket, &request)?;
        match receive(&mut self.socket)? {
            Reply::Same => Ok(None),
            Reply::Update(u) => self.accept(*u),
            _ => bail!("会话已结束"),
        }
    }
    fn change(&mut self, action: Action) -> Result<Option<String>> {
        self.exchange(Request::Change(Edit::at(&self.frame, action)))
    }
    fn sync(&mut self) -> Result<()> {
        self.exchange(Request::Sync(self.frame.revision))?;
        Ok(())
    }
    fn note(&mut self, text: &str) -> Result<()> {
        let mut next = self.book.clone();
        note(&mut next.notes, &self.frame, text)?;
        save(&self.path, &next)?;
        self.book = next;
        Ok(())
    }
    fn leave(mut self) -> Result<()> {
        send(&mut self.socket, &Request::Leave)?;
        ensure!(matches!(receive::<Reply>(&mut self.socket)?, Reply::Left));
        Ok(())
    }
}
fn note(notes: &mut Vec<Note>, frame: &Projection, text: &str) -> Result<()> {
    ensure!(
        notes.len() < 32 && !text.trim().is_empty() && text.chars().count() <= 256,
        "解释须为 1 至 256 字，最多 32 条"
    );
    notes.push((frame.revision, frame.run, frame.tick, text.trim().into()));
    Ok(())
}

// A standalone copy is a separate experiment. Never replay it into a room.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Solo {
    session: u64,
    seat: usize,
    revision: u64,
    initial: Recipe,
    steps: Vec<Step>,
    notes: Vec<Note>,
}
impl Solo {
    fn fork(client: &Path, path: &Path) -> Result<Self> {
        ensure!(!path.exists(), "请为离线副本选择新文件");
        let mut b: Book = load(client)?;
        ensure!(b.seat < 2);
        let mut room = b.log.replay()?;
        let revision = room.revision;
        let original = room.leave(b.seat)?;
        let id = nonce() | (1 << 63);
        let mut initial = original.branch(id, original.tick, 0, original.params[0])?;
        initial.tick = original.tick;
        let solo = Self {
            session: b.log.session,
            seat: b.seat,
            revision,
            initial,
            steps: vec![],
            notes: vec![],
        };
        save(path, &solo)?;
        b.forks.push((revision, id));
        save(client, &b)?;
        Ok(solo)
    }
    fn replay(&self) -> Result<Room> {
        let initial = Recipe::restore(&serde_json::to_string(&self.initial)?)?;
        let mut room = Room::new(initial)?;
        for step in &self.steps {
            let edit = Edit {
                run: step.run,
                tick: step.tick,
                cmd: step.accepted.command,
            };
            ensure!(
                serde_json::to_vec(&edit.apply(&mut room, 0)?)? == serde_json::to_vec(step)?,
                "副本复算失败"
            );
        }
        Ok(room)
    }
    fn change(&mut self, path: &Path, action: Action) -> Result<()> {
        let mut room = self.replay()?;
        let edit = Edit::at(&room.snapshot()?, action);
        self.steps.push(edit.apply(&mut room, 0)?);
        if let Err(e) = save(path, self) {
            self.steps.pop();
            return Err(e);
        }
        Ok(())
    }
}

// A host exposes only three public experiments. Nothing listens until host
// starts. Seat codes are typed after join, never in an argument or a file.
fn seat(i: usize) -> &'static str {
    if i == 0 { "A" } else { "B" }
}
fn show(p: &Projection) {
    println!(
        "{}　运行 {}　时刻 {}　修订 {}　操作席 {}　模拟数据",
        p.experiment,
        p.run,
        p.tick,
        p.revision,
        seat(p.active)
    );
    for (i, (name, v, unit)) in p.controls.iter().enumerate() {
        print!("  [{i}] {name} {v:.6} {unit}");
    }
    println!();
    for (name, v, unit) in &p.samples {
        print!("  {name} {v:.6} {unit}");
    }
    println!();
}
fn parse(line: &str) -> Result<Action> {
    let words = line.split_whitespace().collect::<Vec<_>>();
    match words.as_slice() {
        ["go", n] => Ok(Action::Advance(n.parse()?)),
        ["set", k, v] => {
            let v: f64 = v.parse()?;
            ensure!(v.is_finite(), "请输入有限数值");
            Ok(Action::Set(k.parse()?, v))
        }
        ["pass"] => Ok(Action::Pass),
        _ => bail!("请输入 go 目标时刻、set 参数编号 数值 或 pass"),
    }
}
fn help() {
    println!("go 目标时刻　set 参数编号 数值　note 本地解释　show 显示状态　quit 退出");
    println!("操作席输入 pass 可交接。参数变更从新运行的零时刻开始。解释只保存在自己的记录中。");
}
fn host(path: &Path, id: &str, ip: Ipv4Addr) -> Result<()> {
    let server = Server::start(path, id, Source::Manual, ip)?;
    println!("共享公开实验参数、仪器与操作顺序。仅供可信网络，明文传输。按回车结束共享。");
    println!("地址 {ip}:{}　实验 {id}", server.port);
    for i in 0..2 {
        println!("{} 席加入码 {}", seat(i), server.code(i));
    }
    io::stdout().flush()?;
    let mut quit = String::new();
    io::stdin().read_line(&mut quit)?;
    drop(server);
    Ok(())
}

fn join(addr: SocketAddr, i: usize, path: &Path) -> Result<()> {
    println!(
        "仅在可信网络加入。将同步参数、模拟仪器与操作顺序，使用明文传输。输入座位码，留空取消。"
    );
    let mut code = String::new();
    io::stdin().read_line(&mut code)?;
    if code.trim().is_empty() {
        return Ok(());
    }
    let mut peer = Peer::join(addr, i, code.trim().into(), path)?;
    help();
    show(&peer.frame);
    for (rev, run) in &peer.book.forks {
        println!("本地分歧保留在修订 {rev} 的独立运行 {run}，不会上传。");
    }
    // Poll from the single connection owner, even during a long explanation.
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        for line in io::stdin().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    loop {
        let before = peer.frame.revision;
        match rx.recv_timeout(Duration::from_millis(500)) {
            Err(mpsc::RecvTimeoutError::Timeout) => peer.sync()?,
            Err(mpsc::RecvTimeoutError::Disconnected) => return peer.leave(),
            Ok(line) => match line.trim() {
                "quit" => return peer.leave(),
                "show" => show(&peer.frame),
                line if line.starts_with("note ") => match peer.note(&line[5..]) {
                    Ok(()) => println!("已保存本地解释。"),
                    Err(e) => eprintln!("{e}"),
                },
                line => match parse(line) {
                    Err(e) => eprintln!("{e}"),
                    Ok(action) => {
                        if let Some(reason) = peer.change(action)? {
                            println!("未应用。{reason}");
                        }
                    }
                },
            },
        }
        if before != peer.frame.revision {
            show(&peer.frame);
        }
    }
}

fn solo(path: &Path, mut local: Solo) -> Result<()> {
    println!("离线独立副本。go 目标时刻　set 参数编号 数值　note 本地解释　quit 退出");
    show(&local.replay()?.snapshot()?);
    for line in io::stdin().lines() {
        let line = line?;
        let op = line.trim();
        if op == "quit" {
            break;
        }
        if let Some(text) = op.strip_prefix("note ") {
            let frame = local.replay()?.snapshot()?;
            note(&mut local.notes, &frame, text)?;
            save(path, &local)?;
            println!("已保存本地解释。");
        } else if let Err(e) = parse(op).and_then(|action| local.change(path, action)) {
            eprintln!("未应用。{e}");
        }
        show(&local.replay()?.snapshot()?);
    }
    Ok(())
}

fn inspect(path: &Path) -> Result<()> {
    // Read-only view, including past schemas that cannot be executed.
    let data: serde_json::Value = load(path)?;
    println!("{}", serde_json::to_string_pretty(&data)?);
    Ok(())
}
fn export(path: &Path, out: &Path) -> Result<()> {
    ensure!(!out.exists(), "请另选未使用的导出文件");
    let doc: serde_json::Value = load(path)?;
    let mut room = if doc.get("initial").is_some() {
        serde_json::from_value::<Solo>(doc)?.replay()?
    } else if doc.get("log").is_some() {
        serde_json::from_value::<Book>(doc)?.log.replay()?
    } else {
        serde_json::from_value::<Log>(doc)?.replay()?
    };
    let r = room.leave(0)?;
    Recipe::restore(&serde_json::to_string(&r)?)?;
    save(out, &r)
}
fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    match args.as_slice() {
        ["host", path, id] => host(path.as_ref(), id, Ipv4Addr::LOCALHOST),
        ["host", path, id, ip] => host(path.as_ref(), id, ip.parse()?),
        ["join", to, label, path] => {
            let i = match *label {
                "A" => 0,
                "B" => 1,
                _ => bail!("请选择 A 或 B"),
            };
            let addr = if to.contains(':') {
                to.parse()?
            } else {
                SocketAddr::from((Ipv4Addr::LOCALHOST, to.parse::<u16>()?))
            };
            join(addr, i, path.as_ref()).context(
                "会话已结束。保留最后确认的本地记录，使用相同文件重新加入或用 solo 创建副本。",
            )
        }
        ["solo", book, path] => solo(path.as_ref(), Solo::fork(book.as_ref(), path.as_ref())?),
        ["resume", path] => solo(path.as_ref(), load(path.as_ref())?),
        ["inspect", path] => inspect(path.as_ref()),
        ["export", path, out] => export(path.as_ref(), out.as_ref()),
        ["check", dir] => check(dir.as_ref()),
        _ => bail!(
            "host 房间文件 QO-01|OPT-01|QM-01 [私网IPv4]　join [IP:]端口 A|B 个人记录　solo 个人记录 新副本　resume 副本　inspect 文件　export 文件 新配方　check 新目录"
        ),
    }
}

// Fixed check uses two actual TCP clients on loopback. The server restart
// restores only the persisted journal. No credential is part of the report.
fn check(dir: &Path) -> Result<()> {
    use Action::{Advance, Pass, Set};
    let ip = Ipv4Addr::LOCALHOST;
    let id = "QO-01";
    fs::create_dir(dir).context("检查目录须为新目录")?;
    let path = dir.join("room.json");
    let seat_a = dir.join("a.json");
    let seat_b = dir.join("b.json");
    let fork = dir.join("offline.json");
    let server = Server::start(&path, id, Source::Headless, ip)?;
    let addr = SocketAddr::from((ip, server.port));
    ensure!(Peer::join(addr, 0, server.code(1), &seat_a).is_err() && !seat_a.exists());
    let mut a = Peer::join(addr, 0, server.code(0), &seat_a)?;
    ensure!(Peer::join(addr, 0, server.code(0), &seat_b).is_err() && !seat_b.exists());
    ensure!(a.change(Pass)?.is_some() && a.frame.revision == 0);
    let mut b = Peer::join(addr, 1, server.code(1), &seat_b)?;
    ensure!(b.change(Set(0, 80.))?.is_some() && b.frame.revision == 0);
    ensure!(a.change(Set(0, 301.))?.is_some() && a.frame.revision == 0);
    ensure!(a.change(Advance(64))?.is_none());
    b.sync()?;
    ensure!(a.frame == b.frame && a.frame.tick == 64);
    // Exactly indistinguishable at zero delay, so the middle cell is empty.
    ensure!(
        a.frame
            .samples
            .iter()
            .any(|(k, v, unit)| k == "符合数" && *v == 0. && unit == "1")
    );
    a.note("甲的观察　零点两路读表")?;
    b.note("乙的观察　先检验分母")?;
    let stale = Edit::at(&b.frame, Set(0, 70.));
    // Both edits refer to the pre-transfer revision. A's Pass must be
    // the single accepted edit irrespective of TCP ordering.
    let barrier = Barrier::new(2);
    let (m, n) = thread::scope(|s| {
        let x = s.spawn(|| {
            barrier.wait();
            a.change(Pass)
        });
        let y = s.spawn(|| {
            barrier.wait();
            b.exchange(Request::Change(stale))
        });
        (x.join().unwrap(), y.join().unwrap())
    });
    ensure!(m?.is_none() && n?.is_some());
    b.sync()?;
    ensure!(
        a.frame == b.frame && b.frame.revision == 2 && b.frame.active == 1 && b.frame.tick == 64
    );
    let transfer = b.book.log.steps.last().unwrap();
    ensure!(transfer.accepted.tick == 64 && transfer.accepted.seat == 0 && transfer.next_run == 1);
    ensure!(a.change(Set(0, 80.))?.is_some());
    ensure!(b.exchange(Request::Change(stale))?.is_some() && b.frame.revision == 2);
    let change = Edit::at(&b.frame, Set(0, 100.));
    ensure!(b.exchange(Request::Change(change))?.is_none());
    ensure!(b.change(Advance(512))?.is_none());
    a.sync()?;
    ensure!(a.frame == b.frame && b.frame.run == 2 && b.frame.tick == 512);
    let measured = a.frame.samples.clone();
    let rate = |label: &str| -> Result<f64> {
        Ok(measured
            .iter()
            .find(|v| v.0 == label)
            .context("仪器缺失")?
            .1)
    };
    let counts = [rate("双光子左")?, rate("符合数")?, rate("双光子右")?];
    ensure!(counts.iter().sum::<f64>() == 512. && counts[1] / 512. == rate("符合率")?);
    // No graceful leave from A. Create a separate local experiment while
    // B continues, then drop both sockets and restart the authority.
    drop(a);
    let mut local = Solo::fork(&seat_a, &fork)?;
    local.change(&fork, Advance(777))?;
    ensure!(b.change(Advance(1024))?.is_none());
    let confirmed = b.frame.clone();
    drop(b);
    drop(server);
    let old_fork = fs::read(&fork)?;
    let server = Server::start(&path, id, Source::Headless, ip)?;
    let addr = SocketAddr::from((ip, server.port));
    let mut a = Peer::join(addr, 0, server.code(0), &seat_a)?;
    let mut b = Peer::join(addr, 1, server.code(1), &seat_b)?;
    ensure!(
        a.frame == confirmed
            && b.frame == confirmed
            && confirmed.active == 1
            && confirmed.revision == 5
    );
    ensure!(b.exchange(Request::Change(change))?.is_some() && b.frame == confirmed);
    ensure!(a.book.notes.len() == 1 && b.book.notes.len() == 1 && a.book.notes != b.book.notes);
    ensure!(a.book.forks == [(4, local.initial.run_id)] && b.book.forks.is_empty());
    ensure!(fs::read(&fork)? == old_fork && load::<Solo>(&fork)?.replay()?.snapshot()?.tick == 777);
    ensure!(b.change(Pass)?.is_none());
    a.sync()?;
    ensure!(b.frame == a.frame && a.frame.active == 0 && a.frame.revision == 6);
    ensure!(b.change(Advance(1100))?.is_some());
    b.leave()?;
    a.leave()?;
    drop(server);
    let final_log: Log = load(&path)?;
    let sequence = final_log
        .steps
        .iter()
        .map(|s| (s.accepted.revision, s.accepted.seat, s.accepted.tick))
        .collect::<Vec<_>>();
    ensure!(
        sequence
            == [
                (1, 0, 64),
                (2, 0, 64),
                (3, 1, 0),
                (4, 1, 512),
                (5, 1, 1024),
                (6, 1, 1024)
            ]
    );
    let shared = fs::read_to_string(&path)?;
    ensure!(
        !["观察", "notes", "predictions", "seed", "code", "answer"]
            .iter()
            .any(|s| shared.contains(s))
    );
    ensure!(
        !fs::read_to_string(&seat_a)?.contains("乙的观察")
            && !fs::read_to_string(&seat_b)?.contains("甲的观察")
    );
    let mut independent = Solo::fork(&seat_b, &dir.join("after.json"))?;
    independent.change(&dir.join("after.json"), Advance(1400))?;
    ensure!(independent.replay()?.snapshot()?.tick == 1400 && fs::read_to_string(&path)? == shared);
    for (src, out) in [(&fork, "offline-run.json"), (&path, "class-run.json")] {
        export(src, &dir.join(out))?;
    }
    let mut wrong = final_log.clone();
    wrong.steps[3].samples[0].1 += 1.;
    ensure!(wrong.replay().is_err() && wrong.extends(&final_log).is_err());
    let mut rolled_back = final_log.clone();
    rolled_back.steps.pop();
    ensure!(rolled_back.extends(&final_log).is_err());
    let mut incompatible = final_log.clone();
    incompatible.schema += 1;
    ensure!(incompatible.replay().is_err());
    let report = serde_json::json!({
        "evidence":"loopback TCP, one host and two clients, public QO-01 simulation, no physical headset or second computer",
        "requirements":["EXT-23","EXT-24"],"sequence_revision_seat_tick":sequence,
        "model":final_log.model,"parallel_edits":2,"accepted_at_transfer":1,"rejected_replay":true,
        "sample":{"run":2,"delay_fs":100,"tick":512,"counts":counts,"fraction":rate("符合率")?},
        "reconnected":{"run":confirmed.run,"revision":confirmed.revision,"tick":confirmed.tick,"active":confirmed.active},
        "offline":{"from_revision":local.revision,"run":local.initial.run_id,"tick":777},
        "unshared_notes":2,"after_exit_tick":1400,"tampered_and_stale_rejected":true
    });
    save(&dir.join("report.json"), &report)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

