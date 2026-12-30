//! Offline instrument sonification. No device handles, audio API or player.
//! render INPUT NEW [--pcm] [--yaw degrees] [--timeline CUES.json]
//! Cues are [[tick,action],...] for play, pause, seek, mute. Each lasts
//! 50 ms of explanation time. `play` consumes (previous_tick,tick]. Seek
//! consumes its skipped interval silently. A pause must keep the same tick.
use anyhow::{Context, Result, bail, ensure};
use model::{
    lab::{MINT, Point, Recipe, qo::photon_pair},
    sensors::{Monitor, SAMPLE_RATE},
};
use serde_json::{Value, json};
use std::{fmt::Write as _, fs, path::Path};

type Stereo = [i16; 2];
type Cue = (u64, String);
const WINDOW: usize = SAMPLE_RATE / 20;

fn text(path: &Path) -> Result<String> {
    ensure!(
        path.is_file() && path.metadata()?.len() <= 2_000_000,
        "invalid input"
    );
    Ok(fs::read_to_string(path)?)
}
fn recording(path: &Path) -> Result<Recipe> {
    let raw = text(path)?;
    let recipe = if raw.starts_with('[') {
        let (schema, b, _): (String, [u64; 4], Option<[u64; 4]>) = serde_json::from_str(&raw)?;
        ensure!(schema == "comparison@1");
        let [id, t, n, version] = b;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .context("recording stem")?;
        ensure!(matches!(name, "QO-01" | "REL-03"));
        let tag = if version == 0 {
            String::new()
        } else {
            format!("-r{version}")
        };
        let file = path.with_file_name(format!("{name}-{id}-{t}-{n}{tag}.json"));
        ensure!(!file.is_symlink());
        let r = Recipe::restore(&text(&file)?)?;
        ensure!(r.experiment == name && (r.run_id, r.tick, r.samples.len() as u64) == (id, t, n));
        r
    } else {
        Recipe::restore(&raw)?
    };
    ensure!(
        recipe.tick > 0 && matches!(recipe.experiment.as_str(), "QO-01" | "REL-03"),
        "expected a recorded QO-01 or REL-03"
    );
    Ok(recipe)
}

fn default_cues(end: u64) -> Vec<Cue> {
    let count = end.min(120);
    (1..=count)
        .map(|i| (i * end / count, "play".into()))
        .collect()
}

fn ports(r: &Recipe) -> Result<[Point; 2]> {
    let mut points = r
        .frame(0)?
        .balls
        .into_iter()
        .filter(|(_, radius, c)| *c == MINT && *radius == 0.05)
        .map(|(p, _, _)| p)
        .collect::<Vec<_>>();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    ensure!(
        points.len() == 2 && points[0][0] < 0. && points[1][0] > 0.,
        "unknown port geometry"
    );
    Ok([points[0], points[1]])
}

fn gains(pan: f64) -> [f64; 2] {
    [((1. - pan) / 2.).sqrt(), ((1. + pan) / 2.).sqrt()]
}

// Monitor's stereo signal is the sum of its two fixed equal-power buses.
// Recover those buses, then pan them using the sources' bench coordinates
// relative to a virtual listener at +Z. No physical head poses are used.
fn orient(audio: &mut [Stereo], anchors: [Point; 2], yaw: f64) -> Result<[f64; 2]> {
    let depth = (0.8f64.powi(2) - 0.68f64.powi(2)).sqrt();
    let pan = anchors.map(|[x, _, z]| (x.atan2(depth - z) - yaw.to_radians()).sin());
    let [a, b] = gains(-0.85);
    let det = a * a - b * b;
    let [left, right] = pan.map(gains);
    for pair in audio {
        let [x, y] = pair.map(f64::from);
        let c = (x * a - y * b) / det;
        let d = (y * a - x * b) / det;
        for j in 0..2 {
            let q = (left[j] * c + right[j] * d).round();
            ensure!(q.abs() < 32767., "clipped");
            pair[j] = q as i16;
        }
    }
    Ok(pan)
}

struct Clip {
    samples: Vec<Stereo>,
    markers: Vec<Value>,
}
fn render(r: &Recipe, cues: &[Cue], enabled: bool, yaw: f64) -> Result<Clip> {
    ensure!(!cues.is_empty() && cues.len() <= 1200 && yaw.abs() <= 180.);
    let detector = r.experiment == "QO-01";
    let sources = detector.then(|| ports(r)).transpose()?;
    let mut play = r.clone();
    let mut monitor = Monitor::default();
    play.tick = 0;
    monitor.block(&play, false, true)?;
    let mut samples = Vec::with_capacity(WINDOW * cues.len());
    let mut markers = Vec::new();
    for (i, (tick, action)) in cues.iter().enumerate() {
        let last = play.tick;
        let t = *tick;
        ensure!(t <= r.tick, "past the recorded cursor");
        match action.as_str() {
            "play" | "mute" => ensure!(
                t > last,
                "non-contiguous playback requires an explicit seek"
            ),
            "pause" => ensure!(t == last, "pause cannot advance the instrument"),
            "seek" => {}
            _ => bail!("invalid cue"),
        }
        let seek = action == "seek";
        let active = action == "play" || action == "mute";
        let audio = action == "play" && enabled;
        play.tick = t;
        let mut block = monitor.block(&play, audio, seek)?;
        ensure!(block.len() == WINDOW);
        let mut mark =
            json!({"window_ms":[i*50,(i+1)*50],"ticks":[last,t],"mode":action,"pcm":audio});
        let caption = if let Some(loc) = sources {
            let pan = orient(&mut block, loc, yaw)?;
            let mut hits = [0; 2];
            let mut both = 0;
            if active {
                for n in last..t {
                    let (c, d) = photon_pair(&r.params, r.seed, n);
                    hits[0] += usize::from(c > 0);
                    hits[1] += usize::from(d > 0);
                    both += usize::from(c > 0 && d > 0);
                }
                ensure!(hits[0] + hits[1] - both == (t - last) as usize);
            }
            mark["ports"] = json!({"C":hits[0],"D":hits[1],"coincidences":both,"pan":pan});
            format!(
                "试次 {} 至 {}　C 端 {} 次　D 端 {} 次　符合 {} 次",
                last + 1,
                t,
                hits[0],
                hits[1],
                both
            )
        } else {
            let frame = r.frame(t)?;
            let ratio = frame
                .readings
                .iter()
                .find(|v| v.0 == "频率比" && v.2 == "1")
                .context("frequency ratio")?
                .1;
            let hz = ratio * 440.;
            ensure!((220. - 1e-9..=880. + 1e-9).contains(&hz));
            mark["ratio"] = json!(ratio);
            mark["mapped_Hz"] = json!(hz);
            let ns = t as f64 * r.clock.0 * 1e9 / r.clock.1 as f64;
            format!("{ns:.3} ns　频率比 {ratio:.5} × 440 Hz → {hz:.2} Hz")
        };
        let label = match action.as_str() {
            "seek" => format!("跳至第 {t} 步，跳过区间不发声"),
            "pause" => format!("暂停于第 {t} 步"),
            _ => caption,
        };
        mark["label"] = json!(label);
        if !audio {
            ensure!(block.iter().all(|s| *s == [0, 0]));
        }
        markers.push(mark);
        samples.extend_from_slice(&block);
    }
    Ok(Clip { samples, markers })
}

fn wav(samples: &[Stereo]) -> Vec<u8> {
    let len = (samples.len() * 4) as u32;
    let mut w = Vec::with_capacity(len as usize + 44);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(len + 36).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    for n in [
        16,
        0x20001,
        SAMPLE_RATE as u32,
        4 * SAMPLE_RATE as u32,
        0x100004,
    ] {
        w.extend_from_slice(&n.to_le_bytes());
    }
    w.extend_from_slice(b"data");
    w.extend_from_slice(&len.to_le_bytes());
    for v in samples.iter().flatten() {
        w.extend_from_slice(&v.to_le_bytes());
    }
    w
}

fn stamp(ms: usize) -> String {
    format!(
        "00:{:02}:{:02}.{:03}",
        ms / 60000,
        ms / 1000 % 60,
        ms % 1000
    )
}

fn save(dir: &Path, r: &Recipe, c: &Clip, enabled: bool, yaw: f64) -> Result<()> {
    let mapping = if r.experiment == "QO-01" {
        "模拟探测 · 每 50 ms 合并 C、D 触发次数 · 非光子数"
    } else {
        "模拟声化 · 440 Hz × 频率比 · 220–880 Hz · 不代表原光频"
    };
    let anchors = if r.experiment == "QO-01" {
        json!(ports(r)?)
    } else {
        Value::Null
    };
    let manifest = json!({"model":r.model,"run_id":r.run_id,"end":r.tick,"mapping":mapping,
        "rate_Hz":SAMPLE_RATE,"yaw_deg":yaw,"anchors_CD":anchors,"pcm":enabled,"windows":c.markers});
    let mut vtt = String::from("WEBVTT\n\n");
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="920" height="{}"><rect width="100%" height="100%" fill="#091827"/><g fill="#f2f7ff" font-family="sans-serif" font-size="15"><text x="18" y="28">{}　运行 {}</text>"##,
        54 + c.markers.len() * 32,
        mapping,
        r.run_id
    );
    for (i, m) in c.markers.iter().enumerate() {
        let msg = m["label"].as_str().context("caption")?;
        let state = if m["pcm"] == true { "声化" } else { "静音" };
        writeln!(
            vtt,
            "{} --> {}\n{state}　{msg}\n",
            stamp(i * 50),
            stamp((i + 1) * 50)
        )?;
        let y = 64 + i * 32;
        write!(
            svg,
            r#"<text x="18" y="{y}">{}　{state}　{msg}</text>"#,
            stamp(i * 50)
        )?;
        for (j, port) in ["C", "D"].iter().enumerate() {
            if let Some(n) = m["ports"][port].as_u64() {
                let color = if n == 0 { "#506174" } else { "#6beacd" };
                write!(
                    svg,
                    r##"<circle cx="{}" cy="{}" r="12" fill="{color}"/><text x="{}" y="{y}" fill="#071526">{port}</text>"##,
                    792 + j * 57,
                    y - 5,
                    786 + j * 57
                )?;
            }
        }
    }
    svg += "</g></svg>";
    fs::create_dir(dir)?;
    fs::write(dir.join("captions.vtt"), vtt)?;
    fs::write(dir.join("markers.svg"), svg)?;
    fs::write(
        dir.join("timeline.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    if enabled {
        fs::write(dir.join("stereo.wav"), wav(&c.samples))?;
    }
    Ok(())
}

fn power(b: &[Stereo]) -> [i64; 2] {
    std::array::from_fn(|j| b.iter().map(|v| i64::from(v[j]).pow(2)).sum())
}

fn check(dir: &Path) -> Result<()> {
    let sources = [
        "dist/paths/runs/QO-01.json",
        "dist/paths/runs/REL-03.json",
        "dist/fork-skylab/REL-03/near/runs/REL-03.json",
    ];
    let mut results = vec![];
    for (j, src) in sources.iter().enumerate() {
        let path = Path::new(src);
        let r = recording(path)?;
        let mut cues: Vec<Cue> = (1..=32).map(|t| (t, "play".into())).collect();
        cues.extend([
            (32, "pause".into()),
            (49, "mute".into()),
            (90, "seek".into()),
            (91, "play".into()),
            (20, "seek".into()),
            (21, "play".into()),
            (r.tick, "play".into()),
        ]);
        let mut note = json!({"run":r.run_id,"model":r.model,"last":r.tick,"windows":cues.len()});
        let c = render(&r, &cues, true, 0.)?;
        let quiet = render(&r, &cues, false, 0.)?;
        let block = |i: usize| &c.samples[i * WINDOW..(i + 1) * WINDOW];
        ensure!(quiet.samples.iter().all(|s| *s == [0, 0]));
        for (x, y) in c.markers.iter().zip(&quiet.markers) {
            ensure!(
                x["label"] == y["label"] && x["ports"] == y["ports"] && x["ticks"] == y["ticks"]
            );
        }
        for i in [32, 33, 34, 36] {
            ensure!(power(block(i)) == [0, 0]);
        }
        let fresh = render(&r, &[(90, "seek".into()), (91, "play".into())], true, 0.)?;
        ensure!(block(35) == &fresh.samples[WINDOW..]);
        let back = render(&r, &[(20, "seek".into()), (21, "play".into())], true, 0.)?;
        ensure!(block(37) == &back.samples[WINDOW..]);
        ensure!(render(&r, &[(1, "play".into()), (0, "play".into())], true, 0.).is_err());
        ensure!(render(&r, &[(r.tick + 1, "seek".into())], true, 0.).is_err());
        if j == 0 {
            let reversed = render(&r, &cues[..32], true, 180.)?;
            let mut sides = [0; 2];
            for i in 0..32 {
                let e = power(block(i));
                let other = power(&reversed.samples[i * WINDOW..(i + 1) * WINDOW]);
                let side = usize::from(c.markers[i]["ports"]["D"] == 1);
                ensure!(e[side] > 10 * e[1 - side] && e == [other[1], other[0]]);
                sides[side] += 1;
            }
            ensure!(sides.iter().all(|n| *n > 0));
            let interval = &c.markers[38]["ports"];
            let v = |name: &str| interval[name].as_i64().context("port count");
            ensure!(v("C")? + v("D")? - v("coincidences")? == (r.tick - 21) as i64);
            note["isolated_CD"] = json!(sides);
            note["merged_trials"] = json!(r.tick - 21);
            note["pan"] = interval["pan"].clone();
            note["listener_reversal"] = json!(true);
        } else {
            // 32 contiguous 50 ms blocks. Integer crossings tolerate one
            // endpoint cycle per window of 1.6 seconds.
            let samples = &c.samples[..32 * WINDOW];
            let cycles = samples
                .windows(2)
                .filter(|x| x[0][0] <= 0 && x[1][0] > 0)
                .count();
            let b = r.params[0];
            let expected = 440. * ((1. - b) / (1. + b)).sqrt();
            let actual = cycles as f64 / 1.6;
            ensure!((actual - expected).abs() <= 1. / 1.6 && samples.iter().all(|p| p[0] == p[1]));
            note["ratio"] = json!(expected / 440.);
            note["crossings_Hz"] = json!(actual);
            note["expected_Hz"] = json!(expected);
        }
        // Verify the serialized channels and length in memory, never play.
        let wave = wav(&c.samples);
        ensure!(wave.len() == 44 + c.samples.len() * 4 && &wave[36..40] == b"data");
        ensure!(
            wave[44..]
                .chunks_exact(2)
                .zip(c.samples.iter().flatten())
                .all(|(buf, q)| buf == q.to_le_bytes())
        );
        ensure!(recording(path)? == r);
        note["silent_pause_seek_mute"] = json!(true);
        note["post_seek_matches_fresh"] = json!(true);
        note["unchanged_archive"] = json!(true);
        results.push(note);
        if j == 0 {
            fs::create_dir(dir)?;
        }
        save(
            &dir.join(["ports", "receding", "approaching"][j]),
            &r,
            &quiet,
            false,
            0.,
        )?;
    }
    let report = json!({"scope":"离线双声道与字幕核验，没有设备输出、头显音频或听感评测","pcm_on_disk":false,"records":results});
    fs::write(dir.join("report.json"), serde_json::to_vec_pretty(&report)?)?;
    println!("{report}");
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, dst] if cmd == "check" => check(Path::new(dst)),
        [cmd, src, dst, opts @ ..] if cmd == "render" => {
            let r = recording(Path::new(src))?;
            let mut flags = opts.iter();
            let mut enabled = false;
            let mut yaw = 0.;
            let mut cues = default_cues(r.tick);
            while let Some(flag) = flags.next() {
                match flag.as_str() {
                    "--pcm" => enabled = true,
                    "--yaw" => yaw = flags.next().context("yaw")?.parse()?,
                    "--timeline" => {
                        cues =
                            serde_json::from_str(&text(Path::new(flags.next().context("cues")?))?)?
                    }
                    _ => bail!("unknown flag"),
                }
            }
            let clip = render(&r, &cues, enabled, yaw)?;
            save(Path::new(dst), &r, &clip, enabled, yaw)?;
            println!(
                "{} run {}. {} windows. Local PCM export = {enabled}. No playback.",
                r.experiment,
                r.run_id,
                cues.len()
            );
            Ok(())
        }
        _ => bail!("check NEW | render RECIPE NEW [--pcm] [--yaw DEG] [--timeline CUES.json]"),
    }
}
