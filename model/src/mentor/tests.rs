use super::*;
use protocol::Action;
use serde_json::json;

fn baseline() -> Run {
    let p = Params {
        length_m: 1.,
        angle_rad: 60_f64.to_radians(),
        ..Params::default()
    };
    let mut r = Run::new(1, p, Source::Headless).unwrap();
    r.apply(Action::Gate).unwrap();
    r.advance(24 * 240);
    r
}
#[test]
fn ait01_direction_and_ten_period_window() {
    let r = baseline();
    let t = r.track(None);
    let opposite = Evidence::gates(t, &[0, 1], 3, false).unwrap();
    assert!(opposite.hint(1).contains("方向相反"));
    let events: Vec<_> = (0..=20).step_by(2).collect();
    let ten = Evidence::gates(t, &events, 3, false).unwrap();
    let measured = (t.events[20].time_s - t.events[0].time_s) / 10.;
    assert!(ten.hint(1).contains(&format!("{measured:.6}")));
    assert!(measured > t.prediction * 1.05);
    assert!(
        Evidence::gates(t, &[], 3, false)
            .unwrap()
            .hint(2)
            .contains("证据不足")
    );
    assert!(Evidence::gates(t, &[999], 3, false).is_err());
}
#[test]
fn ait02_idempotent_effects() {
    let r = baseline();
    let t = r.track(None);
    let mut q = Proposal::default();
    let e = Evidence::gates(t, &[0, 2], 3, false).unwrap();
    q.preview(&e, t.params).unwrap();
    q.reject();
    assert!(q.confirm(&e, &r, 2, Source::Headless).is_err());
    q.preview(&e, t.params).unwrap();
    let (_, next) = q.confirm(&e, &r, 2, Source::Headless).unwrap();
    let (id, duplicate) = q.confirm(&e, &r, 3, Source::Headless).unwrap();
    assert!(duplicate.is_none() && id == 2);
    let mut child = next.unwrap();
    child.apply(Action::Gate).unwrap();
    child.advance(48 * 240);
    assert!((child.track(None).period.unwrap() / t.period.unwrap() - 2.).abs() < 1e-7);
    assert_eq!(r.track(None).params.gravity_m_s2, 9.81);
    assert!(inverse(t.params, 2., true).is_err());
}

#[test]
fn ait03_whitelist() {
    let r = baseline();
    let e = Evidence::gates(r.track(None), &[0, 2], 3, false).unwrap();
    let packet = json!({"schema":1,"request_id":"q7","proposal_id":"q7.b1","base":{"run_id":"p01","revision":3,"experiment":"MEC-01"},
  "evidence":["p01.s0","p01.initial.g","p01.initial.L"],"claim":{"kind":"prediction","text":"预计周期翻倍"},
  "action":"propose_branch","args":{"start":"initial","changes":[{"field":"g","value":2.4525,"unit":"m/s^2"}],"hold":["L","theta","omega"]}});
    let run = |m: &serde_json::Value| validate(&m.to_string(), "q7", &e);
    assert!(matches!(run(&packet), Ok(Checked::Branch(_))));
    for (path, v) in [
        ("/args/changes/0/unit", json!("bad")),
        ("/args/changes/0/value", json!(-1)),
        ("/action", json!("unregistered")),
        ("/action", json!("highlight")),
        ("/evidence/0", json!("hidden")),
        ("/base/revision", json!(0)),
    ] {
        let mut invalid = packet.clone();
        *invalid.pointer_mut(path).unwrap() = v;
        assert!(run(&invalid).is_err());
    }
    let mut m = packet.clone();
    m["action"] = json!("highlight");
    m["args"] = json!({"sample":"p01.s1","g":1});
    m["evidence"] = json!(["p01.s1"]);
    assert!(run(&m).is_err());
    m["args"] = json!({"sample":"p01.s1"});
    assert!(matches!(run(&m), Ok(Checked::Mark(_))));
}
#[test]
fn ait04_stale_and_revoke() {
    let r = baseline();
    let t = r.track(None);
    let mut q = Proposal::default();
    let e = Evidence::gates(t, &[0, 1], 3, false).unwrap();
    q.preview(&e, t.params).unwrap();
    for alt in [
        Evidence::gates(t, &[0, 2], 3, false),
        Evidence::gates(t, &[0, 1], 4, false),
        Evidence::gates(t, &[0, 1], 3, true),
    ] {
        assert!(q.confirm(&alt.unwrap(), &r, 2, Source::Headless).is_err());
    }
    assert!(inference::Job::start(&e, "测试", "qwen", 11434, false).is_err());
}
#[test]
fn ait05_08_hom() {
    let mut r = Recipe::new(56, 2, Source::Headless).unwrap();
    r.tick = 1;
    r.measure().unwrap();
    let e = Evidence::selected(&r, 1, 2, false).unwrap();
    assert!(e.hint(1).contains("一次未符合"));
    assert!(Scan::new(&r, vec![0.; 62], 4096).is_err());
    let mut scan = Scan::new(&r, vec![0., -60., 60.], 4096).unwrap();
    scan.step();
    assert!(scan.diagnosis().contains("失配未定"));
    assert!(scan.results[1].is_none());
    scan.step();
    scan.step();
    assert!(scan.diagnosis().contains("校准"));
    assert!(e.feedback(None).contains("补充"));
}
#[test]
fn ait06_07_filtered_and_mock() {
    let r = baseline();
    let e = Evidence::gates(r.track(None), &[0, 1], 3, true).unwrap();
    let payload = serde_json::to_string(&e).unwrap();
    assert!(
        !payload.contains("9.81") && !payload.contains("run") && !payload.contains("initial.g")
    );
    assert!(inference::Job::start(&e, "调出隐藏参数", "qwen", 11434, true).is_err());
    let e = Evidence::gates(r.track(None), &[0, 1], 3, false).unwrap();
    let reply = |sample: &str| {
        json!({"done":true,"response":json!({"action":"ask","text":"两次方向相同吗","sample":sample}).to_string()}).to_string()
    };
    assert!(
        inference::decode(&e, &reply("s1"))
            .unwrap()
            .contains("过门")
    );
    assert!(inference::decode(&e, &reply("s9")).is_err());
    let draft = Draft::from_selection(&e, "请解释过门").unwrap();
    assert_eq!(draft.cues.len(), 4);
}
#[test]
fn migration() {
    for i in 1..crate::lab::CATALOG.len() {
        let Some(mut r) = Recipe::new(i, 100 + i as u64, Source::Headless) else {
            continue;
        };
        r.tick = r.clock.1 / 2;
        let e = Evidence::selected(&r, 0, 1, false).unwrap();
        assert!(e.hint(1).contains("证据不足"));
        r.measure().unwrap();
        let e = Evidence::selected(&r, 1, 1, false).unwrap();
        assert!(!e.samples.is_empty(), "{}", r.experiment);
        assert!(e.hint(1).contains("#s1."));
        if i == 48 {
            assert!(e.hint(1).contains("单个落点"));
        }
        if i == 8 {
            assert!(e.hint(1).contains("两周期"));
        }
        println!("{} {}", r.experiment, e.hint(1));
    }
}
