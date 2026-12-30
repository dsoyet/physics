//! EXT-01 and EXT-05, synthetic controller poses through the live input loop.
//! No XR session, device vibration, hand tracking or permission request.
use super::*;
use model::lab::Recipe;
use protocol::Panel;

const WAV: usize = 8;
const EM: usize = 24;

fn send(lab: &mut Lab, hands: [Hand; 2]) -> Option<usize> {
    lab.frame(Input {
        hands,
        focused: true,
        time_ns: lab.now + 10_000_000,
        ..Default::default()
    })
    .pulse
}

fn target(lab: &Lab, key: Panel) -> Vec3 {
    lab.board
        .tiles
        .iter()
        .find(|tile| tile.action == Some(key))
        .unwrap_or_else(|| panic!("missing {key:?}"))
        .at
}

fn hand(lab: &Lab, pos: Vec3, near: bool, down: bool) -> Hand {
    let m = lab.placement.matrix();
    let analog = if down { 1. } else { 0. };
    if near {
        Hand {
            grip: Some(m.transform_point3(pos)),
            squeeze: analog,
            ..Default::default()
        }
    } else {
        Hand {
            aim: Some((
                m.transform_point3(pos + Vec3::Z),
                m.transform_vector3(Vec3::NEG_Z).normalize(),
            )),
            trigger: analog,
            ..Default::default()
        }
    }
}

fn tap(lab: &mut Lab, side: usize, key: Panel) {
    let pos = target(lab, key);
    for down in [false, true, false] {
        let mut hands = [Hand::default(); 2];
        hands[side] = hand(lab, pos, false, down);
        send(lab, hands);
    }
}

fn open(scratch: &Scratch, index: usize, side: usize, haptics: bool) -> Lab {
    let mut lab = scratch.open();
    tap(&mut lab, side, Panel::Menu);
    assert!(lab.gallery.menu && !lab.haptics && !lab.hands_enabled);
    if !cfg!(feature = "enhanced") {
        assert!(
            lab.board
                .tiles
                .iter()
                .all(|t| !matches!(t.action, Some(Panel::Hands | Panel::Background)))
        );
    }
    if haptics {
        tap(&mut lab, side, Panel::Haptics);
    }
    assert_eq!(lab.haptics, haptics);
    tap(&mut lab, side, Panel::Domain(index / 8));
    tap(&mut lab, side, Panel::Open(index));
    assert_eq!(lab.gallery.index, index);
    assert_eq!(lab.gallery.runs[&index].source, Source::Headless);
    lab
}

// The initial two sources are 24 cm apart. Move one 2 cm step on the
// left and two on the right, using measured board positions as the ruler.
fn sources(lab: &Lab) -> ([Vec3; 2], Vec3) {
    let a = target(lab, Panel::Handle(1));
    let b = target(lab, Panel::Handle(2));
    ([a, b], (b - a) / 12.)
}

fn drag(lab: &mut Lab, side: usize, near: bool, from: Vec3, delta: Vec3) -> Option<usize> {
    let mut pulse = None;
    for (pos, down) in [
        (from, false),
        (from, true),
        (from + delta, true),
        (from + delta, false),
    ] {
        let mut hands = [Hand::default(); 2];
        hands[side] = hand(lab, pos, near, down);
        assert!(pulse.is_none(), "vibration before explicit release");
        pulse = send(lab, hands);
    }
    pulse
}

fn sample_water(dual: bool, side: usize, near: bool) -> Recipe {
    let scratch = Scratch::new();
    let mut lab = open(&scratch, WAV, side, false);
    let (origin, dx) = sources(&lab);
    let before = lab.gallery.runs[&WAV].clone();
    if dual {
        for (offset, pressed) in [(0., false), (0., true), (1., true), (1., false)] {
            let mut hands = [Hand::default(); 2];
            hands[side] = hand(&lab, origin[0] + offset * dx, near, pressed);
            hands[1 - side] = hand(&lab, origin[1] + 2. * offset * dx, !near, pressed);
            assert_eq!(send(&mut lab, hands), None);
            if pressed {
                assert_eq!(lab.gallery.runs[&WAV], before)
            }
        }
    } else {
        for (i, p) in origin.into_iter().enumerate() {
            assert_eq!(drag(&mut lab, side, near, p, dx * (i + 1) as f32), None);
        }
    }
    let after = &lab.gallery.runs[&WAV];
    assert!((after.params[1] + 0.10).abs() < 1e-12 && (after.params[2] - 0.16).abs() < 1e-12);
    assert_eq!(after.params[0], before.params[0]);
    assert_eq!(after.params[3..], before.params[3..]);
    let (_, _, surface) = lab.board.wave.unwrap();
    assert_eq!(surface[1..3], [-0.1, 0.16]);
    for key in [Panel::Sample, Panel::Advance, Panel::Sample, Panel::Run] {
        tap(&mut lab, side, key);
    }
    for _ in 0..25 {
        send(&mut lab, Default::default());
    }
    tap(&mut lab, side, Panel::Run);
    tap(&mut lab, side, Panel::Sample);
    let result = &lab.gallery.runs[&WAV];
    assert_eq!(result.samples.len(), 3);
    assert!(result.tick > 1 && !lab.gallery.playing);
    assert_eq!(result.samples[0].readings[0].0, "两周期振幅");
    assert_ne!(result.samples[0].readings, result.samples[2].readings);
    assert_ne!(
        result.samples[0].readings[0].1,
        before.frame(0).unwrap().readings[0].1
    );
    result.clone()
}

#[test]
fn two_sources_match_either_controller_in_sequence() {
    let both = sample_water(true, 0, true);
    for (dual, side, near) in [(true, 1, false), (false, 0, true), (false, 1, false)] {
        let other = sample_water(dual, side, near);
        assert_eq!(both.params, other.params);
        assert_eq!(both.samples, other.samples);
        assert_eq!(
            both.frame(both.tick).unwrap(),
            other.frame(other.tick).unwrap()
        );
    }
}

#[test]
fn simultaneous_claims_create_exactly_one_branch() {
    let scratch = Scratch::new();
    let mut lab = open(&scratch, WAV, 0, false);
    tap(&mut lab, 0, Panel::Advance);
    let initial = lab.gallery.runs[&WAV].clone();
    let ([p, _], dx) = sources(&lab);
    for (offset, pressed) in [(0., false), (0., true), (1., true), (1., false)] {
        let hands = [
            hand(&lab, p + dx * offset, true, pressed),
            hand(&lab, p + dx * offset, false, pressed),
        ];
        send(&mut lab, hands);
    }
    let next = &lab.gallery.runs[&WAV];
    assert_eq!(next.parent, Some((initial.run_id, initial.tick)));
    assert!((next.params[1] + 0.1).abs() < 1e-12);
    assert_eq!(next.params[2..], initial.params[2..]);
}

#[test]
fn tracking_loss_drops_its_preview_and_requires_neutral_before_regrab() {
    let scratch = Scratch::new();
    let mut lab = open(&scratch, WAV, 0, false);
    let ([a, b], dx) = sources(&lab);
    let before = lab.gallery.runs[&WAV].clone();
    for (offset, down) in [(0., false), (0., true), (1., true)] {
        let hands = [
            hand(&lab, a + dx * offset, true, down),
            hand(&lab, b + dx * offset, false, down),
        ];
        send(&mut lab, hands);
    }
    let keep = hand(&lab, b + dx, false, true);
    send(&mut lab, [Hand::default(), keep]);
    assert!(lab.scene().message.contains("未提交"));
    assert_eq!(lab.gallery.runs[&WAV], before);
    // Restoring the lost grip with a held squeeze must not re-arm it.
    for (pos, down) in [(a, true), (a + dx, true), (a + dx, false)] {
        let hands = [hand(&lab, pos, true, down), hand(&lab, b + dx, false, down)];
        send(&mut lab, hands);
    }
    let after = &lab.gallery.runs[&WAV];
    assert_eq!(after.params[1], before.params[1]);
    assert!((after.params[2] - 0.14).abs() < 1e-12);
    assert_eq!(after.parent, Some((before.run_id, 0)));
    drag(&mut lab, 0, true, a, dx);
    assert!((lab.gallery.runs[&WAV].params[1] + 0.1).abs() < 1e-12);
}

#[test]
fn left_cancel_remains_visible_for_ten_frames_of_right_drag() {
    let scratch = Scratch::new();
    let mut lab = open(&scratch, WAV, 0, true);
    tap(&mut lab, 0, Panel::Advance);
    let before = lab.gallery.runs[&WAV].clone();
    let ([a, b], dx) = sources(&lab);
    for (offset, down) in [(0., false), (0., true), (1., true)] {
        let hands = [
            hand(&lab, a + dx * offset, true, down),
            hand(&lab, b + dx * offset, false, down),
        ];
        assert_eq!(send(&mut lab, hands), None);
    }
    let cancel = Hand {
        secondary: true,
        ..hand(&lab, a + dx, true, true)
    };
    let keep = hand(&lab, b + dx, false, true);
    assert_eq!(send(&mut lab, [cancel, keep]), None);
    assert!(lab.scene().message.contains("未提交"));
    for i in 1..=10 {
        let hands = [
            hand(&lab, a + dx, true, false),
            hand(&lab, b + dx * (1. + i as f32 / 10.), false, true),
        ];
        assert_eq!(send(&mut lab, hands), None);
        assert_eq!(lab.gallery.runs[&WAV], before);
        assert!(
            lab.board.tiles.iter().any(|t| t.text.contains("左手")
                && t.text.contains("未提交")
                && t.text.contains("右源")),
            "cancellation hidden on frame {i}, visible text {}",
            lab.scene().message
        );
    }
    let end = hand(&lab, b + 2. * dx, false, false);
    assert_eq!(send(&mut lab, [Hand::default(), end]), Some(1));
    let after = &lab.gallery.runs[&WAV];
    assert_eq!(after.parent, Some((before.run_id, before.tick)));
    let mut expected = before.params;
    expected[2] += 0.04;
    assert_eq!(after.params, expected);
    assert_eq!(lab.board.wave.unwrap().2[1..3], [-0.12, 0.16]);
}

#[test]
fn lone_controller_receives_visible_cancellation_and_recovers() {
    for (side, near) in [(0, true), (1, false)] {
        let scratch = Scratch::new();
        let mut lab = open(&scratch, WAV, side, true);
        let ([p, _], dx) = sources(&lab);
        let before = lab.gallery.runs[&WAV].clone();
        for (pos, down) in [(p, false), (p, true), (p + dx, true)] {
            let mut hands = [Hand::default(); 2];
            hands[side] = hand(&lab, pos, near, down);
            assert_eq!(send(&mut lab, hands), None);
        }
        assert_eq!(send(&mut lab, Default::default()), None);
        assert!(lab.scene().message.contains("未提交"));
        assert!(lab.scene().message.contains(["左手", "右手"][side]));
        assert_eq!(lab.gallery.runs[&WAV], before);
        assert_eq!(drag(&mut lab, side, near, p, dx), Some(side));
        assert!((lab.gallery.runs[&WAV].params[1] + 0.1).abs() < 1e-12);
    }
}

#[test]
fn paired_zoom_rolls_back_and_one_stick_reproduces_the_committed_scale() {
    let scratch = Scratch::new();
    let mut lab = open(&scratch, WAV, 0, false);
    tap(&mut lab, 0, Panel::Sample);
    let recipe = lab.gallery.runs[&WAV].clone();
    let scale = lab.placement.scale;
    let m = lab.placement.matrix();
    let desired = scale + 0.11;
    let grips = |ratio: f32, primary: bool| {
        [-1., 1.].map(|sign| Hand {
            grip: Some(m.transform_point3(Vec3::X * (sign * ratio * 0.4))),
            primary,
            ..Default::default()
        })
    };
    for missing in 0..2 {
        send(&mut lab, grips(1., true));
        let mut moved = grips(desired / scale, true);
        send(&mut lab, moved);
        assert!((lab.scene().scale - desired).abs() < 1e-5);
        moved[missing] = Hand::default();
        send(&mut lab, moved);
        assert_eq!(lab.scene().scale, scale);
    }
    send(&mut lab, grips(1., true));
    send(&mut lab, grips(desired / scale, true));
    send(&mut lab, grips(desired / scale, false));
    let two = lab.scene().scale;
    assert!((two - desired).abs() < 1e-5);
    let mut one = grips(1., true)[1];
    one.stick = [0., -1.];
    for _ in 0..20 {
        send(&mut lab, [Hand::default(), one]);
    }
    assert!((lab.scene().scale - scale).abs() < 1e-5);
    one.stick = [0., 1.];
    for _ in 0..20 {
        send(&mut lab, [Hand::default(), one]);
    }
    assert!((lab.scene().scale - two).abs() < 1e-5);
    assert_eq!(lab.gallery.runs[&WAV], recipe);
}

#[test]
fn haptic_request_on_magnet_release_preserves_voltage_and_flux() {
    let run = |enabled| {
        let scratch = Scratch::new();
        let mut lab = open(&scratch, EM, 1, enabled);
        let from = target(&lab, Panel::Handle(0));
        let pulse = drag(&mut lab, 1, false, from, 0.05 * Vec3::X);
        assert_eq!(pulse, enabled.then_some(1));
        assert_eq!(send(&mut lab, Default::default()), None);
        assert!((lab.gallery.runs[&EM].params[0] - 0.15).abs() < 1e-12);
        assert!(
            lab.board
                .tiles
                .iter()
                .any(|t| t.text.contains("速度") && t.text.contains("0.15"))
        );
        tap(&mut lab, 1, Panel::Sample);
        tap(&mut lab, 1, Panel::Run);
        for _ in 0..40 {
            lab.frame(Input {
                focused: true,
                time_ns: lab.now + 100_000_000,
                ..Default::default()
            });
        }
        tap(&mut lab, 1, Panel::Run);
        tap(&mut lab, 1, Panel::Sample);
        let data = &lab.gallery.runs[&EM].samples;
        assert_eq!(data.len(), 2);
        assert_eq!(data[0].readings[0].0, "开路电压");
        assert_eq!(data[0].readings[1].0, "单匝磁通");
        assert!(data[0].readings[0].1 < 0. && data[1].readings[0].1 > 0.);
        data.clone()
    };
    assert_eq!(run(true), run(false));
}

// The enhanced Android adapter reports a neutral frame on input-source
// changes. Feed that boundary here; no Android authorization is asserted.
#[cfg(feature = "enhanced")]
#[test]
fn controller_can_regrab_after_unavailable_hand_input() {
    let scratch = Scratch::new();
    let mut lab = scratch.open();
    tap(&mut lab, 0, Panel::Menu);
    tap(&mut lab, 0, Panel::Hands);
    assert!(lab.hands_enabled);
    tap(&mut lab, 0, Panel::Open(0));
    let before = lab.exp.params;
    let near = at(&lab, Ball, true);
    frame(&mut lab, 0, near);
    let mut pinch = Hand {
        squeeze: 1.,
        ..near
    };
    frame(&mut lab, 0, pinch);
    assert_eq!(lab.scene().held, Some(Ball));
    let offset = lab.placement.matrix().transform_vector3(Vec3::X * 0.08);
    pinch.grip = pinch.grip.map(|p| p + offset);
    frame(&mut lab, 0, pinch);
    assert_ne!(lab.exp.params.angle_rad, before.angle_rad);
    frame(&mut lab, 0, Hand::default());
    assert_eq!(lab.exp.params, before);
    assert!(lab.scene().held.is_none() && lab.scene().ready);
    let ray = at(&lab, Ball, false);
    let pressed = Hand { trigger: 1., ..ray };
    frame(&mut lab, 0, pressed);
    assert!(lab.scene().held.is_none());
    frame(&mut lab, 0, ray);
    frame(&mut lab, 0, pressed);
    assert_eq!(lab.scene().held, Some(Ball));
    frame(&mut lab, 0, ray);
    assert!(lab.scene().held.is_none() && !lab.scene().ready);
    assert_eq!(lab.scene().b.now.omega, 0.);
    assert_eq!(lab.exp.params, before);
}
