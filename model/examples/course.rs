//! Model-side lesson pack, teacher review and consent-based classroom tools.
//! Local JSON files carry no executable behavior. The network paths are opt-in.
use anyhow::{Context, Result, ensure};
use model::course::{Assessment, Hom, Lesson, Submission, room::*};
use model::lab::Recipe;
use std::{
    env, fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener},
};
fn data(path: &str) -> Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    ensure!(file.metadata()?.is_file());
    let mut buf = vec![];
    file.take(2_000_001).read_to_end(&mut buf)?;
    ensure!(buf.len() <= 2_000_000);
    Ok(buf)
}
fn write(path: &str, value: &impl serde::Serialize) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    file.write_all(&serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
fn inspect(p: &Projection) {
    println!(
        "{}   run {}   tick {}   revision {}   seat {}",
        p.experiment,
        p.run,
        p.tick,
        p.revision,
        p.active + 1
    );
    for (key, v, u) in p.controls.iter().chain(&p.samples) {
        println!("  {key}    {v:.8} {u}");
    }
}
fn viewer(path: &str, p: &Projection) -> Result<()> {
    // Fixed orthographic observer. Only numbers go into markup, even if received from a peer.
    ensure!(p.lines.len() <= 2000 && p.points.len() <= 500);
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1220 800"><rect width="1220" height="800" fill="rgb(6 15 26)"/>"#,
    );
    let pt = |[x, y, z]: [f64; 3]| (600. + 500. * x, 330. - 400. * (y + 0.22 * z));
    for &(a, b, c) in &p.lines {
        let (x, y) = pt(a);
        let (u, v) = pt(b);
        svg += &format!(
            "<line x1='{x}' y1='{y}' x2='{u}' y2='{v}' stroke='#{c:06x}' stroke-width='3'/>"
        );
    }
    for &(a, r, c) in &p.points {
        let (x, y) = pt(a);
        svg += &format!(
            "<circle cx='{x}' cy='{y}' r='{}' fill='#{c:06x}'/>",
            r * 500.
        );
    }
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    for (i, (k, v, u)) in p.samples.iter().take(4).enumerate() {
        svg += &format!(
            "<text x='{}' y='{}' fill='white' font-size='36'>{} {:.6} {}</text>",
            50 + i % 2 * 560,
            690 + i / 2 * 60,
            escape(k),
            v,
            escape(u)
        );
    }
    svg += "</svg>";
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?
        .write_all(svg.as_bytes())?;
    Ok(())
}
fn local(addr: SocketAddr) -> Result<SocketAddr> {
    ensure!(
        addr.ip().is_loopback() || matches!(addr.ip(),std::net::IpAddr::V4(ip) if ip.is_private()),
        "use a private, trusted link"
    );
    Ok(addr)
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let at = |i: usize| args.get(i).map(String::as_str).context("missing argument");
    match args.first().map(String::as_str) {
        Some("create") => write(at(1)?, &Lesson::interference()?)?,
        Some("preview") => {
            let c = Lesson::decode(&data(at(1)?)?)?;
            for i in 0..c.cards.len() {
                println!("{}", c.preview(i)?);
            }
        }
        Some("grade") => {
            let lesson = Lesson::decode(&data(at(1)?)?)?;
            let (s, _): (Submission, Assessment) = serde_json::from_slice(&data(at(2)?)?)?;
            println!("{}", serde_json::to_string_pretty(&lesson.grade(&s)?)?);
        }
        Some("hom") => {
            let h: Hom = serde_json::from_slice(&data(at(1)?)?)?;
            println!("Rubric {}   {:?}", h.rubric_version, h.grade()?);
        }
        Some("demo") => {
            let lesson = Lesson::interference()?;
            let mut room = Room::new(lesson.cards[1].frame.clone())?;
            room.join(1)?;
            room.submit(
                0,
                Command {
                    seq: 1,
                    revision: 0,
                    action: Action::Set(0, 0.5),
                },
            )?;
            room.submit(
                0,
                Command {
                    seq: 2,
                    revision: 1,
                    action: Action::Pass,
                },
            )?;
            inspect(&room.submit(
                1,
                Command {
                    seq: 1,
                    revision: 2,
                    action: Action::Advance(1024),
                },
            )?);
        }
        Some("frame") => {
            let run = Recipe::restore(std::str::from_utf8(&data(at(1)?)?)?)?;
            let p = Projection::preview(&run, 0, 0)?;
            inspect(&p);
            write(at(2)?, &p)?;
        }
        Some("view" | "send") => {
            let p: Projection = serde_json::from_slice(&data(at(1)?)?)?;
            p.check()?;
            inspect(&p);
            if at(0)? == "view" {
                viewer(at(2)?, &p)?
            } else {
                ensure!(
                    at(3)? == "--share-one-frame",
                    "preview the file before sharing"
                );
                let l = TcpListener::bind(local(at(2)?.parse()?)?)?;
                broadcast(&l, &p)?;
            }
        }
        Some("receive") => {
            let mut s = connect(local(at(1)?.parse()?)?)?;
            let p: Projection = receive(&mut s)?;
            p.check()?;
            inspect(&p);
            viewer(at(2)?, &p)?;
        }
        _ => println!(
            "create lesson.json | preview lesson.json | grade lesson.json submission.json | hom hom.json | demo\nframe recipe.json frame.json | view frame.json new.svg\nsend frame.json <private-ip:port> --share-one-frame | receive <private-ip:port> new.svg\nUse an isolated trusted link for this unencrypted single-frame transfer. First reader only. No voice or pose data."
        ),
    }
    Ok(())
}
