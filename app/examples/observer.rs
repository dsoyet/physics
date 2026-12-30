//! Local read-only framebuffer stream to tools/observer.py via anonymous pipes.
//! No device connection, audio output, listening socket, or Android entry point.
use anyhow::Result;
use glam::Mat4;
use physics::desktop::Observer;
use protocol::Scene;
use std::io::{self, BufRead, Write};
use wgpu::*;

type Render<'a> = dyn FnMut(&Scene<'_>, Mat4, bool) -> Result<(Vec<u8>, bool)> + 'a;
fn stream(mut model: Observer, mut render: Option<&mut Render<'_>>, mut mode: &str) -> Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (op, tick) = line.split_once(' ').unwrap_or(("frame", &line));
        anyhow::ensure!(matches!(op, "frame" | "probe" | "base"), "unknown request");
        let (scene, bench, mut info) = model.seek(tick.parse()?)?;
        let mut bytes = vec![];
        if op != "probe"
            && let Some(draw) = &mut render
        {
            match draw(&scene, bench, op == "frame") {
                Ok((data, active)) => {
                    bytes = data;
                    info["extra_rows"] = active.into();
                }
                Err(err) => {
                    eprintln!("Graphics readback unavailable ({err})");
                    mode = "readback-unavailable";
                    render = None;
                }
            }
        }
        info["mode"] = mode.into();
        info["bytes"] = bytes.len().into();
        writeln!(out, "{info}")?;
        out.write_all(&bytes)?;
        out.flush()?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let model = Observer::open(&args.next().unwrap_or_else(|| "MEC-01".into()))?;
    if args.next().as_deref() == Some("--headless") {
        return stream(model, None, "headless");
    }
    let adapter = pollster::block_on(Instance::default().request_adapter(&Default::default()));
    let Ok(adapter) = adapter else {
        return stream(model, None, "adapter-unavailable");
    };
    let Ok((device, queue)) = pollster::block_on(adapter.request_device(&Default::default()))
    else {
        return stream(model, None, "device-unavailable");
    };
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut renderer = view::Renderer::new(&device, format);
    const W: u32 = 1024;
    const H: u32 = 640;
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

    let mut render = |s: &Scene<'_>, bench: Mat4, extra: bool| -> Result<(Vec<u8>, bool)> {
        let vp = Mat4::perspective_rh(1.18, W as f32 / H as f32, 0.03, 60.);
        let matrices = [vp * bench; 2];
        renderer.prepare(&queue, s, matrices);
        let mut encoder = device.create_command_encoder(&Default::default());
        let enhanced = renderer.has_field() && extra;
        if enhanced {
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

        let (tx, rx) = std::sync::mpsc::channel();
        staging.slice(..).map_async(MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(5)),
        })?;
        rx.recv_timeout(std::time::Duration::from_secs(1))??;
        let mut data = vec![];
        {
            let mut png = png::Encoder::new(&mut data, W, H);
            png.set_color(png::ColorType::Rgba);
            png.set_compression(png::Compression::Fast);
            png.write_header()?
                .write_image_data(&staging.slice(..).get_mapped_range()?)?;
        }
        staging.unmap();
        Ok((data, enhanced))
    };
    stream(model, Some(&mut render), "vulkan")
}
