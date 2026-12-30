use super::*;

fn release() -> Run {
    Run::new(101, Params::default(), Source::Headless).unwrap()
}

#[test]
fn signed_half_open_crossings() {
    let a = Snapshot {
        theta: 1.,
        ..Default::default()
    };
    let b = Snapshot {
        tick: 1,
        theta: 0.,
        ..a
    };
    let c = Snapshot {
        tick: 2,
        theta: -1.,
        ..a
    };
    let at_boundary = crossing(a, b, HZ).unwrap();
    assert!(at_boundary.negative);
    assert_eq!(at_boundary.time_s, 1. / HZ as f64);
    assert_eq!(crossing(b, c, HZ), None);
    assert_eq!(crossing(b, b, HZ), None);
}

#[test]
fn instrument_opens_late_and_keeps_its_first_window() {
    let mut run = release();
    run.advance(HZ / 2);
    assert!(run.events.is_empty());
    run.apply(Action::Gate).unwrap();
    run.advance(HZ);
    assert!(!run.events[0].negative);
    assert!(run.pair(0, 1).is_err());
    assert!(run.pair(0, 0).is_err());
    assert!(run.pair(1, 2).is_err());
    assert!(run.period.is_none());
    run.advance(11 * HZ);
    let t = run.pair(1, 21).unwrap() / 10.;
    assert_eq!(run.period, Some(t));
    let window = run.events.clone();
    run.advance(HZ);
    assert_eq!(run.period, Some(t));
    assert_eq!(window, run.events[..window.len()]);
}

#[test]
fn invalid_settings_and_stationary_states() {
    for p in [
        Params {
            length_m: -1.,
            ..Default::default()
        },
        Params {
            angle_rad: f64::NAN,
            ..Default::default()
        },
        Params {
            gravity_m_s2: f64::INFINITY,
            ..Default::default()
        },
        Params {
            angle_rad: 1.1,
            ..Default::default()
        },
    ] {
        assert!(Run::new(1, p, Source::Headless).is_err());
    }
    for p in [
        Params {
            angle_rad: 0.,
            ..Default::default()
        },
        Params {
            gravity_m_s2: 0.,
            ..Default::default()
        },
    ] {
        let mut run = Run::new(1, p, Source::Headless).unwrap();
        run.apply(Action::Gate).unwrap();
        run.advance(15 * HZ);
        assert!(run.events.is_empty() && run.period.is_none());
        assert_eq!(run.current().theta, p.angle_rad);
        assert_eq!(run.current().omega, 0.);
        assert!(Run::restore(&run.json().unwrap()).is_ok());
    }
}

#[test]
fn step_history_branch_and_rejected_commands_are_isolated() {
    let mut a = release();
    a.apply(Action::Gate).unwrap();
    a.advance(2 * HZ);
    a.apply(Action::Pause).unwrap();
    a.apply(Action::Step).unwrap();
    assert_eq!(a.current().tick, 2 * HZ + 1);
    let saved = a.json().unwrap();
    assert!(a.apply(Action::Gate).is_err());
    assert!(a.apply(Action::Release(a.params)).is_err());
    assert!(a.apply(Action::Pause).is_err());
    a.advance(HZ);
    assert_eq!(a.track(Some(0)).now.count, 0);
    assert_eq!(a.track(Some(0)).history.len(), 2 * HZ as usize + 2);
    assert!(a.branch(101, a.params, Source::Headless).is_err());
    let mut b = a
        .branch(
            102,
            Params {
                length_m: 1.,
                ..a.params
            },
            Source::Headless,
        )
        .unwrap();
    b.advance(HZ);
    assert_eq!(saved, a.json().unwrap());
    assert_eq!(saved, Run::restore(&saved).unwrap().json().unwrap());
    let b_saved = b.json().unwrap();
    drop(a);
    assert_eq!(b_saved, Run::restore(&b_saved).unwrap().json().unwrap());
}

#[test]
fn untrusted_records_cannot_inject_samples_or_commands() {
    let mut run = release();
    run.apply(Action::Gate).unwrap();
    run.advance(HZ);
    let valid: serde_json::Value = serde_json::from_str(&run.json().unwrap()).unwrap();
    for (pointer, change) in [
        (
            "/samples/rows/0/time_s",
            serde_json::json!(run.events[0].time_s - 1e-5),
        ),
        ("/samples/rows/0/run_id", serde_json::json!(42)),
        ("/samples/unit", serde_json::json!("ms")),
        ("/commands/1/seq", serde_json::json!(0)),
        ("/commands/1/revision", serde_json::json!(5)),
        ("/checkpoint/tick", serde_json::json!(MAX_TICKS + 1)),
        ("/solver", serde_json::json!("x")),
    ] {
        let mut v = valid.clone();
        *v.pointer_mut(pointer).unwrap() = change;
        assert!(Run::restore(&v.to_string()).is_err(), "{pointer}");
    }
    let mut future = valid;
    future["schema"] = 2.into();
    assert!(Run::restore(&future.to_string()).is_err());
    assert_eq!(read_samples(&future.to_string()).unwrap(), run.csv());
}

#[test]
fn recording_limit_pauses_and_restores() {
    let mut run = release();
    run.apply(Action::Gate).unwrap();
    run.advance(u64::MAX);
    assert!(run.paused());
    assert_eq!(run.current().tick, MAX_TICKS);
    let mut restored = Run::restore(&run.json().unwrap()).unwrap();
    assert_eq!(run.events, restored.events);
    assert!(restored.apply(Action::Resume).is_err());
    assert!(restored.apply(Action::Step).is_err());
}
