use super::{head, metrics::Measurement, projection};
use crate::Lab;
use glam::{Mat4, Quat, Vec3};
use jni::{JValue, JavaVM, jni_sig, jni_str, objects::JObject};
use log::{error, info};
use protocol::{Hand, Input};
use std::{cell::RefCell, path::PathBuf, time::Instant};
use xr_runtime::{AndroidApp, Application, Frame, Gpu, TrackedController, openxr as xr, wgpu};

// android_main and Application::new run on the same NativeActivity thread.
// Each activity gets its own launch options, including after a normal exit.
thread_local! {
    static PROFILE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    static START: RefCell<Option<(PathBuf, Option<usize>)>> = const { RefCell::new(None) };
}

fn example(app: &AndroidApp) -> jni::errors::Result<Option<usize>> {
    // The activity and VM outlive this call. Only borrow the JNI reference.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let raw = app.activity_as_ptr().cast();
    vm.attach_current_thread(|env| {
        let activity = unsafe { env.as_cast_raw::<JObject>(&raw)? };
        let intent = env
            .call_method(
                activity,
                jni_str!("getIntent"),
                jni_sig!("()Landroid/content/Intent;"),
                &[],
            )?
            .l()?;
        let key = env.new_string("example")?;
        let on = env
            .call_method(
                &intent,
                jni_str!("getBooleanExtra"),
                jni_sig!("(Ljava/lang/String;Z)Z"),
                &[JValue::Object(&key), JValue::Bool(jni::sys::JNI_FALSE)],
            )?
            .z()?;
        if !on {
            return Ok(None);
        }
        let name = env.new_string("station")?;
        let id = env
            .call_method(
                &intent,
                jni_str!("getIntExtra"),
                jni_sig!("(Ljava/lang/String;I)I"),
                &[JValue::Object(&name), JValue::Int(0)],
            )?
            .i()? as usize;
        let key = env.new_string("quality")?;
        let profile = env
            .call_method(
                &intent,
                jni_str!("getIntExtra"),
                jni_sig!("(Ljava/lang/String;I)I"),
                &[JValue::Object(&key), JValue::Int(0)],
            )?
            .i()?;
        if id < 96 && (0..=4).contains(&profile) {
            PROFILE.set(profile);
        }
        Ok((id < 96).then_some(id))
    })
}

#[cfg(feature = "scripted")]
thread_local! {
    static BACKGROUND: RefCell<Option<AndroidApp>> = const { RefCell::new(None) };
}

#[cfg(feature = "scripted")]
fn selected(app: &AndroidApp) -> jni::errors::Result<Vec<usize>> {
    // The activity and VM outlive this call. Only borrow the JNI reference.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let raw = app.activity_as_ptr().cast();
    vm.attach_current_thread(|env| {
        let activity = unsafe { env.as_cast_raw::<JObject>(&raw)? };
        let intent = env
            .call_method(
                activity,
                jni_str!("getIntent"),
                jni_sig!("()Landroid/content/Intent;"),
                &[],
            )?
            .l()?;
        let mut ids = Vec::new();
        for (i, (id, _)) in model::lab::CATALOG.iter().enumerate() {
            let name = env.new_string(*id)?;
            if env
                .call_method(
                    &intent,
                    jni_str!("getBooleanExtra"),
                    jni_sig!("(Ljava/lang/String;Z)Z"),
                    &[JValue::Object(&name), JValue::Bool(jni::sys::JNI_FALSE)],
                )?
                .z()?
            {
                ids.push(i);
            }
        }
        Ok(ids)
    })
}

#[cfg(feature = "scripted")]
fn background(app: AndroidApp) -> jni::errors::Result<bool> {
    // As in example(), use this NativeActivity's reference only.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let raw = app.activity_as_ptr().cast();
    vm.attach_current_thread(|env| {
        let activity = unsafe { env.as_cast_raw::<JObject>(&raw)? };
        env.call_method(
            activity,
            jni_str!("moveTaskToBack"),
            jni_sig!("(Z)Z"),
            &[JValue::Bool(jni::sys::JNI_TRUE)],
        )?
        .z()
    })
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    #[cfg(feature = "enhanced")]
    crate::speech::init(app.clone());
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("Physics")
            .with_max_level(log::LevelFilter::Info),
    );
    std::panic::set_hook(Box::new(|err| error!("{err}")));
    let dir = app
        .external_data_path()
        .or_else(|| app.internal_data_path());
    let Some(dir) = dir else {
        error!("App storage unavailable");
        return;
    };
    PROFILE.set(0);
    let demo = if cfg!(feature = "scripted") {
        None
    } else {
        example(&app).unwrap_or_default()
    };
    info!("XR launch example={demo:?}");
    START.set(Some((dir, demo)));
    #[cfg(feature = "scripted")]
    BACKGROUND.set(Some(app.clone()));
    // android-activity's NativeActivity glue calls ANativeActivity_finish
    // after this function returns, including on startup failure.
    match xr_runtime::run::<LabView>(app, "Physics") {
        Ok(()) => info!("XR exit"),
        Err(err) => error!("XR failed: {err:#}"),
    }
}

fn pose(p: xr::Posef) -> Mat4 {
    let (q, t) = (p.orientation, p.position);
    Mat4::from_rotation_translation(
        Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize(),
        Vec3::new(t.x, t.y, t.z),
    )
}

fn hand(t: TrackedController) -> Hand {
    let aim = t.aim.map(pose).filter(|m| m.is_finite());
    let grip = t.grip.map(pose).filter(|m| m.is_finite());
    if aim.is_none() && grip.is_none() {
        return Hand::default();
    }
    Hand {
        aim: aim.map(|m| (m.w_axis.truncate(), -m.z_axis.truncate())),
        grip: grip.map(|m| m.w_axis.truncate()),
        trigger: t.trigger,
        squeeze: t.squeeze,
        primary: t.primary,
        secondary: t.secondary,
        stick: t.stick,
        click: t.click,
    }
}

struct LabView {
    lab: Lab,
    stereo: Option<view::Stereo>,
    fovea: crate::foveation::Focus,
    renderer: view::Renderer,
    depth: [wgpu::TextureView; 2],
    bare: [bool; 2],
    first: bool,
    catalog_pending: bool,
    pending: Option<usize>,
    workload: Option<usize>,
    measure: Option<Measurement>,
    exit: bool,
    #[cfg(feature = "scripted")]
    run_background: bool,
}

impl Application for LabView {
    const TOUCH_PAIR: bool = true;
    fn hands_active(&self) -> bool {
        self.lab.hands_enabled
    }
    const HAND_TRACKING: bool = cfg!(feature = "enhanced");
    const PASSTHROUGH: bool = cfg!(feature = "enhanced");
    const DISPLAY_STATS: bool = true;

    fn new(gpu: &Gpu<'_>) -> Self {
        let (dir, demo) = START.take().expect("NativeActivity launch");
        let [width, height] = gpu.extent;
        info!(
            "XR eye size={width}x{height} stereo_limit={}",
            gpu.device.limits().max_multiview_view_count
        );
        let depth = std::array::from_fn(|_| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("per eye depth"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Depth32Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        });
        Self {
            measure: demo.map(|_| Measurement::new(dir.join("frames.csv"))),
            lab: {
                let mut lab = Lab::new(dir, demo == Some(0));
                if demo.is_some() {
                    match PROFILE.get() {
                        1 | 2 => lab.focus = PROFILE.get() as u8,
                        3 => lab.stereo = true,
                        4 => lab.gallery.basic_grid = true,
                        _ => (),
                    }
                }
                #[cfg(feature = "scripted")]
                let lab = {
                    let mut lab = lab;
                    BACKGROUND.with_borrow(|app| {
                        if let Some(app) = app {
                            lab.select_tests(selected(app).expect("test IDs"));
                        }
                    });
                    lab
                };
                lab
            },
            stereo: None,
            fovea: Default::default(),
            renderer: view::Renderer::new(gpu.device, gpu.format),
            depth,
            bare: [false; 2],
            first: true,
            catalog_pending: demo.is_none(),
            workload: demo,
            pending: demo.filter(|&i| i > 0),
            exit: false,
            #[cfg(feature = "scripted")]
            run_background: false,
        }
    }

    fn render(&mut self, mut frame: Frame<'_>) {
        let eyes = frame.views.map(|v| pose(v.pose));
        let time_ns = frame.predicted_display_time.as_nanos();
        let mut hands = frame.touch.map(hand);
        let mut bare = [false; 2];
        if self.lab.hands_enabled {
            for (i, h) in hands.iter_mut().enumerate() {
                if h.aim.is_some() || h.grip.is_some() {
                    continue;
                }
                let Some(j) = frame.hands[i].filter(|s| !s.system_gesture) else {
                    continue;
                };
                let Some([index, middle, _, little]) = j.pinch else {
                    continue;
                };
                let tip = j.joints[xr::HandJoint::INDEX_TIP];
                let flags = xr::SpaceLocationFlags::POSITION_TRACKED
                    | xr::SpaceLocationFlags::POSITION_VALID;
                bare[i] = true;
                let pos = tip.pose.position;
                let p = Vec3::new(pos.x, pos.y, pos.z);
                if tip.location_flags.contains(flags) && p.is_finite() {
                    h.grip = Some(p);
                }
                h.aim = j
                    .aim
                    .map(pose)
                    .filter(|m| m.is_finite())
                    .map(|m| (m.w_axis.truncate(), -m.z_axis.truncate()));
                h.trigger = index;
                h.squeeze = middle;
                h.secondary = little > 0.7;
            }
        }
        for i in 0..2 {
            if self.bare[i] != bare[i] {
                hands[i] = Hand::default();
            }
        }
        self.bare = bare;
        if frame.focused
            && !frame.interrupted
            && !frame.recenter
            && let Some(i) = self.pending.take()
        {
            self.lab.panel(protocol::Panel::Open(i));
            self.lab.gallery.playing = true;
            self.lab.gallery.repeat = true;
        }
        let views = std::array::from_fn(|i| {
            let f = frame.views[i].fov;
            (
                projection(
                    eyes[i],
                    [f.angle_left, f.angle_right, f.angle_down, f.angle_up],
                ),
                eyes[i].w_axis.truncate(),
            )
        });
        self.lab.views = Some(views);
        let output = self.lab.frame(Input {
            hands,
            focused: frame.focused,
            interrupted: frame.interrupted,
            recenter: frame.recenter,
            head: head(eyes),
            time_ns,
        });
        if self.catalog_pending && frame.focused && !frame.interrupted && !frame.recenter {
            if let Some(board) = output.scene.board {
                let domains = board
                    .tiles
                    .iter()
                    .filter(|t| matches!(t.action, Some(protocol::Panel::Domain(_))))
                    .count();
                let cards: Vec<_> = board
                    .tiles
                    .iter()
                    .filter_map(|t| {
                        if let Some(protocol::Panel::Open(i)) = t.action {
                            Some(i)
                        } else {
                            None
                        }
                    })
                    .collect();
                info!(
                    "DEV01 catalog focused replace={} domains={domains} cards={cards:?} tick={} fov={:?}",
                    board.replace,
                    output.scene.b.now.tick,
                    frame.views.map(|v| [
                        v.fov.angle_left,
                        v.fov.angle_right,
                        v.fov.angle_down,
                        v.fov.angle_up
                    ])
                );
                self.catalog_pending = false;
            }
        }
        self.exit = output.exit;
        *frame.detent = output.pulse;
        frame.set_passthrough(output.background);
        #[cfg(feature = "scripted")]
        {
            self.run_background =
                output.scene.b.now.tick >= 600 && !output.scene.paused && frame.focused;
        }
        let matrices = views.map(|(vp, _)| vp * output.bench);
        self.renderer
            .prepare(frame.gpu.queue, &output.scene, matrices);
        let device = frame.gpu.device;
        let queue = frame.gpu.queue;
        let format = frame.gpu.format;
        let extent = frame.gpu.extent;
        let clear = if output.background {
            wgpu::Color::TRANSPARENT
        } else {
            view::CLEAR
        };
        if output.stereo && self.stereo.is_none() {
            self.stereo = view::Stereo::new(device, format, extent);
        } else if !output.stereo {
            self.stereo = None;
        }
        if let Some(id) = self.workload
            && frame.focused
            && (id == 0 && output.scene.example
                || output
                    .scene
                    .board
                    .is_some_and(|b| b.demo_tick.is_some_and(|d| d.0 == id)))
        {
            let b = output.scene.board.unwrap();
            info!(
                "DEV03 load station={id} quality={} stereo={} focus={} field={} lines={} beads={}",
                PROFILE.get(),
                self.stereo.is_some(),
                output.focus,
                self.renderer.has_field(),
                b.lines.len(),
                b.beads.len()
            );
            self.workload = None;
        }
        if let Some(pair) = self.stereo.as_mut() {
            pair.encode(frame.compute(), queue, &self.renderer, matrices, clear);
            for (i, depth) in self.depth.iter().enumerate() {
                pair.eye(&mut frame.eye_pass(i, clear, Some(depth)), i);
            }
        } else {
            if self.renderer.has_field() {
                self.renderer
                    .compute(&mut frame.compute().begin_compute_pass(&Default::default()));
            }
            for (i, depth) in self.depth.iter().enumerate() {
                let enabled = self.fovea.prepare(
                    frame.compute(),
                    &self.renderer,
                    i,
                    matrices[i],
                    clear,
                    device,
                    format,
                    extent,
                    output.focus,
                );
                let mut pass = frame.eye_pass(i, clear, Some(depth));
                if enabled {
                    self.fovea.periphery(&mut pass);
                }
                self.renderer.draw(&mut pass, i);
            }
        }
        if let Some(m) = &mut self.measure {
            m.observe(&frame, &output.scene);
        }
    }

    fn submitted(&mut self, now: Instant, session: &xr::Session<xr::Vulkan>) -> bool {
        #[cfg(feature = "scripted")]
        self.lab.tour_submission();
        if std::mem::take(&mut self.first) {
            let hz = super::metrics::rate(session);
            let props = session.instance().properties();
            info!("XR first views=2 backend=Vulkan hz={hz} runtime={props:?}");
        }
        #[cfg(feature = "scripted")]
        if self.run_background
            && let Some(app) = BACKGROUND.take()
        {
            info!("DEV01 background attempt {:?}", background(app));
        }
        self.exit
            || self
                .measure
                .as_mut()
                .is_some_and(|m| m.submitted(now, session))
    }
}
