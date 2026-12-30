//! One explicitly authorized request to a local Ollama service. No redirects,
//! credentials, tools, discovery, remote addresses or automatic retries.
use super::*;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub struct Job {
    cancel: Arc<AtomicBool>,
    receiver: mpsc::Receiver<Result<String>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}
impl Job {
    pub fn start(
        e: &Evidence,
        question: &str,
        model: &str,
        port: u16,
        authorized: bool,
    ) -> Result<Self> {
        ensure!(authorized && !e.locked, "未授权");
        ensure!(
            !model.is_empty()
                && model.len() <= 80
                && model
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".:_-/".contains(&c))
                && !model.contains("cloud"),
            "本地模型名无效"
        );
        ensure!(port != 0 && (1..=512).contains(&question.len()));
        let prompt = serde_json::json!({"question":question,"selected":e});
        let body = serde_json::to_vec(&serde_json::json!({
          "model":model,"stream":false,"format":"json",
          "options":{"num_predict":180,"temperature":0,"num_ctx":2048},
          "system":"根据模拟实验的选区提出下一步。仅返回 JSON，action 为 ask，text 是简短中文追问，sample 是一个所引样本 id；无样本则为空串并请求补充测量。不能执行命令。",
          "prompt":prompt.to_string()
        }))?;
        ensure!(body.len() <= 6000);
        let (tx, receiver) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let evidence = e.clone();
        std::thread::Builder::new()
            .name("physics-local".into())
            .spawn(move || {
                let answer = post(port, &body, &flag).and_then(|s| decode(&evidence, &s));
                let _ = tx.send(answer);
            })?;
        Ok(Self { cancel, receiver })
    }
    pub fn poll(&self) -> Option<Result<String>> {
        match self.receiver.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err(anyhow::anyhow!("推理线程已终止"))),
        }
    }
}

fn post(port: u16, body: &[u8], cancel: &AtomicBool) -> Result<String> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let started = Instant::now();
    let mut sock = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    sock.set_read_timeout(Some(Duration::from_millis(300)))?;
    sock.set_write_timeout(Some(Duration::from_secs(2)))?;
    ensure!(!cancel.load(Ordering::Acquire), "已撤销");
    write!(
        sock,
        "POST /api/generate HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )?;
    ensure!(!cancel.load(Ordering::Acquire), "已撤销");
    sock.write_all(body)?;
    let mut data = Vec::new();
    let mut buf = [0; 2048];
    loop {
        ensure!(!cancel.load(Ordering::Acquire), "已撤销");
        ensure!(started.elapsed() < Duration::from_secs(20), "推理超时");
        match sock.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                ensure!(n + data.len() <= 128 * 1024, "响应过大");
                data.extend_from_slice(&buf[..n]);
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e.into()),
        }
    }
    let pos = data
        .windows(4)
        .position(|x| x == b"\r\n\r\n")
        .ok_or_else(|| anyhow::anyhow!("响应不完整"))?;
    let head = std::str::from_utf8(&data[..pos])?;
    ensure!(
        head.lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            == Some("200"),
        "本机服务不可用"
    );
    let mut raw = &data[pos + 4..];
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut payload = vec![];
        loop {
            let i = raw
                .windows(2)
                .position(|x| x == b"\r\n")
                .ok_or_else(|| anyhow::anyhow!("分块不完整"))?;
            let n = usize::from_str_radix(std::str::from_utf8(&raw[..i])?, 16)?;
            raw = &raw[i + 2..];
            ensure!(raw.len() >= 2 && n <= raw.len() - 2 && &raw[n..n + 2] == b"\r\n");
            if n == 0 {
                break;
            }
            payload.extend_from_slice(&raw[..n]);
            raw = &raw[n + 2..];
        }
        return Ok(String::from_utf8(payload)?);
    }
    Ok(std::str::from_utf8(raw)?.to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    action: String,
    text: String,
    sample: String,
}

pub(super) fn decode(e: &Evidence, raw: &str) -> Result<String> {
    let json: serde_json::Value = serde_json::from_str(raw)?;
    ensure!(json["done"] == true);
    let msg: Reply = serde_json::from_str(
        json["response"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("无回答"))?,
    )?;
    ensure!(
        msg.action == "ask"
            && !msg.text.trim().is_empty()
            && msg.text.chars().count() <= 160
            && !msg.text.chars().any(char::is_control)
    );
    if e.samples.is_empty() {
        ensure!(msg.sample.is_empty());
        return Ok(format!("证据不足，模型追问待验证。{}", msg.text));
    }
    let r = e
        .samples
        .iter()
        .find(|r| r.id == msg.sample)
        .ok_or_else(|| anyhow::anyhow!("引用不可用"))?;
    Ok(format!(
        "模型追问待验证。#{} {} {:.5} {}。{}",
        r.id, r.name, r.value, r.unit, msg.text
    ))
}
