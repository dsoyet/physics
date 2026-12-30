//! Explicit, developer-only exports. No Android/system capture API.
use super::*;
use std::fs::{self, File};
use wgpu::*;

#[test]
#[ignore = "Requires a local Vulkan adapter. Run via task frames"]
fn render_evidence() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/frames");
    fs::create_dir_all(&dir).unwrap();
    let mut lab = Lab::new(dir.clone(), false);
    lab.panel(protocol::Panel::Open(0));
    const W: u32 = 1664;
    const H: u32 = 1024;
    let mut render = camera::<W, H>();
    let mut capture = |lab: &Lab, name: &str| {
        let s = lab.scene();
        if let Some(b) = s.board
            && let Some(r) = lab.gallery.runs.get(&lab.gallery.index)
        {
            let v = |p: &Vec3| p.to_array();
            let pts = b
                .beads
                .iter()
                .map(|(p, r, c)| (v(p), r, c))
                .collect::<Vec<_>>();
            let lines = b
                .lines
                .iter()
                .map(|(p, q, c)| (v(p), v(q), c))
                .collect::<Vec<_>>();
            fs::write(dir.join(format!("{name}.json")),serde_json::to_vec(&serde_json::json!({"id":lab.gallery.index,"readings":lab.gallery.frame.readings,"lines":lines,"points":pts,"tick":r.tick,"params":r.params})).unwrap()).unwrap();
        }
        let vp = Mat4::perspective_rh(1.18, W as f32 / H as f32, 0.03, 60.);
        let matrices = [-0.032, 0.032]
            .map(|x| vp * Mat4::from_translation(Vec3::X * x) * lab.placement.matrix());
        render(lab, matrices, 0, &dir.join(format!("{name}.png")));
    };
    lab.rebuild();
    capture(&lab, "ready");
    lab.exp.params = Params {
        length_m: 1.,
        angle_rad: 60f64.to_radians(),
        ..Default::default()
    };
    lab.release();
    lab.operate(Target::Gate);
    lab.exp.b.as_mut().unwrap().advance(1710);
    lab.now = 4_000_000_000;
    capture(&lab, "gate");
    lab.example();
    lab.exp.b.as_mut().unwrap().advance(5400);
    lab.operate(Target::Mark(4));
    lab.operate(Target::Mark(12));
    lab.rebuild();
    capture(&lab, "comparison");
    use protocol::Panel;
    lab.panel(Panel::Menu);
    lab.rebuild();
    capture(&lab, "catalog");
    let selection = std::env::var("PHYSICS_IDS").unwrap_or_default();
    for (i, &(id, _)) in model::lab::CATALOG.iter().enumerate().skip(1) {
        if !selection.is_empty() && !selection.split(',').any(|x| x == id) {
            continue;
        }
        lab.panel(Panel::Open(i));
        assert_eq!(lab.gallery.index, i);
        lab.rebuild();
        capture(&lab, &format!("{id}-initial"));
        let initial = lab.gallery.frame.clone();
        let elapsed = match id {
            "MEC-02" | "MEC-04" => 7_500_000_000,
            "MAT-04" => 2_000_000_000,
            _ => 3_750_000_000,
        };
        lab.gallery.playing = true;
        assert!(lab.gallery.advance(elapsed));
        lab.rebuild();
        capture(&lab, &format!("{id}-later"));
        let f = &lab.gallery.frame;
        if initial.readings == f.readings
            || (initial.lines == f.lines && initial.balls == f.balls)
            || id.starts_with("OPT")
            || matches!(
                id,
                "MAT-01" | "REL-08" | "MEC-02" | "MEC-04" | "AST-06" | "REL-05"
            )
        {
            let j = usize::from(matches!(id, "AST-06" | "REL-05"));
            lab.panel(Panel::Parameter(j));
            let d = &model::lab::lookup(i).unwrap().0.params[j];
            for _ in 0..match id {
                "MEC-02" => 2,
                "AST-06" => 10,
                _ => 1,
            } {
                lab.panel(Panel::Change(if j == 1 || d.default >= d.max {
                    -1
                } else {
                    1
                }));
            }
            lab.gallery.playing = true;
            assert!(lab.gallery.advance(elapsed));
            lab.rebuild();
            capture(&lab, &format!("{id}-changed"));
            if id == "MEC-02" {
                lab.panel(Panel::Reset);
                lab.panel(Panel::Compare);
                for pass in 0..2 {
                    if pass == 1 {
                        lab.panel(Panel::Compare);
                        lab.panel(Panel::Parameter(0));
                        lab.panel(Panel::Change(-1));
                    }
                    lab.gallery.playing = true;
                    for _ in 0..16 {
                        assert!(lab.gallery.advance(350_000_000));
                        lab.panel(Panel::Sample);
                    }
                }
                lab.panel(Panel::Chart(0));
                lab.panel(Panel::Chart(4));
                lab.rebuild();
                assert!(lab.board.beads.len() >= 32);
                capture(&lab, "MEC-02-plot");
            }
        }
        lab.panel(Panel::Menu);
    }
}

#[test]
#[ignore = "Vulkan multiview support required"]
fn stereo_layers() {
    let instance = Instance::default();
    let a = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let mut desc = DeviceDescriptor::default();
    desc.required_features = Features::MULTIVIEW;
    desc.required_limits.max_multiview_view_count = 2;
    let (d, q) = pollster::block_on(a.request_device(&desc)).unwrap();
    let fmt = TextureFormat::Rgba8UnormSrgb;
    let mut r = view::Renderer::new(&d, fmt);
    let mut stereo = view::Stereo::new(&d, fmt, [512, 320]).unwrap();
    let mut lab = Lab::new("dist/stereo".into(), false);
    lab.rebuild();
    let matrices = [-0.032, 0.032].map(|x| {
        Mat4::perspective_rh(1.18, 1.6, 0.03, 60.)
            * Mat4::from_translation(Vec3::X * x)
            * lab.placement.matrix()
    });
    r.prepare(&q, &lab.scene(), matrices);
    let mut e = d.create_command_encoder(&Default::default());
    stereo.encode(&mut e, &q, &r, matrices, view::CLEAR);
    let tex = |format| {
        d.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width: 512,
                height: 320,
                depth_or_array_layers: 1,
            },
            format,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let t = tex(fmt);
    let target = t.create_view(&Default::default());
    let depth = tex(TextureFormat::Depth32Float).create_view(&Default::default());
    let len = 512 * 320 * 4;
    let buf = d.create_buffer(&BufferDescriptor {
        label: None,
        size: len * 2,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for i in 0..2 {
        {
            let mut pass = e.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(view::CLEAR),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            stereo.eye(&mut pass, i);
        }
        e.copy_texture_to_buffer(
            t.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buf,
                layout: TexelCopyBufferLayout {
                    offset: i as u64 * len,
                    bytes_per_row: Some(2048),
                    rows_per_image: None,
                },
            },
            t.size(),
        );
    }
    q.submit([e.finish()]);
    buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    d.poll(PollType::wait_indefinitely()).unwrap();
    let data = buf.slice(..).get_mapped_range().unwrap();
    let (l, r) = data.split_at(len as usize);
    assert!(
        l != r
            && [l, r]
                .iter()
                .all(|p| p.chunks(4).filter(|x| x[1] > 100).count() > 100)
    );
}
fn camera<const W: u32, const H: u32>() -> impl FnMut(&Lab, [Mat4; 2], usize, &std::path::Path) {
    let instance = Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut renderer = view::Renderer::new(&device, format);
    let size = Extent3d {
        width: W,
        height: H,
        depth_or_array_layers: 1,
    };
    let texture = |format, usage| {
        device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let color = texture(
        format,
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
    );
    let target = color.create_view(&Default::default());
    let depth = texture(
        TextureFormat::Depth32Float,
        TextureUsages::RENDER_ATTACHMENT,
    )
    .create_view(&Default::default());
    let stride = (W * 4).next_multiple_of(256);
    let staging = device.create_buffer(&BufferDescriptor {
        label: None,
        size: (stride * H) as u64,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    move |lab, matrices, eye, path| {
        let s = lab.scene();
        renderer.prepare(&queue, &s, matrices);
        let mut encoder = device.create_command_encoder(&Default::default());
        if renderer.has_field() {
            renderer.compute(&mut encoder.begin_compute_pass(&Default::default()));
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(view::CLEAR),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            renderer.draw(&mut pass, eye);
        }
        encoder.copy_texture_to_buffer(
            color.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &staging,
                layout: TexelCopyBufferLayout {
                    bytes_per_row: Some(stride),
                    ..Default::default()
                },
            },
            size,
        );
        queue.submit([encoder.finish()]);
        staging.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let mut png = png::Encoder::new(File::create(path).unwrap(), W, H);
        png.set_color(png::ColorType::Rgba);
        png.set_compression(png::Compression::Fast);
        png.set_filter(png::Filter::NoFilter);
        let bytes = staging.slice(..).get_mapped_range().unwrap();
        let pixels: Vec<u8> = bytes
            .chunks_exact(stride as usize)
            .flat_map(|row| &row[..(W * 4) as usize])
            .copied()
            .collect();
        drop(bytes);
        png.write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
        staging.unmap();
    }
}
#[cfg(not(feature = "scripted"))]
#[path = "quality.rs"]
pub(crate) mod quality;
