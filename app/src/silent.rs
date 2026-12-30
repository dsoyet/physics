//! Explicit, developer-only exports. No Android/system capture API.
use super::*;
use std::fs::{self, File};
use wgpu::*;

#[test]
#[ignore = "Requires a local Vulkan adapter. Run via task frames"]
fn render_evidence() {
    let instance = Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut renderer = view::Renderer::new(&device, format);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/frames");
    fs::create_dir_all(&dir).unwrap();
    let mut lab = Lab::new(dir.clone(), false);
    const W: u32 = 1664;
    const H: u32 = 1024;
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
    let staging = device.create_buffer(&BufferDescriptor {
        label: None,
        size: (W * H * 4) as u64,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut capture = |lab: &Lab, name: &str| {
        let s = lab.scene();
        let vp = Mat4::perspective_rh(1.18, W as f32 / H as f32, 0.03, 60.);
        let matrices = [-0.032, 0.032]
            .map(|x| vp * Mat4::from_translation(Vec3::X * x) * lab.placement.matrix());
        renderer.prepare(&queue, &s, matrices);
        let mut encoder = device.create_command_encoder(&Default::default());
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
            renderer.draw(&mut pass, 0);
        }
        encoder.copy_texture_to_buffer(
            color.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &staging,
                layout: TexelCopyBufferLayout {
                    bytes_per_row: Some(W * 4),
                    ..Default::default()
                },
            },
            size,
        );
        queue.submit([encoder.finish()]);
        staging.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let mut png =
            png::Encoder::new(File::create(dir.join(format!("{name}.png"))).unwrap(), W, H);
        png.set_color(png::ColorType::Rgba);
        png.set_compression(png::Compression::Fast);
        png.write_header()
            .unwrap()
            .write_image_data(&staging.slice(..).get_mapped_range().unwrap())
            .unwrap();
        staging.unmap();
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
        lab.gallery.playing = true;
        assert!(lab.gallery.advance(3_750_000_000));
        lab.rebuild();
        capture(&lab, &format!("{id}-later"));
        lab.panel(Panel::Menu);
    }
}
