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
    static START: RefCell<Option<(PathBuf, bool)>> = const { RefCell::new(None) };
}

fn example(app: &AndroidApp) -> jni::errors::Result<bool> {
    // The activity and VM outlive this call. Only borrow the JNI reference.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let raw = app.activity_as_ptr().cast();
    vm.attach_current_thread(|env| -> jni::errors::Result<bool> {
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
        env.call_method(
            &intent,
            jni_str!("getBooleanExtra"),
            jni_sig!("(Ljava/lang/String;Z)Z"),
            &[JValue::Object(&key), JValue::Bool(jni::sys::JNI_FALSE)],
        )?
        .z()
    })
}

#[cfg(feature = "scripted")]
thread_local! {
    static BACKGROUND: RefCell<Option<AndroidApp>> = const { RefCell::new(None) };
}

#[cfg(feature = "scripted")]
fn background(app: AndroidApp) -> jni::errors::Result<bool> {
    // As in example(), use this NativeActivity's reference only.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let raw = app.activity_as_ptr().cast();
    vm.attach_current_thread(|env| -> jni::errors::Result<bool> {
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
    #[cfg(feature="enhanced")] crate::speech::init(app.clone());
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
    let demo = !cfg!(feature = "scripted") && example(&app).unwrap_or(false);
    info!("XR launch example={demo}");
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
    renderer: view::Renderer,
    depth: [wgpu::TextureView; 2],
    first: bool,
    measure: Option<Measurement>,
    exit: bool,
    #[cfg(feature = "scripted")]
    run_background: bool,
}

impl Application for LabView {
    const TOUCH_PAIR: bool = true;
    const HAND_TRACKING:bool=cfg!(feature="enhanced");
    const PASSTHROUGH:bool=cfg!(feature="enhanced");
    const DISPLAY_STATS: bool = true;

    fn new(gpu: &Gpu<'_>) -> Self {
        let (dir, demo) = START.take().expect("NativeActivity launch");
        let [width, height] = gpu.extent;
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
            measure: demo.then(|| Measurement::new(dir.join("frames.csv"))),
            lab: Lab::new(dir, demo),
            renderer: view::Renderer::new(gpu.device, gpu.format),
            depth,
            first: true,
            exit: false,
            #[cfg(feature = "scripted")]
            run_background: false,
        }
    }

    fn render(&mut self, mut frame: Frame<'_>) {
        let eyes = frame.views.map(|v| pose(v.pose));
        let time_ns = frame.predicted_display_time.as_nanos();
        let mut hands=frame.touch.map(hand);
        if self.lab.hands_enabled{
            for (i,h) in hands.iter_mut().enumerate(){
                if h.aim.is_some()||h.grip.is_some(){continue}
                let Some(j)=frame.hands[i].filter(|s|!s.system_gesture)else{continue};
                let Some([index,middle,_,little])=j.pinch else{continue};
                let tip=j.joints[xr::HandJoint::INDEX_TIP];
                let flags=xr::SpaceLocationFlags::POSITION_TRACKED|xr::SpaceLocationFlags::POSITION_VALID;
                if tip.location_flags.contains(flags){h.grip=Some(pose(tip.pose).w_axis.truncate());}
                h.aim=j.aim.map(pose).filter(|m|m.is_finite()).map(|m|(m.w_axis.truncate(),-m.z_axis.truncate()));
                h.trigger=index;h.squeeze=middle;h.secondary=little>0.7;
            }
        }
        let output = self.lab.frame(Input {
            hands,
            focused: frame.focused,
            interrupted: frame.interrupted,
            recenter: frame.recenter,
            head: head(eyes),
            time_ns,
        });
        self.exit = output.exit;
        *frame.detent=output.pulse;
        frame.set_passthrough(output.background);
        #[cfg(feature = "scripted")]
        {
            self.run_background =
                output.scene.b.now.tick >= 600 && !output.scene.paused && frame.focused;
        }
        let matrices = std::array::from_fn(|i| {
            let f = frame.views[i].fov;
            projection(
                eyes[i],
                [f.angle_left, f.angle_right, f.angle_down, f.angle_up],
            ) * output.bench
        });
        self.renderer
            .prepare(frame.gpu.queue, &output.scene, matrices);
        for (i, depth) in self.depth.iter().enumerate() {
            let mut pass = frame.eye_pass(i, if output.background{wgpu::Color::TRANSPARENT}else{view::CLEAR}, Some(depth));
            self.renderer.draw(&mut pass, i);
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
